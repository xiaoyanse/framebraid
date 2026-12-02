// 由 scripts/sdk/generate-csharp-types.py 按 sdk/bindings/library-names.json 生成，不手改。
using System;
namespace AmrtSdk {
    // 导入声明用词干；.NET 在 Windows 补 .dll，在 Linux 与安卓自动加 lib 前缀与 .so。
    internal static class LibraryNames {
        internal const string Camera = "am_camera";
        internal const string Vision = "am_vision";

        internal static string FileName(string stem) {
            if (Environment.OSVersion.Platform == PlatformID.Win32NT) {
                return stem + ".dll";
            }
            return "lib" + stem + ".so";
        }
    }
}
