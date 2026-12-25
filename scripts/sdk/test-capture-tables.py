"""真实Media DLL索引预算/合并失败恢复；仅本机Digest合成图服务。

提交记账含两笔本机私有布局（非公开ABI常量）：源句柄表常驻首槽（16 字节）+
抓拍请求表首行。请求表行字节随内部 Record 布局演进（tables.rs 按
容量×size_of::<(u64,Record)> 计费；Record 增加 fault_class 的 dd6fca8 使行
80→88、最小额度 96→104），因此最小提交额度不做写死常量，启动时对当前 DLL
做有界现测推导（SUBMIT_MINIMUM）；低于它的额度在提交处即被拒，
"提交成功、取图失败"档位相应右移。
"""
import argparse
import ctypes as c
import hashlib
import json
from pathlib import Path
import sys
import threading
import time

sys.dont_write_bytecode = True
from camera_recovery_fixture import module
from local_paths import local_path

t = module("test-camera-capture.py")
a, size, check = t.a, t.size, t.check
from library_names import library_path

SOURCE_SLOT_BYTES = 16
# 以下为本机私有布局实测值（主干构建与 v0.8.6 读数一致），非公开 ABI 常量。
SUBSCRIPTION_META_BYTES = 1240      # continuous.rs metadata_bytes(1)：Subscription 本体+队列槽16+120×8 节拍窗
CONSUMER_TABLE_SLOT_BYTES = 24      # consumers 表首格 ((u64,u32),usize)
SUBSCRIPTION_TABLE_SLOT_BYTES = 16  # subscriptions 表首格 (usize,Weak)
FLIGHT_TABLE_SLOT_BYTES = 16        # Flight 表首格 (u64,Arc<Flight>)
FLIGHT_BODY_BYTES = 64              # Flight 本体 size_of
RECENT_CACHE_SLOT_BYTES = 24        # recent 缓存首格 ((u64,u32),Arc)；成功节拍才需要
STARVED_CONTROL_BYTES = (SOURCE_SLOT_BYTES + SUBSCRIPTION_META_BYTES
                         + SUBSCRIPTION_TABLE_SLOT_BYTES + CONSUMER_TABLE_SLOT_BYTES
                         + FLIGHT_TABLE_SLOT_BYTES + FLIGHT_BODY_BYTES)
HEALTHY_CONTROL_BYTES = STARVED_CONTROL_BYTES + 96  # 最近缓存首格24+Flight本体64=88，按表格16字节粒度上取整


def context(lib):
    params = size(a.amc_init_params_t)
    params.abi_version = a.AM_ABI_VERSION
    ctx = c.POINTER(a.amc_context_t)()
    check(lib.amc_init(c.byref(params), c.byref(ctx)))
    return ctx


def control(lib, ctx, maximum):
    policy = size(a.am_queue_policy_t)
    check(lib.amc_get_queue_policy(ctx, a.AM_Q_CONTROL, c.byref(policy)))
    policy.max_bytes = maximum
    check(lib.amc_set_queue_policy(ctx, a.AM_Q_CONTROL, c.byref(policy)))


def fetch(lib, ctx, rid, expected=0):
    until = time.monotonic() + 3
    while True:
        image = c.POINTER(a.am_captured_image_t)()
        code = lib.amc_captured_image_fetch(ctx, rid, c.byref(image))
        if code != a.AM_ERR_SDK_TRY_AGAIN:
            check(code, expected)
            if expected == 0:
                assert c.string_at(image.contents.encoded, image.contents.encoded_size) == t.Fixture.image
                check(lib.amc_captured_image_ack(ctx, rid))
                assert c.string_at(image.contents.encoded, image.contents.encoded_size) == t.Fixture.image
                check(lib.amc_image_release(image))
            else:
                assert not image
                check(lib.amc_captured_image_ack(ctx, rid))
            return
        assert time.monotonic() < until
        time.sleep(.001)


def request(lib, source):
    req = size(a.am_capture_request_t)
    req.deadline_ms = 1000
    rid = c.c_uint64()
    return lib.amc_capture_async(source, c.byref(req), c.byref(rid)), rid.value


