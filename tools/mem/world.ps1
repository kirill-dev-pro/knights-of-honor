# Q40: kingdoms' books and provinces' owners of a live KoH.exe 1.05.1532. Read-only.
# world.ps1 -Out C:\koh\mem\world.jsonl -Secs 900 [-GapMs 3000]   one JSON line per sample, "load": the party's load counter (G+0x19c)
# "ks": [id, the realm list pointer (0x2c), tax rate, suzerain, the book int[0xe]..int[0x3b] (names in kingdoms.py), [classes of the 9 court slots, -1 empty]]
# "rs": [id, owner, population, [indices: 0-7 features, 44-111 buildings in the order of web/assets/data/buildings.json, 112-123 town levels]]
param([string]$Out = "C:\koh\mem\world.jsonl", [int]$Secs = 900, [int]$GapMs = 3000, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohWorld {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  static IntPtr h;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); } static int I(byte[] b, int o) { return BitConverter.ToInt32(b, o); } static int S(byte[] b, int o) { return BitConverter.ToInt16(b, o); }
  public static void Watch(int pid, string path, int secs, int gap) { h = OpenProcess(0x0410, false, pid); var sw = Stopwatch.StartNew();
    using (var fs = new FileStream(path, FileMode.Append, FileAccess.Write, FileShare.ReadWrite)) using (var f = new StreamWriter(fs, new UTF8Encoding(false))) { while (sw.ElapsedMilliseconds < secs * 1000L) {
      uint g = U(Rd(0x912e94, 4), 0); var gb = Rd(g, 0x320); uint w = U(gb, 0x1a4); var wb = Rd(w, 0x200); int kn = I(wb, 0x1b0), rn = I(wb, 0x2c);
      if (g == 0 || w == 0 || kn < 2 || kn > 400 || rn < 2 || rn > 1000) { Thread.Sleep(gap); continue; }
      var ks = new StringBuilder(); var kp = Rd(U(wb, 0x1ac), 4 * kn);
      for (int i = 0; i < kn; i++) { uint k = U(kp, 4 * i); if (k == 0) continue; var b = Rd(k, 0x2c0); if (I(b, 0x2c) == 0 && I(b, 0x38) == 0) continue; if (ks.Length > 0) ks.Append(",");
        ks.AppendFormat("[{0},{1},{2},{3}", S(b, 0x20), I(b, 0x2c), b[0x164], S(b, 0x2b8)); for (int o = 0xe; o <= 0x3b; o++) ks.AppendFormat(",{0}", I(b, 4 * o));
        ks.Append(",["); for (int o = 0; o < 9; o++) { uint n = U(b, 0x1d0 + 4 * o); var y = Rd(n, 0xc0); if (o > 0) ks.Append(","); ks.AppendFormat("{0}", n == 0 ? -1 : I(y, 0x14)); } ks.Append("]]"); }
      var rs = new StringBuilder(); var rp = Rd(U(wb, 0x28), 4 * rn);
      for (int i = 0; i < rn; i++) { uint r = U(rp, 4 * i); if (r == 0) continue; var b = Rd(r, 0x1c0); int bn = I(b, 0x1b4), c = 0; var bl = new StringBuilder(); if (bn > 0 && bn < 1000) { var bp = Rd(U(b, 0x1b0), 4 * bn); for (int j = 0; j < bn; j++) if (U(bp, 4 * j) != 0) { if (c++ > 0) bl.Append(","); bl.Append(j); } }
        if (rs.Length > 0) rs.Append(","); rs.AppendFormat("[{0},{1},{2},[{3}]]", S(b, 0x20), S(b, 0x2a), I(b, 0xac), bl); }
      f.WriteLine("{{\"game\":{0},\"load\":{1},\"me\":{2},\"ks\":[{3}],\"rs\":[{4}]}}", U(gb, 0x318), I(gb, 0x19c), S(gb, 0x1ac), ks, rs); f.Flush(); Thread.Sleep(gap); } } }
}
"@
[KohWorld]::Watch((Get-Process $Proc | Select-Object -First 1).Id, $Out, $Secs, $GapMs)
