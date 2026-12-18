using System;
using System.Runtime.InteropServices;

namespace AmrtSdk {
    public sealed partial class CameraContext {
        public am_limits_t GetLimits() { lock (Gate) return ContextStats.Limits(Raw, false); }
        public ContextStats GetStats() { lock (Gate) return ContextStats.Read(Raw, false); }
    }

    public sealed partial class VisionContext {
        public am_limits_t GetLimits() { lock (Gate) return ContextStats.Limits(Raw, true); }
        public ContextStats GetStats() { lock (Gate) return ContextStats.Read(Raw, true); }
    }

    public sealed class ContextStats {
        public string Scope { get; private set; }
        public am_stats_t Counters { get; private set; }

        private ContextStats(am_stats_t value) {
            Scope = Diagnostics.Utf8(value.scope_utf8);
            value.scope_utf8 = IntPtr.Zero;
            Counters = value;
        }

        internal static am_limits_t Limits(IntPtr owner, bool vision) {
            using (Arena arena = new Arena()) {
                IntPtr output = arena.Struct(Arena.Sized<am_limits_t>());
                int status = vision ? Native.amv_get_limits(owner, output) : Native.amc_get_limits(owner, output);
                Diagnostics.Check(status, "get limits", owner, vision);
                return Arena.Read<am_limits_t>(output);
            }
        }

        internal static ContextStats Read(IntPtr owner, bool vision) {
            IntPtr output;
            int status = vision ? Native.amv_get_stats(owner, IntPtr.Zero, out output)
                                : Native.amc_get_stats(owner, IntPtr.Zero, out output);
            Diagnostics.Check(status, "get stats", owner, vision);
            try {
                return new ContextStats(Arena.Read<am_stats_t>(output));
            } finally {
                SdkException.Check(vision ? Native.amv_stats_release(output) : Native.amc_stats_release(output),
                                   "release stats");
            }
        }
    }

    public sealed partial class CameraSource {
        public CaptureSubscription ContinuousJpeg(uint intervalMs, uint requestTimeoutMs = 1000,
                                                   uint queueItems = 2, ulong queueBytes = 8388608) {
            lock (Gate) using (Arena arena = new Arena()) {
                am_capture_continuous_desc_t desc = Arena.Sized<am_capture_continuous_desc_t>();
                desc.target_interval_ms = intervalMs;
                desc.max_inflight = 1;
                desc.request_timeout_ms = requestTimeoutMs;
                desc.mode = AbiConstants.SubscriptionPull;
                desc.queue_max_items = queueItems;
                desc.queue_max_bytes = queueBytes;
                IntPtr sub;
                Diagnostics.Check(Native.amc_capture_continuous_start(Raw, arena.Struct(desc), out sub),
                                  "start continuous JPEG", Raw, false);
                return new CaptureSubscription(this, context, sub);
            }
        }
    }

    public sealed class CaptureSubscription : OwnedResource {
        private readonly CameraContext context;

        internal CaptureSubscription(CameraSource parent, CameraContext owner, IntPtr sub)
            : base(sub, parent, Native.amc_capture_continuous_stop, Native.amc_object_destroy, null) {
            context = owner;
        }

        public CapturedImage Pull(uint timeoutMs) {
            lock (Gate) {
                IntPtr image;
                SdkException.Check(Native.amc_capture_sub_pull(Raw, timeoutMs, out image), "pull JPEG");
                return new CapturedImage(context, image);
            }
        }

        public am_capture_stats_t GetStats() {
            lock (Gate) using (Arena arena = new Arena()) {
                IntPtr output = arena.Struct(Arena.Sized<am_capture_stats_t>());
                SdkException.Check(Native.amc_capture_sub_get_stats(Raw, output), "capture stats");
                return Arena.Read<am_capture_stats_t>(output);
            }
        }
    }

    public enum BatchMode : uint { Native = 0, Split = 1, Auto = 2 }

    public struct BatchSubmission {
        public readonly ulong RequestId;
        public readonly int RejectCode;
        internal BatchSubmission(ulong request, int code) { RequestId = request; RejectCode = code; }
    }

    public sealed partial class Model {
        public BatchSubmission[] SubmitEncodedBatch(byte[][] images, bool png, am_raw_preprocess_t? preprocessing,
                                                     BatchMode mode = BatchMode.Auto, uint waitDeadlineMs = 0) {
            if (images == null) throw new ArgumentNullException("images");
            if (images.Length < 1 || images.Length > 64) throw new ArgumentOutOfRangeException("images");
            if ((uint)mode > (uint)BatchMode.Auto) throw new ArgumentOutOfRangeException("mode");
            lock (Gate) using (Arena arena = new Arena()) {
                var results = new BatchSubmission[images.Length];
                int stride = Marshal.SizeOf(typeof(am_batch_item_t));
                IntPtr items = arena.Allocate(checked(stride * images.Length));
                IntPtr prep = preprocessing.HasValue ? arena.Struct(preprocessing.Value) : IntPtr.Zero;
                for (int i = 0; i < images.Length; ++i) {
                    byte[] bytes = images[i];
                    if (bytes == null || bytes.Length == 0) throw new ArgumentException("Empty image", "images");
                    var image = Arena.Sized<am_image_input_t>();
                    image.kind = png ? 1U : 0U;
                    image.encoded = arena.Bytes(bytes);
                    image.encoded_size = (ulong)bytes.LongLength;
                    var item = Arena.Sized<am_batch_item_t>();
                    item.image = arena.Struct(image);
                    item.raw_preprocess = prep;
                    Marshal.StructureToPtr(item, IntPtr.Add(items, i * stride), false);
                }
                var options = Arena.Sized<am_batch_options_t>();
                options.batch_mode = (uint)mode;
                options.wait_deadline_ms = waitDeadlineMs;
                IntPtr output = arena.Struct(Arena.Sized<am_batch_receipt_t>());
                int status = Native.amv_infer_batch(Raw, (uint)images.Length, items, arena.Struct(options), output);
                Diagnostics.Check(status, "submit encoded batch", Raw, true);
                try {
                    var receipt = Arena.Read<am_batch_receipt_t>(output);
                    for (int i = 0; i < results.Length; ++i)
                        results[i] = new BatchSubmission(unchecked((ulong)Marshal.ReadInt64(receipt.request_ids, i * 8)),
                                                        Marshal.ReadInt32(receipt.rejects, i * 4));
                    return results;
                } finally {
                    SdkException.Check(Native.amv_receipt_release(output), "release batch receipt");
                }
            }
        }
    }
}