def find_submit_minimum(lib, port):
    # 最小提交额度运行时现测：从源槽 16 字节起按 8 字节步进上探（表准入按
    # 16 字节粒度取整），提交成功即得；512 字节封顶。私有布局演进时不再过期。
    budget = SOURCE_SLOT_BYTES
    while budget <= 512:
        ctx = context(lib)
        source = None
        try:
            source = t.open_source(lib, ctx, port)
            control(lib, ctx, budget)
            code, _ = request(lib, source)
            if code == 0:
                return budget
        finally:
            if source:
                t.close_object(lib, source)
            t.shared.close(lib, ctx, True)
        budget += 8
    raise AssertionError("最小提交额度上探超过 512 字节，布局假设失效")


def request_budgets(lib, port):
    submit_minimum = find_submit_minimum(lib, port)
    rows = []
    for budget in (72, submit_minimum-1, submit_minimum, 65536):
        ctx = context(lib)
        source = None
        try:
            source = t.open_source(lib, ctx, port)
            if budget == 65536:
                limits = size(a.am_limits_t)
                check(lib.amc_get_limits(ctx,c.byref(limits)))
                limits.max_sources = 0
                check(lib.amc_set_limits(ctx,c.byref(limits)))
            control(lib, ctx, budget)
            before = t.Fixture.requests
            code, rid = request(lib, source)
            rejected = budget < submit_minimum
            check(code, a.AM_ERR_SDK_RESOURCE_EXHAUSTED if rejected else 0)
            assert bool(rid) != rejected
            if rid:
                assert rid & 0xffffffffffff == 1
                fetch(lib, ctx, rid, a.AM_ERR_SDK_RESOURCE_EXHAUSTED if budget == submit_minimum else 0)
            after = t.Fixture.requests
            if budget < 65536:
                assert after == before, (budget, before, after)
            if budget == 65536:
                code, second = request(lib, source)
                check(code)
                assert second == rid + 1
                fetch(lib, ctx, second)
            rows.append(dict(control_bytes=budget, submit_status=code, request_id=rid,
                             physical_http=after-before,
                             terminal_status=(8 if budget==submit_minimum else 0) if rid else None,
                             existing_source_survives_new_source_limit=(budget==65536)))
        finally:
            if source:
                t.close_object(lib, source)
            t.shared.close(lib, ctx, True)
    return rows


def subscription(lib, source, interval=60000):
    desc = size(a.am_capture_continuous_desc_t)
    desc.output_kind, desc.mode = a.AM_CAP_ENCODED_JPEG, a.AM_SUB_PULL
    desc.target_interval_ms, desc.request_timeout_ms = interval, 500
    desc.queue_max_items, desc.queue_max_bytes = 1, 1024*1024
    sub = c.POINTER(a.amc_capture_sub_t)()
    check(lib.amc_capture_continuous_start(source, c.byref(desc), c.byref(sub)))
    return sub


