using System;
using AmrtSdk;

internal static class VersionCheck {
    private static void Check(SdkVersion info, uint abi) {
        if (info.AbiMajor != (abi >> 16) || info.AbiMinor != (abi & 65535)
            || String.IsNullOrEmpty(info.PackageVersion) || String.IsNullOrEmpty(info.BuildTarget)
            || String.IsNullOrEmpty(info.RuntimeNotes))
            throw new Exception("Invalid version info");
        Console.WriteLine("{0} {1}.{2} {3}", info.PackageVersion, info.AbiMajor, info.AbiMinor, info.BuildTarget);
    }
    private static void ExpectMissing(Func<SdkVersion> read, string name) {
        try {
            read();
        } catch (SdkLoadException error) {
            if (error.LibraryName == LibraryNames.FileName(name)
                && error.InnerException is DllNotFoundException) return;
            throw;
        }
        throw new Exception("Unexpectedly loaded " + name);
    }
    private static void Main(string[] args) {
        if (args.Length == 1 && args[0] == "--expect-missing") {
            ExpectMissing(SdkVersion.Camera, LibraryNames.Camera);
            ExpectMissing(SdkVersion.Vision, LibraryNames.Vision);
            Console.WriteLine("Both missing libraries identified");
            return;
        }
        SdkVersion camera = SdkVersion.Camera();
        SdkVersion vision = SdkVersion.Vision();
        Check(camera, Native.amc_get_abi_version());
        Check(vision, Native.amv_get_abi_version());
        if (camera.PackageVersion != vision.PackageVersion || camera.BuildTarget != vision.BuildTarget)
            throw new Exception("Mismatched runtime pair");
    }
}
