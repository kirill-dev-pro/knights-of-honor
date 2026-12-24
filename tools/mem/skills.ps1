# Q40: court knights of every kingdom: c class, stars, pend skill points, f flags, skill:level. Read-only; prints to stdout.
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class KohSk {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  static IntPtr h;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); }
  public static string Go(int pid) { h = OpenProcess(0x0410, false, pid); var s = new StringBuilder("flags");
    for (int i = 0; i < 25; i++) s.Append(" " + Rd(0x864c50 + i*0x30 + 5, 1)[0]);
    uint g = U(Rd(0x912e94,4),0); s.Append("\ngame " + U(Rd(g+0x318,4),0) + "\n"); var wb = Rd(U(Rd(g+0x1a4,4),0), 0x200); int kn = (int)U(wb,0x1b0); var kp = Rd(U(wb,0x1ac), 4*kn);
    for (int i = 0; i < kn; i++) { uint k = U(kp, 4*i); if (k == 0) continue; var b = Rd(k, 0x200);
      for (int j = 0; j < 9; j++) { uint n = U(b, 0x1d0+4*j); if (n == 0) continue; var c = Rd(n, 0xc0); s.AppendFormat("{0} c{1} stars{2} pend{3} f{4:x}", BitConverter.ToInt16(b,0x20), U(c,0x14), c[0x62], c[0xb3], U(c,0x18));
        for (int q = 0; q < 24; q++) if (c[0x32+2*q] != 0) s.AppendFormat(" {0}:{1}", q, c[0x32+2*q]); s.Append("\n"); } }
    return s.ToString(); }
}
"@
[KohSk]::Go((Get-Process KoH | Select-Object -First 1).Id)