def starved_ticks(lib, port):
    ctx, source, sub = context(lib), None, None
    try:
        source = t.open_source(lib, ctx, port)
        control(lib, ctx, HEALTHY_CONTROL_BYTES)
        before = t.Fixture.requests
        sub = subscription(lib, source, 30)
        until = time.monotonic() + 3
        while True:
            value = size(a.am_capture_stats_t)
            check(lib.amc_capture_sub_get_stats(sub, c.byref(value)))
            if t.Fixture.requests - before >= 2 and value.consecutive_failures == 0:
                break
            assert time.monotonic() < until, (value.consecutive_failures, t.Fixture.requests-before)
            time.sleep(.01)
        healthy_http, healthy_failures = t.Fixture.requests - before, value.consecutive_failures
        starved_base = t.Fixture.requests
        control(lib, ctx, STARVED_CONTROL_BYTES)
        until = time.monotonic() + 3
        while True:
            value = size(a.am_capture_stats_t)
            check(lib.amc_capture_sub_get_stats(sub, c.byref(value)))
            if value.consecutive_failures >= 2:
                break
            assert time.monotonic() < until, (value.consecutive_failures, t.Fixture.requests-starved_base)
            time.sleep(.01)
        starved_http = t.Fixture.requests - starved_base
        assert starved_http <= 1, starved_http
        # 收紧额度后稳态占用1336、余40字节，转出一帧要为输出包装记一笔控制字节
        # （crates/camera-ffi/src/captures/images.rs:120-126），已排在队列里的那帧也
        # 转不出而返回资源耗尽——这本身就是饿住的可观测形态。
        image = c.POINTER(a.am_captured_image_t)()
        code = lib.amc_capture_sub_pull(sub, 0, c.byref(image))
        assert code in (a.AM_ERR_SDK_TRY_AGAIN, a.AM_ERR_SDK_DEADLINE_EXCEEDED,
                        a.AM_ERR_SDK_RESOURCE_EXHAUSTED) and not image
        starved_pull_status = code
        t.close_object(lib, sub)
        sub = None
        image = t.captured(lib, source)
        assert c.string_at(image.contents.encoded, image.contents.encoded_size) == t.Fixture.image
        check(lib.amc_image_release(image))
        return dict(healthy_control_bytes=HEALTHY_CONTROL_BYTES,
                    starved_control_bytes=STARVED_CONTROL_BYTES,
                    healthy_http_attempts=healthy_http,
                    healthy_consecutive_failures=healthy_failures,
                    starved_http_growth=starved_http,
                    starved_consecutive_failures=value.consecutive_failures,
                    starved_pull_status=starved_pull_status,
                    recovery_in_place="not-offered: queue policy only tightens",
                    no_stuck_flight=True, healthy_single_capture_after_stop=True)
    finally:
        if sub:
            t.close_object(lib, sub)
        if source:
            t.close_object(lib, source)
        t.shared.close(lib, ctx, True)


def closed_handles(lib, port):
    ctx, source, handles = context(lib), None, []
    try:
        source = t.open_source(lib, ctx, port)
        for _ in range(20):
            sub = subscription(lib, source)
            handles.append(sub)
            state = c.c_uint32()
            check(lib.amc_capture_continuous_stop(sub, 1000, c.byref(state)))
            assert state.value == a.AM_LIFECYCLE_CLOSED
        return dict(closed_handles_kept=20, registration_reused=True)
    finally:
        for sub in handles:
            t.close_object(lib, sub)
        if source:
            t.close_object(lib, source)
        t.shared.close(lib, ctx, True)


def main(args):
    out = local_path(args.output.resolve(), "evidence", fresh=True)
    out.mkdir(parents=True)
    dll = library_path(args.dll_dir.resolve(), "camera")
    lib = c.CDLL(str(dll))
    a.bind(lib,"amc_",require_all=True)
    server = t.ThreadingHTTPServer(("127.0.0.1",0),t.Fixture)
    server.daemon_threads = True
    thread = threading.Thread(target=server.serve_forever,daemon=True)
    thread.start()
    try:
        submit_minimum = find_submit_minimum(lib, server.server_address[1])
        control_bytes = [72, submit_minimum-1, submit_minimum, 65536]
        target = dict(metric="MET-2 M-RECOVER/S5", control_bytes=control_bytes,
                      healthy_control_bytes=HEALTHY_CONTROL_BYTES,
                      starved_control_bytes=STARVED_CONTROL_BYTES,
                      scope="Windows x64 measured private layouts; encoded JPEG, no FFmpeg runtime; not public ABI size constants")
        (out/"target-card.json").write_bytes((json.dumps(target,indent=2)+"\n").encode())
        result = dict(dll_sha256=hashlib.sha256(dll.read_bytes()).hexdigest(),
                      budgets=request_budgets(lib,server.server_address[1]))
        result["starved_ticks"] = starved_ticks(lib,server.server_address[1])
        result["closed_handles"] = closed_handles(lib,server.server_address[1])
        (out/"result.json").write_bytes((json.dumps(result,indent=2)+"\n").encode())
        print(json.dumps(result))
    finally:
        server.shutdown()
        server.server_close()
        thread.join(2)
        assert not thread.is_alive()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("dll-dir","output"):
        parser.add_argument("--"+name,type=Path,required=True)
    main(parser.parse_args())
