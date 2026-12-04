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

The added unit tests cover camera network/auth/resource/TLS classifications, request snapshot isolation for a network and TLS failure sharing the same status code, vision decode/resource mapping, success as `AM_FAULT_NONE`, and query marshalling for both SDKs. The full vision crate suite reports 23 ignored tests, including runtime/model/GPU end-to-end tests. For the initial implementation candidate recorded above, no real HTTPS/TLS camera request or ORT inference failure was exercised; the review-repair section below adds synthetic HTTPS/TLS and a generated-model ORT failure run. Linux and other platforms, device/field use, and remote CI for the local SHA remain unverified; the branch was not pushed.

## Review repair: synchronous and asynchronous fault-class parity

The review of local candidate `d04cb7d1a14b9684ccb14faae75a0c48b69356df` found that synchronous last-error history lost classifications while async records retained classes 2/1/3/5 for auth/network/resource/decode. Two local commits repair this: `1e5d0f1df9e4c60c5e2f173e2a09d09426eb03a9` records detailed camera capture failures for sync callers (including final-auth status mapping), and `7066c393d831f2f499b861423e5dac0e3b817dc5` writes the vision sync error detail from the terminal request record. Candidate branch remains `handoff/issue17-async-snapshot`; no ABI structures or layout changed. A successful sync call does not overwrite the last failure; request snapshots remain immutable and independent by request ID.

### Reproduction environment and artifacts

- Windows x64, local Release DLLs built from candidate `7066c393d831f2f499b861423e5dac0e3b817dc5` using `am-camera-ffi/shared-frames,am-vision-ffi/shared-frames`.
- `am_camera.dll` SHA-256: `1AE00B41D416B7BC94FED52AA2CD0413F629C6B788A8505E0C0A09E9D6A9C87C`.
- `am_vision.dll` SHA-256: `70E81EF2EBFC1E23D5B093724EDCA6B9E26478997BB9339D0E5E44D1656AA711`.
- Synthetic C ABI loopback fixtures and logs are under ignored `.local/evidence/pr30-r1/`; build output is isolated in `.local/build/pr30-r1/`. No field device or remote service was contacted.

### Repair verification (actual exit codes)

| Command | Exit | Result |
| --- | ---: | --- |
| `cargo fmt --check` | 0 | Clean after applying rustfmt to the new vision test import |
| `cargo test --locked --offline -p am-camera-ffi --lib` | 0 | 140 passed, 25 ignored |
| `cargo test --locked --offline -p am-vision-ffi --lib` | 0 | 89 passed, 23 ignored |
| `cargo clippy --locked --offline --all-targets -p am-camera-ffi -p am-vision-ffi -- -D warnings` | 0 | Clean |
| `cargo build --locked --offline --release --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames -p am-camera-ffi -p am-vision-ffi` | 0 | Release DLLs built; MSVC emitted its import-library creation warnings |
| `python -B .local/evidence/pr30-r1/fresh.py` | 0 | New-source C ABI sync/async parity: auth `503/2`, network `506/1`, resource `8/3`, decode `509/5` |
| `python -B .local/evidence/pr30-r1/cam.py` | 0 | TLS `506/6` both paths; auth retry sync `504/2`; network failure then success retains prior request snapshot |
| `python -B .local/evidence/pr30-r1/vis.py` | 0 | Synthetic ONNX Gather out-of-range ran in ORT; sync and async both return `1019/AM_FAULT_NONE`; subsequent success and previous request snapshot retain their own states |
| `python -B .local/evidence/pr30-r1/gates.py` | 0 | fmt, three generators, ABI freeze, bindings, doc coverage, boundary, zero semantics, whitespace, and ABI diff each reported exit 0; baseline `98532464` |

The first vision test compile attempt exited 101 because the fault-class constants are `i32` while the record stores `u32`; casts were corrected and the final suite passed. The first formatting check for that test import exited 1; `cargo fmt` corrected it and the final check passed. A preceding attempt to test the sync helper before exposing it to the sibling test module also exited 101; the helper visibility was narrowed to the parent module and the final suite passed. The first stricter C ABI vision assertion exited 1 because its harness incorrectly expected a successful call to clear the historical `amv_get_last_error`; the harness now asserts that the old failure remains after success, matching the contract, and the final run passed.

### Current limits

The C ABI camera fixtures use synthetic local HTTP/TLS endpoints and new source handles. The ORT fixture is a generated synthetic Gather model, not a production model; its inference failure maps to `AM_FAULT_NONE` under the existing mapping, so this confirms parity for that actual ORT failure only. Real camera/device traffic, trusted RTSPS recovery and frame delivery, additional production ORT failure categories, Linux and other platforms, field use, and remote CI for the local candidate remain unverified. The prior review evidence and outputs remain preserved under `.local/evidence/pr30-review-d04cb7d1/`.

## Shared-source alias request-error isolation

