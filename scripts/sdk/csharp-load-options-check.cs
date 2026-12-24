using System;
using System.Runtime.InteropServices;
using AmrtSdk;

internal static class LoadOptionsCheck {
    private static void Main() {
        if (Marshal.SizeOf(typeof(amv_load_options_t)) != 12)
            throw new Exception("amv_load_options_t size must be 12");
        var options = new amv_load_options_t { struct_size = 12, cpu_idle_stop = 1, reserved = 0 };
        if (options.struct_size != 12 || options.cpu_idle_stop != 1 || options.reserved != 0)
            throw new Exception("amv_load_options_t fields not writable");
        if (Marshal.SizeOf(typeof(am_backend_selection_t)) != 40)
            throw new Exception("am_backend_selection_t size must be 40 (32 + pointer)");
        var selection = new am_backend_selection_t();
        if (selection.options != IntPtr.Zero)
            throw new Exception("options default must be null");
        // 模拟宿主传入：options 指针字段可写、指向已构造的选项结构。
        IntPtr scratch = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(amv_load_options_t)));
        try {
            Marshal.StructureToPtr(options, scratch, false);
            selection.options = scratch;
            if (selection.options != scratch)
                throw new Exception("options pointer not assignable");
        } finally {
            Marshal.FreeHGlobal(scratch);
        }
        Console.WriteLine("load options binding ok: options=12B selection=40B");
    }
}
