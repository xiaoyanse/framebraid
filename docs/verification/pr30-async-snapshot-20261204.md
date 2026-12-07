# PR #30 async request fault snapshots

Implementation commit: `dd6fca866bc1d81cabbd4170ce4269d363d597f7` on `handoff/issue17-async-snapshot` (local candidate; not pushed). Contract-first parent: `539e6953f3f5f47bcaee0673a6bf047d88858a29`. No C ABI structure or layout changed.

Note added 2026-12-07: TLS-related content in this record describes the transport-security classes that were removed with the camera encrypted-input removal (2026-12-07); the readings below are kept as history and no longer represent the delivery scope.

The camera request record stores the classification from the original capture failure, preserving TLS as `AM_FAULT_TLS` even though TLS and network failures share `AM_ERR_CAMERA_UNREACHABLE`. Resource and decode failures retain their existing classes. Vision request records store the existing classification derived from the request error mapping. Both query paths read the value from the request record. Success stays `AM_FAULT_NONE`; request snapshots remain independent by request ID and do not inherit or overwrite another request's failure. `sdk-source-revisions.json` registers the controlled source changes; the ABI freeze remains unchanged.

## Local verification

All commands ran from the PR #30 worktree on Windows. Exit codes are the actual command results. (Note added 2026-12-06: that worktree was recycled; its evidence was moved with its original relative layout to the repository-ignored directory `.local/archive/worktrees-20261206/pr30/`, so the worktree-relative paths below no longer resolve.)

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

The review of local candidate `f3239f54d183a866ae38a75fea301da65b7bd704` found that synchronous last-error history lost classifications while async records retained classes 2/1/3/5 for auth/network/resource/decode. Two local commits repair this: `a8a831932c4a3a1cc990ae6942fe840531a1966c` records detailed camera capture failures for sync callers (including final-auth status mapping), and `d7fd76b68cfc919278fafdc7c06dc000de1408fc` writes the vision sync error detail from the terminal request record. Candidate branch remains `handoff/issue17-async-snapshot`; no ABI structures or layout changed. A successful sync call does not overwrite the last failure; request snapshots remain immutable and independent by request ID.

### Reproduction environment and artifacts

- Windows x64, local Release DLLs built from candidate `d7fd76b68cfc919278fafdc7c06dc000de1408fc` using `am-camera-ffi/shared-frames,am-vision-ffi/shared-frames`.
- `am_camera.dll` SHA-256: `1AE00B41D416B7BC94FED52AA2CD0413F629C6B788A8505E0C0A09E9D6A9C87C`.
- `am_vision.dll` SHA-256: `70E81EF2EBFC1E23D5B093724EDCA6B9E26478997BB9339D0E5E44D1656AA711`.
- Synthetic C ABI loopback fixtures and logs are under ignored `.local/evidence/pr30-r1/`; build output is isolated in `.local/build/pr30-r1/`. No field device or remote service was contacted. (Note added 2026-12-06: moved to `.local/archive/worktrees-20261206/pr30/evidence/pr30-r1/` and `.local/archive/worktrees-20261206/pr30/build/` with the recycled worktree.)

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
| `python -B .local/evidence/pr30-r1/gates.py` | 0 | fmt, three generators, ABI freeze, bindings, doc coverage, boundary, zero semantics, whitespace, and ABI diff each reported exit 0; baseline `54ed527c` |

The first vision test compile attempt exited 101 because the fault-class constants are `i32` while the record stores `u32`; casts were corrected and the final suite passed. The first formatting check for that test import exited 1; `cargo fmt` corrected it and the final check passed. A preceding attempt to test the sync helper before exposing it to the sibling test module also exited 101; the helper visibility was narrowed to the parent module and the final suite passed. The first stricter C ABI vision assertion exited 1 because its harness incorrectly expected a successful call to clear the historical `amv_get_last_error`; the harness now asserts that the old failure remains after success, matching the contract, and the final run passed.

### Current limits

The C ABI camera fixtures use synthetic local HTTP/TLS endpoints and new source handles. The ORT fixture is a generated synthetic Gather model, not a production model; its inference failure maps to `AM_FAULT_NONE` under the existing mapping, so this confirms parity for that actual ORT failure only. Real camera/device traffic, trusted RTSPS recovery and frame delivery, additional production ORT failure categories, Linux and other platforms, field use, and remote CI for the local candidate remain unverified. The prior review evidence and outputs remain preserved under `.local/evidence/pr30-review-d04cb7d1/`.

## Shared-source alias request-error isolation

The independent double-handle write-leak reproduction belongs to candidate `fe9cd0e848aff5581049de85eb257182a0e96d9f`: `.local/evidence/pr30-independent-712bade2/alias.log` records A sync decode failure `509/5` followed by B changing from `0/0` to `509/5` without a request. The older comparison `f3239f54d183a866ae38a75fea301da65b7bd704` is represented by `baseline-alias.log`, where B remains `0/0`; it is not the leaking candidate.

