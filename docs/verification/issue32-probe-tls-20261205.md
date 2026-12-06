# Issue #32 probe TLS status verification

## Candidate and scope

Implementation commit: `9612435f2a29edfee3aa0741769e95630ce7c15f` on `codex/issue32-probe-tls`, based on `f54832ae03f5e49740638315b48836b243792da7`. The local Windows x64 Release DLL SHA-256 is `13c902288e30f849b755c91c0fbcd50c34a7c49be08d3f97fe90fe3e1b5ddf34`. It was built from the same source tree before the commit existed, so the build identity was dirty; a clean pinned post-commit DLL gate remains pending. Build output: `.local/build/issue32-probe-tls`; runtime: the existing local Windows FFmpeg `ffmpeg-build-20261026`. No remote CI was run. (Note added 2026-12-06: the original worktree was recycled; its artifacts were moved with their original relative layout to the repository-ignored directory `.local/archive/worktrees-20261206/issue32-probe-tls/`, so the worktree-relative paths in this record no longer resolve.)

## Verification

| Check | Result |
| --- | --- |
| `cargo test -p am-camera-ffi tls_probe_failures_are_distinct_and_other_statuses_are_preserved` | Exit 0; 1 passed, 168 filtered. Covers TLS subtypes, network, timeout, auth, unsupported, resource and closed mappings. |
| `cargo build -p am-camera-ffi --release --features shared-frames` | Exit 0; Windows x64 Release DLL built. Linker emitted its library creation message as a warning. |
| HTTPS ISAPI untrusted-certificate loopback using `test-camera-tls-fault.py` fixture and `run_case` | Exit 0. Capture returned `506/AM_FAULT_TLS`; probe returned `AM_PROBE_TLS=6`. TLS-rejection count advanced from 1 to 2 after the probe; HTTP requests remained 0 and plaintext-on-TLS remained 0. The fixture uses a synthetic loopback CA. |
| Independent public C ABI Windows x64 probe matrix | Implementation DLL SHA-256 matched the build above. HTTPS ISAPI untrusted and RTSPS untrusted changed from legacy status 3 to 6. Plain RTSP remained 0; RTSPS stall remained 1; HTTPS refused remained 3; RTSPS refused remained 1. Legacy DLL SHA-256: `73e8c1ce9f51f06ace76f35e152d5693188e4c57378fa9fda629b878ba893b1c`. |
| `python scripts/sdk/test-camera-probe.py --dll-dir .local/build/issue32-probe-tls/release --runtime-dir <runtime>` | Exit 0; prior probe statuses, independent candidates, credential isolation, parallel admission and closing ownership passed. |
| `cargo fmt --all -- --check` | Exit 0. |
| `cargo clippy -p am-camera-ffi --all-targets -- -D warnings` | Exit 0. |
| ABI generators: `generate-abi.mjs --check`, `generate-rust-abi.mjs --check`, `generate-python-abi.mjs --check`, `generate-csharp-types.py --check` | Each exit 0. |
| `node scripts/sdk/freeze-abi.mjs --check` | Exit 0; 11 frozen artifacts, ABI 1.9 / 65545, r19. |
| `node scripts/sdk/check-bindings.mjs` | Exit 0; 4 structures, 32 fields, 0 issues. |
| `python scripts/sdk/test-language-bindings.py --output <absolute worktree>/.local/tests/issue32-bindings` | Exit 0; Python syntax/ownership and C# compile passed. (2026-12-06: moved to `.local/archive/worktrees-20261206/issue32-probe-tls/tests/issue32-bindings` with the recycled worktree.) |
| `node scripts/sdk/check-doc-coverage.mjs` | Exit 0; 201 symbols, 0 unmentioned, 0 stale allowances. |
| `node scripts/sdk/check-boundary.mjs` | Exit 0; 324 source files, 0 business dependencies, 0 external local paths. |
| `node scripts/sdk/check-zero-semantics.mjs` | Exit 0; 0 problems. |
| `npx --yes @fission-ai/openspec validate probe-tls-status --strict` | Exit 0; change valid. |
| r18 archive comparison with `git show f54832a:sdk/abi/freeze-v1.json` | Exit 0; archive byte-identical, SHA-256 `ce9d34ade7aa9dfc5a4376ce2702d6e0dcb6034e923d89a6beeef73efaec5259` (2076 bytes). |

## Limits

The TLS test above exercised the changed probe through the existing synthetic ISAPI loopback and independently checked the fixture counter delta. A clean pinned post-commit Release DLL rerun remains pending. This does not establish TLS mapping behavior on Linux/Android or other backends, real camera behavior, field acceptance, or release readiness. Existing PR #26 Linux x86_64 TLS loopback predates this status addition and does not cover it.
