# PR #30 async request fault snapshots

Implementation commit: `ce92d92ca8c41268dcd6b9779c5049f9dae32f1c` on `handoff/issue17-async-snapshot` (local candidate; not pushed). Contract-first parent: `3050c50225fa66e6e2bc9b385b13b1cb75a0001d`. No C ABI structure or layout changed.

The camera request record stores the classification from the original capture failure, preserving TLS as `AM_FAULT_TLS` even though TLS and network failures share `AM_ERR_CAMERA_UNREACHABLE`. Resource and decode failures retain their existing classes. Vision request records store the existing classification derived from the request error mapping. Both query paths read the value from the request record. Success stays `AM_FAULT_NONE`; request snapshots remain independent by request ID and do not inherit or overwrite another request's failure. `sdk-source-revisions.json` registers the controlled source changes; the ABI freeze remains unchanged.

## Local verification

All commands ran from the PR #30 worktree on Windows. Exit codes are the actual command results.

| Command | Exit | Result |
| --- | ---: | --- |
| `cargo fmt --check` | 0 | Formatting clean |
| `cargo test -p am-camera-ffi --lib` | 0 | 138 passed, 25 ignored |
| `cargo test -p am-vision-ffi --lib` | 0 | 88 passed, 23 ignored |
| `cargo clippy -p am-camera-ffi -p am-vision-ffi --all-targets -- -D warnings` | 0 | Clean |
| `node scripts/sdk/generate-abi.mjs --check` | 0 | 171 functions; 3 C headers |
| `node scripts/sdk/generate-python-abi.mjs --check` | 0 | 97 structures; 171 functions |
| `node scripts/sdk/generate-rust-abi.mjs --check` | 0 | 97 structures; 678 fields; 36 files |
| `node scripts/sdk/freeze-abi.mjs --check` | 0 | 11 frozen artifacts unchanged |
| `node scripts/sdk/check-bindings.mjs --check` | 0 | Pass |
| `node scripts/sdk/check-doc-coverage.mjs --check` | 0 | Pass |
| `node scripts/sdk/check-boundary.mjs` | 0 | 7 SDK crates; 323 controlled source files; no business or external local dependencies |

The first camera test invocation returned exit 1 during compilation because the new detailed capture result still had several `i32` error returns and the test fixture matched the old error type. The return conversions and fixture were corrected; the complete camera crate suite above then passed. No behavior or test threshold was relaxed.

## Coverage and limits

The added unit tests cover camera network/auth/resource/TLS classifications, request snapshot isolation for a network and TLS failure sharing the same status code, vision decode/resource mapping, success as `AM_FAULT_NONE`, and query marshalling for both SDKs. The full vision crate suite reports 23 ignored tests, including runtime/model/GPU end-to-end tests. No real HTTPS/TLS camera request or real ORT inference failure was exercised. Linux and other platforms, device/field use, and remote CI for this local SHA remain unverified; the branch was not pushed.
