# Vision preprocessing · 2026-12-18 · #86 #87

Windows x64, release, image 0.25.10, baseline cb06048. Primary metric is paired p50 time for the changed stage. Guard p95, exact output, ownership and bounds. Synthetic 1920×1080 RGB pattern, 6 warmups and 30 timed pairs, alternating order, nearest rank. No downstream timing included.

| Stage | Before p50 / p95 ms | After p50 / p95 ms |
|---|---:|---:|
| Pose RGB to letterboxed NCHW, same source pixels | 12.441 / 13.324 | 3.234 / 3.447 |
| DLL encoded helper, JPEG quality 85 to RGB | 24.951 / 32.225 | 21.916 / 29.788 |

Run cargo test --release -p am-vision --lib paired_ -- --ignored --nocapture --test-threads=1 with filters paired_triangle_benchmark and paired_encoded_benchmark individually. These measure separate functions, not end-to-end latency. The Pose path now retains a 4,915,200-byte FP32 buffer per used session until drop. Exclusive synchronous Run borrows it. Triangle keeps a single source-width RGB float row plus two coefficient tables. Alternating shapes (11 cases including single-pixel axes and odd padding) passed bitwise comparison, mapping and stable allocation checks. EXIF orientation and invalid input recovery passed.

The ignored alternating_jpegs_match_owned_ort_input test used AM_RT_ORT_LIBRARY (CPU 1.24.1) and FRAMEBRAID_POSE_MODEL (yolo26n-pose.onnx). Six alternating 1080p landscape/portrait JPEG frames matched the owned-input reference on each tensor and serialized detections, with a malformed input after each frame.

DLL input.rs uses sdk::encoded::decode and its own bilinear preparation. Its queued tensors remain individually owned for concurrent requests, cancellation and byte accounting. Python test-result-pose.py against rebuilt am_vision.dll passed copy and concurrent close, and bus.jpg returned four poses. No changes to model, ABI, bindings, support, examples or setup instructions. No field results claimed.

Regular Windows tests passed 174 core and 94 FFI, respectively 29 and 23 ignored by default. The targeted release checks above are separate. Formatting, workspace Clippy, ABI generators, freeze and boundary checks passed.

## Follow-up CUDA correctness check

RTX 5060 Laptop GPU, Windows x64 Release. Run alternating_jpegs_match_owned_cuda_input with AM_RT_ORT_GPU_LIBRARY and FRAMEBRAID_POSE_MODEL in a separate process from the CPU test. Both tests assert their selected backend. Running the CUDA case in a CPU-only environment failed as expected. With the GPU runtime the six alternating JPEGs matched the reference tensor and detections. An additional inspect run using the same bus.jpg and pose model before and after the optimization reported CUDA:0 without fallback and five identical detections on both builds. This compares PoseModel to its own baseline. The DLL uses different image sampling. No CUDA speedup measurement was made.
