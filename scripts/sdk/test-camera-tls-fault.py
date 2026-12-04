"""Verify camera TLS diagnoses against disposable synthetic loopback fixtures."""
import argparse
from contextlib import ExitStack
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from urllib.parse import urlsplit

from camera_tls_fixture import HOST, Loopback, certificates, container_trust, sample

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "sdk/bindings/python"))
import amrt_sdk as a
from safe_sdk import CameraContext, SdkError, Source, sized


UNTRUSTED = "tls: certificate issuer not trusted"
HOSTNAME = "tls: certificate hostname mismatch"
CLOSE_MS = 5000
VARIANTS = ("untrusted", "mismatch", "expired", "refused", "stall", "plain", "trusted")
PROTOCOLS = ("rtsp", "mjpeg", "isapi")
NATIVE_CERTIFICATE_REJECTION = {
    "nt": (-1313558101, "Creating security context failed (0x80090325)"),
    "posix": (-5, "Peer certificate failed verification"),
}


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--runtime-dir", type=Path, required=True)
    parser.add_argument("--expected-sdk-sha")
    parser.add_argument("--ffmpeg", default="ffmpeg", help="used only to synthesize video and JPEG")
    parser.add_argument("--openssl", default="openssl", help="used only to generate certificates")
    parser.add_argument("--container-trust", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--case", choices=VARIANTS)
    parser.add_argument("--entry", choices=PROTOCOLS)
    parser.add_argument("--negative-control", action="store_true", help="deliberately invert the untrusted control")
    parser.add_argument("--native-refused-control", action="store_true",
                        help="send only the native expiry probe to an unlistened loopback port")
    parser.add_argument("--native-url", help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    if not args.native_url and (not args.sdk or not args.expected_sdk_sha):
        parser.error("--sdk and --expected-sdk-sha are required for SDK acceptance")
    if args.expected_sdk_sha and not re.fullmatch(r"[0-9a-f]{40}", args.expected_sdk_sha):
        parser.error("--expected-sdk-sha must be a full lowercase Git SHA")
    if args.negative_control and args.case not in (None, "untrusted"):
        parser.error("--negative-control requires the untrusted fixture")
    if args.native_refused_control and (args.case != "expired" or args.entry not in (None, "rtsp")):
        parser.error("--native-refused-control requires the expired RTSPS fixture")
    if args.case == "trusted" and not args.container_trust:
        parser.error("the trusted fixture requires --container-trust")
    if args.case == "trusted" and args.entry not in (None, "rtsp"):
        parser.error("the trusted fixture exercises GnuTLS RTSPS")
    return args


def error_info(source):
    info = sized(a.am_error_info_t)
    rc = source.library.amc_get_last_error(source._require(), c.byref(info))
    if rc:
        return {"queryCode": rc}
    return {"queryCode": rc, "code": info.code, "fault": info.fault_class,
            "message": info.message_utf8.decode("utf-8") if info.message_utf8 else ""}


def source_status(source):
    status = sized(a.am_source_status_t)
    rc = source.library.amc_source_get_status(source._require(), c.byref(status))
    if rc:
        return {"queryCode": rc}
    return {"queryCode": rc, "fault": status.fault_class, "state": status.state,
            "reconnectAttempts": status.reconnect_attempts}


def probe_candidate(context, url):
    references = (c.c_char_p * 1)(url.encode())
    request = sized(a.am_probe_request_t)
    request.candidate_count, request.references_utf8 = 1, references
    request.force_refresh, request.timeout_ms = 1, 3000
    result = c.POINTER(a.am_probe_result_t)()
    context._check(context.library.amc_probe_streams(
        context._require(), c.byref(request), c.byref(result)), "TLS probe")
    try:
        assert result and result.contents.candidate_count == 1
        row = result.contents.candidates[0]
        assert row.struct_size == c.sizeof(a.am_probe_candidate_t)
        return int(row.status)
    finally:
        context._check(context.library.amc_probe_result_release(result), "release TLS probe")


def open_source(context, protocol, url):
    if protocol != "mjpeg":
        return context.open_source(url, username="", password="", rtsp=protocol == "rtsp", reuse=False)
    desc = sized(a.am_source_desc_t)
    desc.kind, desc.url_utf8, desc.stream_kind_utf8 = a.AM_SRC_MJPEG_URL, url.encode(), b"main"
    credentials = sized(a.am_credential_data_t)
    credentials.username_utf8, credentials.password_utf8 = b"synthetic", b"synthetic"
    desc.creds = c.pointer(credentials)
    handle = c.POINTER(a.amc_source_t)()
    context._check(context.library.amc_source_open(context._require(), c.byref(desc), c.byref(handle)), "open MJPEG")
    return Source(context, handle, context.library.amc_source_close)


def measure(context, protocol, url, positive, cancel=False):
    result = {"frames": 0, "captureCode": None, "closeMs": None}
    started = time.monotonic()
    source = open_source(context, protocol, url)
    subscription = None
    try:
        if protocol == "isapi":
            try:
                image = source.capture(deadline_ms=4500)
                try:
                    jpeg = image.jpeg()
                    result["frames"] = int(jpeg.startswith(b"\xff\xd8") and jpeg.endswith(b"\xff\xd9"))
                    result["captureCode"] = 0
                finally:
                    image.close()
            except SdkError as error:
                result["captureCode"] = int(error.code)
        else:
            subscription = source.frames()
            deadline = time.monotonic() + (1 if cancel else 11)
            while time.monotonic() < deadline:
                try:
                    frame = subscription.pull(timeout_ms=250)
                    try:
                        if any(frame.copy_planes()):
                            result["frames"] += 1
                    finally:
                        frame.close()
                except (SdkError, TimeoutError):
                    pass
                result["status"] = source_status(source)
                if result["frames"] >= (3 if positive else 1):
                    break
                if not positive and result["status"].get("state") == a.AM_SRC_RECONNECT_WAIT:
                    break
        result["status"] = source_status(source)
        result["error"] = error_info(source)
    finally:
        try:
            if subscription is not None:
                subscription.close(timeout_ms=CLOSE_MS)
        finally:
            at = time.monotonic()
            source.close(timeout_ms=CLOSE_MS)
            result["closeMs"] = round((time.monotonic() - at) * 1000, 3)
    result["elapsedMs"] = round((time.monotonic() - started) * 1000, 3)
    return result


def verdict(protocol, variant, actual, fixture, trusted, negative_control=False, cancel=False):
    problems = []
    def check(condition, label):
        if not condition:
            problems.append(label)

    status, error = actual["status"], actual["error"]
    check(status.get("queryCode") == 0, "source status unavailable")
    check(actual["closeMs"] <= CLOSE_MS, "source close exceeded budget")
    if cancel:
        check(actual["frames"] == 0 and fixture["accepted"] > 0, "cancel did not reach a stalled connection")
        check(fixture["requests"] == 0, "request arrived during stalled handshake")
        return problems
    if variant in ("trusted", "plain"):
        check(actual["frames"] >= (1 if protocol == "isapi" else 3), "positive fixture did not deliver frames")
        check(status.get("fault") == a.AM_FAULT_NONE, "positive fixture published a fault")
        check(fixture["requests"] > 0, "positive fixture saw no application requests")
        if variant == "trusted":
            check(fixture["tlsAccepted"] > 0 and fixture["plaintextOnTls"] == 0, "positive fixture did not stay encrypted")
        return problems

    tls_failure = variant in ("untrusted", "mismatch", "expired")
    expected_fault = a.AM_FAULT_TLS if tls_failure and not negative_control else a.AM_FAULT_NETWORK
    check(actual["frames"] == 0, "negative fixture delivered a frame")
    check(status.get("fault") == expected_fault, "wrong source fault class")
    check(error.get("queryCode") == 0, "error query failed")
    if tls_failure or protocol == "rtsp":
        check(error.get("code", 0) > 0, "failure snapshot is empty")
        check(error.get("fault") == expected_fault, "wrong failure snapshot class")
    if protocol in ("rtsp", "mjpeg"):
        check(status.get("state") == a.AM_SRC_RECONNECT_WAIT, "no reconnect-wait snapshot")
    else:
        check(actual["captureCode"] not in (None, 0), "ISAPI returned capture success")
    message = error.get("message", "")
    if tls_failure:
        expected = HOSTNAME if variant == "mismatch" and protocol == "rtsp" and trusted else UNTRUSTED
        check(message == expected, "wrong certificate diagnostic")
        check(fixture["accepted"] > 0, "certificate fixture was never contacted")
        check(fixture["requests"] == 0, "negative fixture received application requests")
        check(fixture["plaintextOnTls"] == 0, "SDK attempted plaintext on TLS listener")
    else:
        check(not message.startswith("tls:"), "network failure was classified as TLS")
        if variant == "stall":
            check(fixture["accepted"] > 0 and fixture["requests"] == 0, "stall fixture did not see the expected handshake")
    return problems


def native_expiry(runtime, url):
    parsed = urlsplit(url)
    if parsed.scheme != "rtsps" or parsed.hostname != HOST or not parsed.port:
        raise ValueError("raw probe requires a synthetic loopback RTSPS URL")
    with ExitStack() as resources:
        if os.name == "nt":
            resources.enter_context(os.add_dll_directory(str(runtime)))
            util, fmt = ("avutil-61.dll", "avformat-63.dll")
        else:
            util, fmt = ("libavutil.so.61", "libavformat.so.63")
        avutil = c.CDLL(str(runtime / util))
        avformat = c.CDLL(str(runtime / fmt))
        avutil.av_dict_set.argtypes = [c.POINTER(c.c_void_p), c.c_char_p, c.c_char_p, c.c_int]
        avutil.av_dict_free.argtypes = [c.POINTER(c.c_void_p)]
        avformat.avformat_open_input.argtypes = [c.POINTER(c.c_void_p), c.c_char_p, c.c_void_p, c.POINTER(c.c_void_p)]
        avformat.avformat_close_input.argtypes = [c.POINTER(c.c_void_p)]
        options, handle = c.c_void_p(), c.c_void_p()
        avformat.avformat_network_init()
        try:
            for key, value in ((b"rtsp_transport", b"tcp"), (b"timeout", b"4000000"), (b"tls_verify", b"1")):
                if avutil.av_dict_set(c.byref(options), key, value, 0):
                    raise RuntimeError("cannot set native probe option")
            code = avformat.avformat_open_input(c.byref(handle), url.encode(), None, c.byref(options))
            print(json.dumps({"nativeOpenCode": code}))
            return int(code != NATIVE_CERTIFICATE_REJECTION[os.name][0])
        finally:
            if handle:
                avformat.avformat_close_input(c.byref(handle))
            avutil.av_dict_free(c.byref(options))
            avformat.avformat_network_deinit()


def version_identity(context, sdk, expected):
    info = sized(a.am_version_info_t)
    context._check(context.library.amc_get_version_info(c.byref(info)), "SDK identity")
    notes = info.runtime_notes_utf8.decode()
    fields = dict(f.split("=", 1) for f in notes.split(";") if "=" in f)
    if fields.get("source_commit") != expected or fields.get("source_state") != "clean" or fields.get("profile") != "release":
        raise ValueError("loaded SDK build identity does not match its pinned clean Release source")
    return {"source": expected, "abi": context.library.amc_get_abi_version(),
            "sha256": hashlib.sha256(sdk.read_bytes()).hexdigest()}


def native_verdict(platform, process_exit, native_code, ffmpeg_log, fixture):
    expected_code, expected_message = NATIVE_CERTIFICATE_REJECTION[platform]
    failures = []
    if process_exit != 0 or native_code != expected_code:
        failures.append("wrong FFmpeg native certificate rejection code")
    if not any(line.partition("] ")[2].strip() == expected_message
               for line in ffmpeg_log.splitlines() if line.startswith("[tls @ ")):
        failures.append("missing backend certificate rejection log")
    if not fixture["accepted"] or fixture["tlsAccepted"] + fixture["tlsRejected"] == 0:
        failures.append("native probe did not contact and negotiate TLS with the expired fixture")
    if fixture["requests"] or fixture["plaintextOnTls"]:
        failures.append("native probe sent an application request or plaintext to the expired fixture")
    return failures


def run_native_expiry(runtime, fixture_root, samples, refused_control):
    with ExitStack() as stack:
        server = stack.enter_context(Loopback("rtsp", "expired", fixture_root, samples))
        port = server.server_address[1]
        if refused_control:
            refused = stack.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            refused.bind((HOST, 0))
            port = refused.getsockname()[1]
        url = f"rtsps://{HOST}:{port}/fixture"
        result = subprocess.run([sys.executable, "-B", __file__, "--runtime-dir", str(runtime),
                                 "--native-url", url], capture_output=True, text=True,
                                encoding="utf-8", errors="replace", timeout=15)
        try:
            native_code = json.loads(result.stdout)["nativeOpenCode"]
        except (ValueError, KeyError, TypeError):
            native_code = None
        native_log = re.sub(r"(?<= @ )(?:0x)?[0-9a-fA-F]+(?=\])", "<context>", result.stderr).strip()
        if not refused_control:
            server.tls_observed.wait(timeout=1)
        fixture = server.snapshot()
        return {"probeExit": result.returncode, "nativeOpenCode": native_code, "ffmpegLog": native_log,
                "fixture": fixture, "refusedControl": refused_control,
                "failures": native_verdict(os.name, result.returncode, native_code, native_log, fixture)}


def run_case(context, protocol, variant, root, samples, args, cancel=False):
    with ExitStack() as stack:
        server = None
        if variant == "refused":
            socket_ref = stack.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            socket_ref.bind((HOST, 0))
            port = socket_ref.getsockname()[1]
        else:
            server = stack.enter_context(Loopback(protocol, variant, root, samples))
            port = server.server_address[1]
        scheme = "rtsp" if protocol == "rtsp" else "http"
        scheme += "" if variant == "plain" else "s"
        path = "/ISAPI/Streaming/channels/1/picture" if protocol == "isapi" else "/fixture"
        url = f"{scheme}://{HOST}:{port}{path}"
        actual = measure(context, protocol, url, variant in ("trusted", "plain"), cancel)
        fixture = server.snapshot() if server else {"accepted": 0, "requests": 0}
        problems = verdict(protocol, variant, actual, fixture, args.container_trust,
                           args.negative_control and variant == "untrusted", cancel)
        result = {"protocol": protocol, "case": "cancel" if cancel else variant, "fixture": fixture,
                  "sdk": actual, "failures": problems}
        if protocol == "isapi" and variant == "untrusted" and not cancel:
            before_probe = server.snapshot()
            probe_status = probe_candidate(context, url)
            probe_deadline = time.monotonic() + 1
            fixture = server.snapshot()
            while fixture["tlsRejected"] <= before_probe["tlsRejected"] and time.monotonic() < probe_deadline:
                time.sleep(0.01)
                fixture = server.snapshot()
            probe_failures = []
            if args.negative_control:
                if probe_status != a.AM_PROBE_UNREACHABLE:
                    probe_failures.append("negative control did not retain unreachable status")
            elif probe_status != a.AM_PROBE_TLS:
                probe_failures.append(f"certificate rejection status was {probe_status}, expected AM_PROBE_TLS")
            if fixture["tlsRejected"] <= before_probe["tlsRejected"]:
                probe_failures.append("TLS probe did not independently reach certificate rejection")
            if (fixture["requests"] != before_probe["requests"]
                    or fixture["plaintextOnTls"] != before_probe["plaintextOnTls"]):
                probe_failures.append("TLS probe sent application data or did not reach certificate rejection")
            result["probe"] = {"status": probe_status,
                                "expected": a.AM_PROBE_UNREACHABLE if args.negative_control else a.AM_PROBE_TLS,
                                "fixtureBefore": before_probe, "fixtureAfter": fixture,
                                "failures": probe_failures}
            result["failures"].extend(probe_failures)
        return result


def main(argv=None):
    args = arguments(argv)
    runtime = args.runtime_dir.resolve()
    if args.native_url:
        return native_expiry(runtime, args.native_url)
    root = Path(os.environ.get("PM_TMP_ROOT", "D:/scratch"))
    if not root.is_absolute() or not root.is_dir():
        raise ValueError("PM_TMP_ROOT must point to an existing absolute scratch directory")
    state = {"cases": []}
    temporary = TemporaryDirectory(prefix="framebraid-camera-tls-", dir=root)
    with temporary as directory:
        fixture_root = Path(directory)
        state["expiredCertificateDates"] = certificates(fixture_root, shutil.which(args.openssl) or args.openssl)
        samples = sample(fixture_root, shutil.which(args.ffmpeg) or args.ffmpeg)
        with container_trust(args.container_trust, fixture_root):
            with CameraContext(str(args.sdk.resolve()), runtime_dirs=(str(runtime),)) as context:
                state["sdk"] = version_identity(context, args.sdk, args.expected_sdk_sha)
                for protocol in (args.entry,) if args.entry else PROTOCOLS:
                    for variant in (args.case,) if args.case else VARIANTS:
                        # The HTTPS entries use reqwest's bundled WebPKI roots.
                        if variant == "trusted" and (not args.container_trust or protocol != "rtsp"):
                            continue
                        if variant == "expired" and protocol != "rtsp":
                            continue
                        state["cases"].append(run_case(context, protocol, variant, fixture_root, samples, args))
                    if protocol == "rtsp" and not args.case:
                        state["cases"].append(run_case(context, protocol, "stall", fixture_root, samples, args, cancel=True))
            if args.entry in (None, "rtsp") and args.case in (None, "expired"):
                state["nativeExpired"] = run_native_expiry(runtime, fixture_root, samples, args.native_refused_control)
    state["scratchRemoved"] = not Path(temporary.name).exists()
    state["pass"] = (bool(state["cases"]) and not any(case["failures"] for case in state["cases"])
                     and state["scratchRemoved"] and not state.get("nativeExpired", {}).get("failures"))
    if args.json:
        print(json.dumps(state, ensure_ascii=False, indent=2))
    else:
        for case in state["cases"]:
            print(case["protocol"], case["case"], "PASS" if not case["failures"] else case["failures"])
        if state.get("nativeExpired"):
            native = state["nativeExpired"]
            print("rtsp native expiry", native["failures"] or "PASS")
    return int(not state["pass"])


if __name__ == "__main__":
    sys.exit(main())
