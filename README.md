# FrameBraid SDK

[v0.13.0](https://github.com/xiaoyanse/framebraid/releases/tag/v0.13.0) · 2026-12-25 · [Verification / 验证](docs/RELEASE_STATUS.md) · C ABI 2.3 · [Release notes / 发布说明](sdk/RELEASE-NOTES.md).

v0.12.0 C# bindings add continuous JPEG pulls, encoded image batches, statistics and limits. See [examples](sdk/examples/README.md).

v0.12.0 C# bindings expose `SdkVersion.Camera()` and `SdkVersion.Vision()` before initialization. See [integration](sdk/INTEGRATION.md). These helpers are absent from the v0.11.0 binding package.

Development builds include the RKNN backend. Android arm64 `libam_vision.so` passed synthetic FP16 and INT8 cases. Linux ARM64 passed stub tests only. Linux RK3588 hardware remains unverified. Windows DLLs do not support RKNN. Supply the runtime separately pending distribution clearance. [Evidence](docs/verification/rknn-20261218.md).

![FrameBraid SDK — Media SDK and Vision SDK](assets/brand/framebraid-banner.webp)

[简体中文](README.zh-CN.md) · [Documentation](docs/README.md) · [Getting started](docs/GETTING_STARTED.md) · [Roadmap](docs/ROADMAP.md)

[![CI](https://github.com/xiaoyanse/framebraid/actions/workflows/ci.yml/badge.svg)](https://github.com/xiaoyanse/framebraid/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/xiaoyanse/framebraid)](https://github.com/xiaoyanse/framebraid/releases) [![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

**Reusable camera, video and ONNX inference building blocks for native applications.**

FrameBraid is delivered as two DLLs with a C ABI for C, C++, C# and Python; the Rust sources in this repository are published for reference. One repository contains two components:

| Component | Purpose |
| --- | --- |
| **FrameBraid Media SDK** | ISAPI images, RTSP encoded streams, decoded frames, standalone decoding and pixel conversion |
| **FrameBraid Vision SDK** | ONNX execution, bounded asynchronous work, raw tensors, profile-based postprocessing, multi-model orchestration via the inference pool, and explicit device targeting (adapter-substring selector) |

**Previous release: v0.10.0 published (2026-12-09; https://github.com/xiaoyanse/framebraid/releases/tag/v0.10.0).** [Releases](https://github.com/xiaoyanse/framebraid/releases). v0.10.0 is **C ABI 2.2** (`AM_ABI_VERSION` 131074): minor 2.1 → 2.2 adds the managed RTSP authentication guard as a compatible addition (`auth_guard` opt-in, default off — camera lock-out prevention with STRICT terminal-state latching and `AM_EVENT_AUTH_REJECTED`; callers declaring the old struct sizes need no change), plus the pre-existing credential-race fix and two Rust convenience-layer items (structured open errors, the typed subscription terminal accessor) that do not touch the C ABI — see the [release notes](sdk/RELEASE-NOTES.md). The previous published release v0.9.0 (2026-12-08, https://github.com/xiaoyanse/framebraid/releases/tag/v0.9.0) is **C ABI 2.1** (`AM_ABI_VERSION` 131073): the major step 1.9→2.0 removes encrypted camera input (`rtsps://` streams, HTTPS MJPEG, ISAPI HTTPS — rejected at the entry, see the [migration guide](docs/MIGRATION.md)), and minor 2.1 adds the RKNN backend contract (`AM_BACKEND_RKNN=5`, sixth backend-matrix row, optional `npu` probe member — engine implementation in progress, field-tested not yet); it ships Windows x64, Linux x86_64 and Linux ARM64 binaries (Android does not ship in this version), and Windows hosts need the Microsoft Visual C++ 2015–2022 Redistributable x64 — see the [release notes](sdk/RELEASE-NOTES.md). The previous published release v0.8.7 is at **C ABI 1.9** (compatible additions: **1.9 device-resident outputs with a declarative delivery filter, and the GPU frame encode input `amc_frame_encode_gpu`** — both opt-in, callers not using them behave exactly as on 1.8, see the [migration guide](docs/MIGRATION.md); the 1.9 interface was declared by the source-only v0.8.4 and v0.8.6 is the first release shipping it as Windows binaries; 1.4 inference pool orchestration API — one call loads k shard models with a prebuilt lane→shard mapping, 8-lane GPU-direct dual-shard measured 194.8 items/s ≈ 97% of 8×25 fps demand; 1.5 opt-in GPU NV12 cascade input with one source copy, optional ROI batch 4 and a session-level CUDA FP32 parity option, default per-ROI; **1.6 device-targeting selector** — pick a specific GPU adapter by description substring for inference (DirectML on the Intel iGPU verified end-to-end: 4-lane D3D11VA decode + 4-lane DML inference, 10-minute concurrent window) and hardware decode; omitting it keeps prior behavior; 1.7 RTMP stream status export `amc_stream_get_status` — read-only connection/reconnect-attempts/pushed-bytes/backoff/last-failure snapshot for RTMP sessions, verified by the first loopback real-server gate (MediaMTX); **1.8 GPU-frame direct input on OpenVINO GPU sessions** — D3D11 NV12 textures via the OV remote chain, verified on Intel Arc (identity zero-drift, parity vs the CPU pixel path, fallback matrix, dual-caliber performance quantification), three documented path limits (classify center-crop / single-frame-size streams / dual-input affinity archives) explicitly rejected on the OV remote path — deployment requires the OV runtime to ship the GPU plugin). v0.8.6 also fixes `amc_frame_encode` wrongly rejecting tight or width-aligned NV12 views (false `invalidArgument` since v0.3.0), carries the fair-executor lost-wakeup fix of the Rust `am-vision` crate (also shipped by the maintenance release v0.8.5, cut from v0.8.3 without the 0.8.4 changes) and is the first release whose DLLs carry Windows file properties. v0.8.7 is a Windows fix release: it fixes the unload hooks that never ran (a per-round leak for hosts that repeatedly load and unload the two libraries in one process), makes the FFmpeg runtime components resolve their dependencies from the runtime directory (no PATH change needed; needs Windows 8 / Server 2012 or later) and stops FILE-source read-back from dropping the first packet — C ABI, exports and layouts unchanged; this release ships Windows x64 binaries only, see the [release notes](sdk/RELEASE-NOTES.md) and the [release validation record](docs/verification/sdk-v087-release-20261203.md). v0.8.3 also ships the vision CUDA dependency preload (internal hardening — GPU inference entries no longer depend on DLL search order) and frozen per-profile reference outputs with the consumer checker `scripts/sdk/reference-check.py`. v0.7.2 quality batch: pool-exit detach hang root-fixed (the strict-parity fail-mode 0xC0000409 exit eliminated with it), multi-session cold start verified, camera-gate harness rebuilt (all 20 gates green). Plus a batching registry TOCTOU race fix and Python/C# inference pool wrappers. The validated target is **Windows x64 CPU + hardware-decode probing** — GPU figures are research measurements on the release machine (RTX 5060, CUDA ORT), see the [integration guide](sdk/INTEGRATION.md); the encode, archive-write and streaming entries are code-enabled on Linux and Android (per-platform verification status: [validation scope](docs/RELEASE_STATUS.md)); macOS/iOS binaries and formal GPU inference acceptance are separate. The previous release v0.9.0 (published 2026-12-08) is at C ABI **2.1**; v0.10.0 adds the C ABI **2.2** compatible addition — the managed RTSP authentication guard (`auth_guard`, opt-in, default off: zero behavior change unless enabled), verification status in [RELEASE_STATUS](docs/RELEASE_STATUS.md); the [migration guide](docs/MIGRATION.md) covers the 1.9→2.0 encrypted-input removal and the 2.1→2.2 guard adoption.


## Distribution forms

The delivered and supported form is the DLL package; the source is published for reference only (2026-12-02 positioning):

- **Release assets — the delivered form.** Each published tag's GitHub Release carries the bare DLLs, the Windows x64 SDK zip, the source archive, `SHA256SUMS.txt` and `build-record.json` — see [releases](https://github.com/xiaoyanse/framebraid/releases) and the [prebuilt guide](docs/USE_PREBUILT.md). Match DLLs, headers and bindings to the same release. From v0.9.0, releases also carry the Linux x86_64 and Linux ARM64 SDK archives (`tar.gz`, `sdk/` layout mirroring the Windows zip) and their per-profile runtime archives — FFmpeg decode, FFmpeg encode and the ONNX Runtime CPU core; capability limits are in the [support boundaries](docs/SUPPORT.md).
- **Source — reference only.** The repository and the per-release source archive `FrameBraid-SDK-source-<ver>.zip` (git archive of the tagged commit) are published for reference and for self-maintained copies. Using the crates directly as Cargo dependencies is not recommended and receives no compatibility commitment or support; a team that needs the source copies the release it uses into its own repository and maintains that copy itself. Building is described under [Build from source](#build-from-source).
- **Registry — planned, not enabled.** Token-protected static hosting (plan B) is pre-authorized pending trigger conditions (second consumer / cross-machine CI). See the [roadmap](docs/ROADMAP.md) 2026-11-15 entry.

## Contents

- [Distribution forms](#distribution-forms)
- [Where it fits](#where-it-fits)
- [Media SDK](#media-sdk)
- [Vision SDK](#vision-sdk)
- [Measured highlights](#measured-highlights)
- [Build from source](#build-from-source)
- [Language integration](#language-integration)
- [Ownership, concurrency and failures](#ownership-concurrency-and-failures)
- [Validation and boundaries](#validation-and-boundaries)
- [Test observations](#test-observations)
- [Contribute and report](#contribute-and-report)
- [License](#license)

## Measured highlights

All figures come from recorded, reproducible runs on the release machine (Windows 11 x64, Intel Arc 140T + RTX 5060, CPU-only ONNX Runtime); see [validation status](docs/RELEASE_STATUS.md) for scope and links to raw records.

| Area | Measured result |
| --- | --- |
| Rust regression | 528 tests passing; clippy/fmt clean; source-fingerprint gate 291 files |
| ROI cascade (downstream-measured) | Small-object score 0.167 → 0.461, boxes 7 → 15 via ROI upscaling, not whole-frame resolution |
| Open-vocabulary e2e | bind → auto-injection → within-entry merge → hits/labels → re-bind, all asserted over real ORT (synthetic dual models) |
| Hardware decode matrix | H.264/H.265 360p–4K (incl. Main10) all D3D11VA-verified with software controls |
| Keyframe resync | Dropping a GOP prefix resumes exactly at the next IDR under both policies |
| RTSP fault handling | Stream-loss resume, in-flight close, bounded drain — 4/4 cases |
| FILE seek (real FFmpeg) | Three seek modes, EOF revival, loop replay and EXACT filter integration green |
| NV12 conversion (1080p) | 8.8 → 6.8 ms/frame (−23%) with bit-exact output (2⁴⁸² exhaustive parity) |
| Sampling cadence | 30 fps input effective delivery ≈ 29.5 fps (was ~16 before cadence fix) |
| Tensor direct write | −4.9 MB temporary allocation per 640×640 preprocess |
| Shared-frame pool | borrow P50 ≈ 22 µs, return ≈ 25 µs, publish ≈ 1 ms at 1080p |
| Explicit copy (1080p) | C# P50 ≈ 1 ms; Python ≈ 2.5–3.8 ms |
| Adaptive batching | Six-scenario real-ORT suite passed; off by default |
| Inference pool (8-lane GPU-direct, research rig) | 194.8 items/s ≈ 97% of 8×25 fps demand, zero rejections (dual-shard, batch-4, RTX 5060 + CUDA ORT) |
| Package validation | C/C++17/C#/Python examples run from the clean unpacked package |

Honest negatives are kept too: under the CPU-RGBA readback contract, hardware decode did **not** reduce process CPU time on the test GPUs (1/2/4 lanes consistent) — see [validation](docs/RELEASE_STATUS.md) before choosing backends.

## Where it fits

- Add camera acquisition to a desktop application or an existing Python service.
- Take individual or continuous ISAPI snapshots.
- Receive RTSP packets/frames, or decode H.264/H.265 data already acquired by another system.
- Run compatible ONNX models across languages through one native interface.
- Combine acquisition and inference, optionally sharing frames between trusted local processes.

The host owns device configuration, credential storage, business rules, persistence, alarms and UI. This is not a complete monitoring product, browser player, video editor or safety-certified control system.

## Media SDK

- RTSP H.264/H.265/MJPEG handling; encoded-packet and decoded-frame subscriptions.
- Local FILE source (v0.5.0): MP4 H.264/H.265 playback with EOF and queue draining; **seek (keyframe-before/after, exact), duration, rate and loop** — seek works from the EOF terminal state (playback revival).
- Standalone H.264/H.265 decoding from **complete Annex B access units**. Arbitrary network fragments are not complete-frame inputs.
- ISAPI HTTP Digest snapshots and bounded continuous acquisition. Actual rate depends on the camera and network.
- **Single-frame JPEG/PNG export** (v0.6.0): `amc_frame_encode` encodes any host-held pixel view to evidence bytes — stateless, all pixel formats, capacity-insufficient reports the required size.
- Pull/callback interfaces, bounded queues, metadata, scaling, pixel conversion and reconnect controls.
- Explicit hardware decode probing and automatic backend selection (D3D11VA preferred, DXVA2 where mapped, bounded CPU fallback); per-context worker budgets with live/peak statistics. Hardware readback is not guaranteed faster than CPU; consult the measured contracts.
- Advanced Rust RTSP callers can use `Reader::open_with_budget` and `read_packet_with_budget` to reserve SDK configuration/framing workspace before allocation. Rust callers can also inspect Annex B NAL units with `am_camera::media::codec::visit_access_units` without allocating a NAL list; commit caller state only after overall success.
- Stream probing from explicit endpoints. Rust `CameraEndpoint` generates credential-free ISAPI/main/sub addresses; this helper is not a separate C ABI device-management API.
- Explicit runtime directories and caller-injected credentials; no credential persistence.

Check runtime capabilities and contracts. H.265 decoding does not imply browser H.265 playback.

## Vision SDK

- ONNX Runtime integration, image preprocessing and structured results.
- Five **constrained model profiles**: Pose, Detect, Classify, Segment and OBB.
- **Open-vocabulary binding** (v0.5.0): `amv_vocab_bind` attaches a text-tower embedding table to dual-input detection models; runtime re-binding is atomic, image-path inference auto-injects the cached embeddings, per-box hit details (entry/prompt) support business filtering. Tokenizer pairing stays with the caller.
- **ROI cascade inference** (v0.6.0): `amv_infer_cascade_sync/async` runs full-frame primary detect → ROI generation (static + dynamic rules) → per-ROI crop/upscale → secondary detect → coordinate mapping in one call. Two independent model handles; per-ROI failure skips without failing the batch; `skipped_count` observability; vocab-bound models may serve as the secondary stage.
- **Cross-frame object tracking** (v0.6.0): `amv_tracker_*` — SORT-grade association decoupled from inference; deterministic matching, monotonic never-reused IDs, confirm/TTL semantics, unsmoothed pass-through output. Accepts boxes from any source (detect results, cascade secondary boxes, external detectors).
- Raw named tensor inputs/outputs for custom models within supported dtype/shape contracts.
- Synchronous, asynchronous and batch interfaces, status, notifications, acknowledgement and release.
- **Adaptive batching** (v0.2.0): explicit, bounded, off by default; aggregates AUTO submissions of compatible items on dynamic-batch-axis models into single physical batches. Fixed-batch-axis models are rejected rather than padded. Image items (including the GPU direct-transfer entry, whose preprocessing completes synchronously inside the submission call per §3.3a) participate on par with tensor items; CPU images and GPU frames batch in separate windows (different assembly domains), GPU assembly is device-side (no CPU readback).
- CPU/OpenVINO/CUDA selection with explicit device probing, allowlists and strict/fallback policies, plus layered execution diagnostics. CPU is validated here; other backends need separate dependencies and acceptance.
- Owned pixel inputs across languages: Python `owner.pixels().infer(...)` / C# `owner.Pixels().Submit(...)` keep the owner alive and locked through submission; async inputs use the default copy policy unless retained explicitly.
- Bounded model notification buffers (256 hints, drop-oldest) in Python/C# helpers; retain request IDs to query results after drops.
- Optional shared frames, enabled at build time and explicitly at initialization.
- **Device-resident outputs** (ABI 1.9 preview candidate; off by default): `device_resident_outputs` opts results into device memory behind an opaque token with per-tensor two-phase readout (`amv_result_device_readout`), declarative device filtering and an independent device-memory budget, while 0 keeps the full host-readback path unchanged (contract §3.6a).

This is not every YOLO version/export. Match the [profile catalog](crates/vision/resources/profiles.json). Model weights and their licenses are separate.

## Build from source

The downloaded Windows package is the delivered form; follow the [prebuilt guide](docs/USE_PREBUILT.md) — no compiling needed. Building from source serves readers of the reference sources and teams that maintain their own copy; a self-built copy is maintained by its builder.

Windows x64: Rust 1.90+, x64 MSVC build tools and Windows SDK (its resource compiler `rc.exe` embeds the DLL file properties). Fetch locked Cargo dependencies on the first build. Node.js/Python are for maintenance tools or Python examples, not prebuilt DLL loading.

Run from the repository root, keeping output outside the checkout:

```powershell
$env:CARGO_TARGET_DIR = (Join-Path $PWD '.local/build/current')
cargo build --workspace --locked
cargo build --release --locked -p am-camera-ffi -p am-vision-ffi --features am-camera-ffi/shared-frames,am-vision-ffi/shared-frames
```

The Release command outputs `am_camera.dll`, `am_vision.dll` and import libraries in `.local/build/current/release`. Both DLLs carry Windows file properties — file and product version from the package version, description, product name and copyright from `NOTICE` — for identifying an installed build by hand; compatibility decisions still go through the version API. Release DLLs up to v0.8.5 carry no file properties. Historical filenames, `amc_*`/`amv_*` symbols and crate names remain for compatibility; they do not require the original host application.

FFmpeg and ONNX Runtime are dynamically loaded. Pass compatible absolute runtime directories at initialization. A build does not prove runtime availability. See [getting started](docs/GETTING_STARTED.md) for a real-image call and dependency troubleshooting.

## Language integration

| Language | Entry point |
| --- | --- |
| Rust | Not a supported entry point: the crates are not published, and direct source dependencies receive no compatibility commitment or support (see [support boundaries](docs/SUPPORT.md)) |
| C / C++ | [Media header](sdk/include/am_camera.h), [Vision header](sdk/include/am_vision.h), [examples](sdk/examples/README.md) |
| C# | [Bindings](sdk/bindings/csharp), SafeHandle helpers and examples |
| Python | [Bindings](sdk/bindings/python), standard-library `ctypes` and context managers |

Rust-specific hardware/performance examples under the repository [`examples/`](examples/) directory use the sources directly; they are reference material for source readers. Four-language integration examples are under [`sdk/examples/`](sdk/examples/).

Choose static Rust consumption or DLL consumption in one process, not both runtime domains. Java wrappers, macOS/iOS binaries and GPU-inference acceptance are outside the initial Windows commitment; Linux and Android builds are code-enabled — see the [integration guide](sdk/INTEGRATION.md) and [validation scope](docs/RELEASE_STATUS.md).

## Ownership, concurrency and failures

- Release SDK allocations through the owning SDK, not caller `free`/`delete`.
- Request acknowledgement releases cache responsibility, not acquired result handles.
- Query each asynchronous request by its own ID: success reports `AM_FAULT_NONE`; failure snapshots carry the existing fault mapping and stay immutable until that request expires. Later requests do not overwrite or inherit another request's fault.
- Keep callbacks short, retain wrapper references and obey reentrancy restrictions.
- Queues/budgets are bounded: handle rejection, backpressure, stale frames and reconnect generations. No universal FPS, unlimited cameras or lossless delivery is promised.
- Preserve frame identity/timestamps when joining video and results. Display predictions are not new inference results.
- Drain children, callbacks and in-flight work before closing contexts/unloading SDK DLLs. Underlying FFmpeg/ORT may remain process-resident.

See the [integration guide](sdk/INTEGRATION.md) and [ABI contracts](docs/design/dual-dll-abi.md).

## Validation and boundaries

The v0.6.3 Windows x64 release passes **508 workspace Rust tests** (code identical to v0.6.2 — documentation-only release), generator-chain zero-drift checks and source-fingerprint boundary checks (**285 files**). Clean-package validation covers C/C++17/C#/Python examples; cascade and open-vocabulary e2e gates run over real ORT with synthetic dual models (hand-computed coordinate assertions); FILE seek integration runs on real FFmpeg. Hardware decode matrix (H.264/H.265, 360p–4K incl. Main10) is D3D11VA-verified with software controls; RTSP fault matrix (stream-loss resume, in-flight close) passed. New in 0.6.1–0.6.2: batching/image-batching, real-weights open-vocabulary and GPU-pipeline gates run on real hardware (FFI batch e2e, device-side batch assembly vs single runs, real text-tower vocab pipeline, vocab GPU/CPU parity, m2b-repro stability). v0.6.3 adds batching throughput-first guidance (fill-timescale `max_wait_ms`, non-divisible lane trap, `max_wait_ms=0` per-item semantics) retested on driver 621.14 with ORT 1.31/CUDA 13 (8-lane 100% fill 57.9 items/s; 6-lane trap alternation reproduces at 60% of shaped throughput). v0.6.4 adds multi-model ctx budget (staggered execution slot + estimate refinement): CPU-pixel dual-model batch 3/4 unlock with zero rejects (throughput 56.5/20.1; CPU-channel optimum stays batch 2 at 97.7); **GPU-frame dual-model batch 4 = 194.8 items/s with zero rejects (97.4% of the 8-lane 200 demand — effectively full-rate; dev-machine GPU / ORT 1.31 / CUDA 13 / driver 621.14)** — per-channel multi-model guidance in INTEGRATION. Field streams and long-duration acceptance remain registered as unverified. See [status](docs/RELEASE_STATUS.md) and the [v0.6.4 release](https://github.com/xiaoyanse/framebraid/releases/tag/v0.6.4).

The source checkout excludes runtime binaries, weights, credentials, business database and host UI. The separate Windows package includes matching CPU runtimes and their source/license materials. The extraction manifest is historical provenance, not a continuously updated release manifest; core files remain fingerprint-checked.

Beyond continuous integration, a separate integration-check workflow runs previously ignored tests on GitHub-hosted Windows/Ubuntu runners by exact test names (first run 2026-12-25, 59/59 on both runners); it triggers on pull requests to main, nightly schedule and manual dispatch, and is not merge-blocking yet — promotion requires 5 consecutive nightly runs with zero flaky failures. Since 2026-12-26 the Windows job additionally builds the release double DLL in-check and runs 47 DLL-level Python integration scripts from a checked-in list (`scripts/sdk/ci-gates/python-tier1.txt`). See `scripts/sdk/ci-gates/README.md` for the method and local equivalent reproduction.

From v0.9.0, the Linux x86_64 and Linux ARM64 binaries ship with software decode, CPU inference and CUDA inference on Jetson (first device-verification batch, 2026-12-08); on Linux the GPU frame input, the GPU NV12 cascade entry and hardware decoding answer `sdk.notSupported` (platform gate constant-false), and Android binaries do not ship in v0.9.0.

See [support boundaries](docs/SUPPORT.md), [current local validation](docs/RELEASE_STATUS.md) and [release checklist](docs/RELEASE_CHECKLIST.md). Historical plans do not supersede actual evidence.

v0.8.4 (ABI 1.9 preview candidate, released 2026-11-21 as a source-only release): the device-resident output implementation and GPU frame encode export passed the G.2 dual-path back-compat gate (2026-11-21) and the full workspace gate set (fmt/clippy/workspace/boundary/freeze/doc-coverage/zero-semantics), with three non-blocking leftovers registered. The clippy, boundary and doc-coverage legs of that 2026-11-21 gate run were later found to be false greens (exit codes captured through a pipe); they are fixed on main as of 2026-12-02, while the v0.8.4 tag itself is not rewritten — see the v0.8.4 section of RELEASE_STATUS (items ④ and ⑤). Current verification state is tracked in [RELEASE_STATUS](docs/RELEASE_STATUS.md); ABI 1.8→1.9 migration notes are in [MIGRATION](docs/MIGRATION.md). Windows binaries on ABI 1.9 ship from v0.8.6 (2026-12-02), which also contains the `amc_frame_encode_gpu` implementation.

## Test observations

![Historical SDK reload stability](assets/benchmarks/reload-stability.png)

| Recorded observation | Result | Scope |
| --- | --- | --- |
| FrameBraid Rust tests | 384 passed; 20 environment-gated skipped | v0.2.0 candidate, Windows x64 Release |
| DLL/script validation groups | Clean-package four-language + batching live suite | v0.2.0 package, CPU and language calls |
| DLL reload cycles | 30; 157 process handles throughout | Historical pre-extraction SDK |
| Post-warm-up process private-memory net growth | 0.69 MiB over 25 cycles | Historical pre-extraction SDK |
| Queue pressure / retained owners | 37 accepted, 14 rejected; 37 retain / 37 release | Historical synthetic CPU test |

Historical figures are not current FrameBraid Release performance; per-run hardware/binary identity is incomplete. No FPS or inference-latency claim is derived. See [data, queue chart and methodology](docs/BENCHMARKS.md).

For current local measurements, use the [reproducible performance tools](docs/PERFORMANCE.md).
Performance acceptance follows [MET-2](docs/PERFORMANCE_ACCEPTANCE.md): CPU offload, useful delivery, latency and recovery have separate goals, and historical verdicts are annotated in the [review record](docs/verification/sdk-metrics-review-20261026.md).

## Contribute and report

Read [CONTRIBUTING.md](CONTRIBUTING.md). Do not post credentials, private stream URLs or customer images. Security reports follow [SECURITY.md](SECURITY.md). See [CHANGELOG.md](CHANGELOG.md).

## License

Copyright 2026 [xiaoyanse](https://github.com/xiaoyanse).

Original SDK code uses [Apache-2.0](LICENSE), allowing commercial and closed-source use subject to its terms. FFmpeg, ONNX Runtime, models and other dependencies retain their licenses. See [NOTICE](NOTICE) and [third-party materials](sdk/third-party/README.md). For choosing between the LGPL-minimal and GPL-encode (libx264) FFmpeg runtimes and the distribution obligations of each, see the [runtime licensing guide](docs/RUNTIME-LICENSING.md).

The opt-in GPU NV12 cascade (ABI 1.5) shipped in v0.7.1. See [the integration guide](sdk/INTEGRATION.md#gpu-nv12-级联--gpu-nv12-cascade).