Independent review of local candidate `d04cb7d1a14b9684ccb14faae75a0c48b69356df` reproduced request-error leakage across `reuse=1` handles. `alias.log` records shared source IDs, A sync output-format failure `509/5`, and B changing from `0/0` to `509/5` without submitting a request. The earlier baseline log records A `509/0` and B unchanged `0/0`.

Implementation candidate: `7b1a92553469e5ab6a4f3a39d8b62b8bdc2f577e` on `handoff/issue17-async-snapshot`. Request-specific sync and async capture errors now update the initiating source handle only. The existing source-worker broadcast remains for real shared-source failures and excludes aliases whose close has begun. Closing an alias preserves its last-error snapshot for reads until destroy; no status code or ABI layout changed. Controlled source hashes are registered in `sdk-source-revisions.json`.

### Reproduction environment and artifacts

- Windows x64 synthetic loopback, random port, two source handles opened with `reuse=1`; Release output is isolated in `.local/build/pr30-aliasfix-712bade2/` and logs in `.local/evidence/pr30-aliasfix-712bade2/`.
- `am_camera.dll` SHA-256: `CD474FC95E7B95F0CDC2C62BF3984CCF4D7FFBB41CC9B9F7CEC6B18B4EF8628A`.
- `am_vision.dll` SHA-256: `06AD0F524351BB08F5BBE344096D93F5C2156A8F8325B1E5F6D035EF32EBF76B`.
- `sources::tests::request_failure_is_handle_scoped_while_source_failure_broadcast_skips_closed_aliases` verifies handle-only request writes, active-alias source-failure broadcast, closed-alias exclusion, and closed status.

### Verification results (actual exit codes)

| Command | Exit | Result |
| --- | ---: | --- |
| `cargo fmt --check` | 0 | Clean |
| `cargo test --locked --offline -p am-camera-ffi --lib` | 0 | 141 passed, 25 ignored, including the alias scoping/broadcast/close test |
| `cargo test --locked --offline -p am-vision-ffi --lib` | 0 | 89 passed, 23 ignored |
| `cargo clippy --locked --offline --all-targets -p am-camera-ffi -p am-vision-ffi -- -D warnings` | 0 | Clean |
| `cargo build --locked --offline --release --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames -p am-camera-ffi -p am-vision-ffi` | 0 | Release DLLs built |
| `python -B .local/evidence/pr30-aliasfix-712bade2/fresh.py` | 0 | C ABI sync/async auth `503/2`, network `506/1`, resource `8/3`, decode `509/5` |
| `python -B .local/evidence/pr30-aliasfix-712bade2/cam.py` | 0 | TLS `506/6` both paths; auth retry `504/2`; success and prior request snapshot retained |
| `python -B .local/evidence/pr30-aliasfix-712bade2/vis.py` | 0 | Synthetic ORT Gather failure `1019/0` same in sync/async; success preserves history |
| `python -B .local/evidence/pr30-aliasfix-712bade2/alias.py` | 0 | Sync A decode failure did not affect B; async B network failure did not affect A; success and closed-alias history retained; surviving A remained callable |

The alias log's core outputs were: `sync decode ... A (509, 5) B (0, 0)`; `async network [3, 506, 1] A (509, 5) B (506, 1)`; `async recovery [2, 0, 0] ... held failure [3, 506, 1]`; and after close, B stayed `506/1` while A remained callable. These runs used local synthetic endpoints only; no field device or remote service was contacted.

Remote CI for the local candidate, Linux/other platforms, trusted RTSPS camera recovery/frame delivery, and field use remain unverified. Earlier independent review evidence is preserved under `.local/evidence/pr30-independent-712bade2/`.

### Final document gate rerun

After updating the alias-isolation changelog, contract, integration note, and release status for this candidate, the following repository gates were rerun on `7b1a92553469e5ab6a4f3a39d8b62b8bdc2f577e` plus the current documentation diff. Every command exited 0:

| Command | Exit |
| --- | ---: |
| `cargo fmt --check` | 0 |
| `node scripts/sdk/generate-abi.mjs --check` | 0 |
| `node scripts/sdk/generate-python-abi.mjs --check` | 0 |
| `node scripts/sdk/generate-rust-abi.mjs --check` | 0 |
| `node scripts/sdk/freeze-abi.mjs --check` | 0 |
| `node scripts/sdk/check-bindings.mjs --check` | 0 |
| `node scripts/sdk/check-doc-coverage.mjs --check` | 0 |
| `node scripts/sdk/check-boundary.mjs` | 0 |
| `node scripts/sdk/check-zero-semantics.mjs --check` | 0 |
| `git diff --check` | 0 |

The rerun output and exit ledger are in the ignored worktree evidence directory `.local/evidence/pr30-repair-gates-712bade2/`; this is a documentation gate rerun, while the code, C ABI loopback, FFI, ORT, release, format and clippy results above were run for the same implementation candidate and are preserved in `.local/evidence/pr30-aliasfix-712bade2/`.
