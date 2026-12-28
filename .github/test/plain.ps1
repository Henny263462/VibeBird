$code = @'
using System;
using System.Runtime.InteropServices;
public static class Plain {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct Start { public int size; public string a, desktop, c; public int d, e, f, g, h, i, j, k; public short l, m; public IntPtr n, o, p, q; }
  [StructLayout(LayoutKind.Sequential)] struct Made { public IntPtr process, thread; public int a, b; }
  [StructLayout(LayoutKind.Sequential)] struct Label { public IntPtr sid; public int kind; }
  [DllImport("kernel32")] static extern IntPtr GetCurrentProcess();
  [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, uint access, out IntPtr token);
  [DllImport("advapi32", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr t, uint flags, uint a, IntPtr b, uint c, IntPtr d, uint e, IntPtr f, out IntPtr made);
  [DllImport("advapi32", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool ConvertStringSidToSid(string text, out IntPtr sid);
  [DllImport("advapi32", SetLastError = true)] static extern bool SetTokenInformation(IntPtr t, int what, ref Label label, int size);
  [DllImport("advapi32", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern bool CreateProcessAsUser(IntPtr t, string app, System.Text.StringBuilder line, IntPtr a, IntPtr b, bool c, uint flags, IntPtr d, string folder, ref Start start, out Made made);
  static void Check(bool fine) { if (!fine) throw new System.ComponentModel.Win32Exception(); }
  public static void Run(string line) {
    IntPtr own, plain, sid;
    Check(OpenProcessToken(GetCurrentProcess(), 0xF01FF, out own));
    Check(CreateRestrictedToken(own, 4, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out plain));
    Check(ConvertStringSidToSid("S-1-16-8192", out sid));
    var label = new Label { sid = sid, kind = 0x20 };
    Check(SetTokenInformation(plain, 25, ref label, Marshal.SizeOf(label) + 12));
    var start = new Start { desktop = "winsta0\\default" };
    start.size = Marshal.SizeOf(start);
    Made made;
    Check(CreateProcessAsUser(plain, null, new System.Text.StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0x10, IntPtr.Zero, "C:\\", ref start, out made));
  }
}
'@
Add-Type $code
[Plain]::Run($args[0])
