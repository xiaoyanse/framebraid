"""Unix 运行库构建共用执行步骤：归档摘要、源码解包、带日志的命令执行；不含配方与断言常量。"""
import hashlib
import json
import subprocess
import tarfile
import time
from pathlib import Path


def sha256_stream(handle):
    hasher = hashlib.sha256()
    for chunk in iter(lambda: handle.read(1048576), b""):
        hasher.update(chunk)
    return hasher.hexdigest()


def digest(path):
    with Path(path).open("rb") as handle:
        return sha256_stream(handle)


def command_output(description, command):
    completed = subprocess.run([str(item) for item in command], capture_output=True, text=True)
    if completed.returncode != 0:
        raise ValueError(f"{description}失败（退出码 {completed.returncode}）：{completed.stderr.strip()}")
    return completed.stdout


def run_step(description, command, log_path, cwd, env=None, ledger=None):
    argv = [str(item) for item in command]
    started = time.monotonic()
    with Path(log_path).open("wb") as log:
        completed = subprocess.run(argv, stdout=log,
                                   stderr=subprocess.STDOUT, cwd=str(cwd), env=env)
    if ledger is not None:
        with ledger.open("a", encoding="utf-8") as handle:
            handle.write(json.dumps({"argv": argv, "cwd": str(cwd), "log": str(log_path),
                                     "exit": completed.returncode,
                                     "elapsedSeconds": round(time.monotonic() - started, 3)}) + "\n")
    if completed.returncode != 0:
        raise ValueError(f"{description}失败（退出码 {completed.returncode}），日志：{log_path}")


def extract_source(archive, source_root, resume, top_dir):
    source_root.mkdir(parents=True, exist_ok=True)
    dest = source_root.resolve()
    source_dir = source_root / top_dir
    with tarfile.open(archive) as package:
        if resume and source_dir.is_dir():
            for member in package:
                if member.isfile():
                    actual = (dest / member.name).resolve()
                    if not actual.is_relative_to(dest):
                        raise ValueError("源码成员越界：" + member.name)
                    if not actual.is_file():
                        raise ValueError("续建源码缺失文件：" + member.name)
                    if digest(actual) != sha256_stream(package.extractfile(member)):
                        raise ValueError("续建源码已变化：" + member.name)
            return source_dir
        members = package.getmembers()
        for member in members:
            if not (member.isfile() or member.isdir()):
                raise ValueError("源码归档含非常规成员：" + member.name)
            if not (dest / member.name).resolve().is_relative_to(dest):
                raise ValueError("源码成员越界：" + member.name)
        try:
            package.extractall(source_root, members=members, filter="data")
        except TypeError:
            package.extractall(source_root, members=members)
    if not (source_dir / "configure").is_file():
        raise ValueError("源码根目录不符合冻结归档")
    return source_dir
