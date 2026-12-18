using System;
using System.IO;
using AmrtSdk;

internal static class CaptureBatchCheck {
    private static void Require(bool ok, string label) {
        if (!ok) throw new InvalidOperationException(label);
    }

    private static byte[] Capture(string url, byte[] expected) {
        using (var camera = new CameraContext(new string[0], false)) {
            Require(camera.GetLimits().max_sources > 0, "camera limits");
            using (var source = camera.OpenSource(url, "test", "test", false))
            using (var sub = source.ContinuousJpeg(40)) {
                using (var first = sub.Pull(5000)) {
                    using (var second = sub.Pull(5000))
                        Require(second.CopyJpeg().Length == expected.Length, "second JPEG");
                    Require(sub.GetStats().shared_consumers >= 1, "capture stats");
                    bool blocked = false;
                    try { source.Close(0); } catch (InvalidOperationException) { blocked = true; }
                    Require(blocked, "live subscription must pin source");
                    sub.Close(5000);
                    bool closed = false;
                    try { sub.Pull(0); } catch (ObjectDisposedException) { closed = true; }
                    Require(closed, "pull after close");
                    source.Close(5000);
                    var jpeg = first.CopyJpeg();
                    Require(jpeg.Length == expected.Length, "retained JPEG length");
                    for (int i = 0; i < jpeg.Length; ++i) Require(jpeg[i] == expected[i], "JPEG contents");
                    Require(camera.GetStats().Counters.scope_utf8 == IntPtr.Zero, "borrowed scope escaped");
                    return jpeg;
                }
            }
        }
    }

    private static void Main(string[] args) {
        var jpeg = Capture(args[2], File.ReadAllBytes(args[3]));
        using (var vision = new VisionContext(new[] { args[0] }, false))
        using (var model = vision.LoadModel(args[1], null, 0, true)) {
            Require(vision.GetLimits().max_models > 0, "vision limits");
            var prep = ImagePreprocessing.StretchRgb(2, 2);
            bool invalid = false;
            try { model.SubmitEncodedBatch(new byte[65][], false, prep); }
            catch (ArgumentOutOfRangeException) { invalid = true; }
            Require(invalid, "batch size");
            var items = model.SubmitEncodedBatch(new[] { jpeg, new byte[] { 0 }, jpeg }, false, prep, BatchMode.Split);
            Require(items.Length == 3, "item count");
            int accepted = 0, rejected = 0;
            foreach (var item in items) {
                if (item.RequestId == 0) {
                    Require(item.RejectCode != 0, "rejected without reason");
                    ++rejected;
                    continue;
                }
                Require(item.RejectCode == 0, "accepted with reject code");
                vision.Wait(item.RequestId, 10000);
                using (var result = vision.Fetch(item.RequestId)) {
                    vision.Acknowledge(item.RequestId);
                    Require(result.CopyRawOutputs().Count > 0, "empty output");
                }
                ++accepted;
            }
            Require(accepted == 2 && rejected == 1 && items[1].RequestId == 0, "mixed receipt");
            var after = vision.GetStats();
            Require(after.Counters.scope_utf8 == IntPtr.Zero && after.Counters.external_held_items == 0,
                    "outstanding scope or results");
            Console.WriteLine("C# JPEG, stats, limits, batch 2 accepted / 1 rejected, release passed");
        }
    }
}
