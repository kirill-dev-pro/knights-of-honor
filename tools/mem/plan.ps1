# Q40: building table, unit needs, each realm's AI building plan (+0x1d8 kind, +0x1e0 list) and slots of a live KoH.exe 1.05.1532, once. Read-only; prints to stdout.
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class KohPl {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  static IntPtr h;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); }
  static string Str(uint a) { var s = Encoding.Unicode.GetString(Rd(a, 120)); int z = s.IndexOf('\0'); return z < 0 ? s : s.Substring(0, z); }
  static string L(uint p, uint n) { var s = new StringBuilder("["); if (n < 400) { var b = Rd(p, (int)(4*n)); for (int i = 0; i < n; i++) s.Append((i > 0 ? "," : "") + (int)U(b, 4*i)); } return s + "]"; }
  public static string Go(int pid) { h = OpenProcess(0x0410, false, pid); var s = new StringBuilder();
    uint d = U(Rd(0x914298,4),0); uint nb = U(Rd(d+0x8bdb4,4),0);
    for (uint i = 0; i < nb && i < 1000; i++) { var b = Rd(d + 0xedb4 + 500*i, 500); s.AppendFormat("{{\"b\":{0},\"name\":\"{1}\",\"type\":{2},\"cls\":{3},\"idx\":{4},\"raw\":\"{5}\"}}\n", i, Str(U(b, 61000-0xedb4)), U(b,0), U(b,0x198), U(b,4), BitConverter.ToString(b,0,500).Replace("-","")); }
    for (uint i = 0; i < 64; i++) { var b = Rd(d + 0x130*i, 0x130); s.AppendFormat("{{\"u\":{0},\"raw\":\"{1}\"}}\n", i, BitConverter.ToString(b).Replace("-","")); }
    s.Append("{\"special\":" + L(d+0x8bdd8, 0x34) + "}\n"); for (uint i = 1; i < 64; i++) { var b = Rd(d + 0x130*i, 0x130); uint q = U(b,0x40); if (q == 0) q = U(Rd(d+0x78,4),0); s.AppendFormat("{{\"unit\":{0},\"need\":{1},\"fl\":{2},\"nm\":\"{3}\"}}\n", i, (int)U(b,0xe4), U(Rd(q+0x8e4,4),0), Str(U(b,8))); }
    uint g = U(Rd(0x912e94,4),0); var wb = Rd(U(Rd(g+0x1a4,4),0), 0x200); uint rn = U(wb,0x2c); var rp = Rd(U(wb,0x28), (int)(4*rn));
    for (int i = 0; i < rn; i++) { uint r = U(rp, 4*i); if (r == 0) continue; var b = Rd(r, 0x200);
      s.AppendFormat("{{\"r\":{0},\"owner\":{1},\"kind\":{2},\"plan\":{3},\"slots\":{4},\"feat\":\"{5}\"}}\n", BitConverter.ToInt16(b,0x20), BitConverter.ToInt16(b,0x2a), U(b,0x1d8), L(U(b,0x1e0),U(b,0x1e4)), L(U(b,0x1c4),U(b,0x1c8)), BitConverter.ToString(b,0xe4,8)); }
    uint kn = U(wb,0x1b0); var kp = Rd(U(wb,0x1ac), (int)(4*kn)); for (int i = 0; i < kn; i++) { uint k = U(kp, 4*i); if (k == 0) continue; var b = Rd(k, 0x200); s.AppendFormat("{{\"k\":{0},\"units\":\"{1}\"}}\n", BitConverter.ToInt16(b,0x20), BitConverter.ToString(b,500,8)); }
    return s.ToString(); }
}
"@
[KohPl]::Go((Get-Process KoH | Select-Object -First 1).Id)