The code fix is committed as `b0398a61a12fcfadf323a17b69e9391697ecd91f` on `handoff/issue17-async-snapshot`. Request-specific sync and async capture errors update only the initiating handle; actual source-worker failures still broadcast to open aliases, and a closing alias is excluded. Closing preserves its last-error snapshot until destroy. Status codes and ABI layout are unchanged; controlled source hashes are registered in `sdk-source-revisions.json`.

### DLL identity and independent rerun

- The developer-provided DLLs from the earlier round self-reported source commit `fe9cd0e848aff5581049de85eb257182a0e96d9f` with `source_state=dirty`; `developer-notes.log` records camera SHA-256 `CD474FC95E7B95F0CDC2C62BF3984CCF4D7FFBB41CC9B9F7CEC6B18B4EF8628A` and vision SHA-256 `06AD0F524351BB08F5BBE344096D93F5C2156A8F8325B1E5F6D035EF32EBF76B`. These identities are distinct from the clean source commit and do not establish an exact source tree for those DLLs.
- This round independently rebuilt Release DLLs from clean source candidate `99bf75a8d514a0bd02d0de504f37028cbd803258`. `identity.log` records camera SHA-256 `bc8c37495ed1efb9ea77cbf5773a1806909642ed53270fdc1c733ba26c1b12ae` and vision SHA-256 `14be49f0d6aede1a7ea8e1249524976a380ff8269ec09381ad100643a69cc2c0`, both with `source_state=clean`.
- `alias-lifecycle.log` from the clean independent DLLs confirms shared source IDs, sync A decode failure with B still `0/0`, async B network failure `506/1` while A retains `509/5`, success and held failure snapshot preservation, snapshot readability after B is destroyed, and a surviving A handle remaining callable after B closes.
- The independent clean Release build and functional evidence are all under the main repository `.local/evidence/pr30-independent-bffba684/`: `release.log` and `identity.log` bind both DLLs to source `99bf75a8...` with `source_state=clean`; `fresh.log` and `current.log` cover public sync/async auth, network, resource, decode, TLS, retry and snapshot behavior; `alias.log` and `alias-lifecycle.log` cover shared-handle request isolation and lifecycle; `vis.log` and `budget-only.log` contain the synthetic ORT Gather/resource cases. `ledger.jsonl` records the actual command and exit code for each run. Release build, camera and vision FFI suites, clippy, identity, alias, alias-lifecycle, fresh, current, vis and budget-only commands exited 0. The camera suite includes `sources::tests::request_failure_is_handle_scoped_while_source_failure_broadcast_skips_closed_aliases`, covering request-only updates, broadcast to open aliases, and closed-alias exclusion.

### Verification results (actual exit codes)

The earlier `.local/evidence/pr30-r1/` records belong to candidate `d7fd76b68cfc919278fafdc7c06dc000de1408fc`; the later `.local/evidence/pr30-aliasfix-712bade2/` loopback logs match the developer-provided DLL hashes identified above and are evidence for those dirty DLL bytes, not for a clean `b0398a6...` build. Current independent functional, ORT and clean Release evidence is in the main repository `.local/evidence/pr30-independent-bffba684/` and is bound by `identity.log`/`ledger.jsonl` to source `99bf75a8d514a0bd02d0de504f37028cbd803258`, `source_state=clean`, and the DLL hashes listed above. The leaking-candidate review and old comparison remain in `.local/evidence/pr30-independent-712bade2/`.

These runs use synthetic local loopback endpoints only. Trusted RTSPS recovery to LIVE, frame delivery and subsequent I/O, Linux/other platforms, field use and remote CI remain unverified.

### Final document gate rerun

After updating the alias-isolation changelog, contract, integration note, and release status for this candidate, the following repository gates were rerun on `b0398a61a12fcfadf323a17b69e9391697ecd91f` plus the current documentation diff. Every command exited 0:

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

The ignored worktree directory `.local/evidence/pr30-repair-gates-712bade2/` contains only the document-gate rerun output and exit ledger; it is not the source for functional or ORT evidence. (Note added 2026-12-06: moved to `.local/archive/worktrees-20261206/pr30/evidence/pr30-repair-gates-712bade2/` with the recycled worktree.) Those results and the clean Release DLL identity are in the main repository `.local/evidence/pr30-independent-bffba684/`, bound to candidate `99bf75a8...` as detailed above.

### DLL evidence attribution correction

On the documentation-only correction, `node scripts/sdk/check-doc-coverage.mjs --check` exited 0 and `git diff --check` exited 0. The final commit diff whitespace check is reported with the local documentation commit; no ABI or generated binding files changed.
