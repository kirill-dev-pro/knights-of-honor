# Q38: every pair of kingdoms of a live KoH.exe 1.05.1532 (table W+0xdc). Read-only.
# dipl.ps1 -Out C:\koh\mem\dipl.jsonl -Secs 600 [-GapMs 100]   one JSON line per change of a pair
# "ks": [id, name, religion, status, suzerain, player, realms]; "p": [a, b], s: state (+0x10: 0 cold, 1 war, 2 pact, 3 neutral, 4 ally), rel,
#   t: trade, kin, near (+0x38), since, score [+0x40, +0x44], ev: the last evaluation (+0x3c: a, b, wp, pp, rel, sta, rr, pac, dip, nos, str, cst, rlg).
param([string]$Out = "C:\koh\mem\dipl.jsonl", [int]$Secs = 600, [int]$GapMs = 100, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohDipl {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  static IntPtr h;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); } static int I(byte[] b, int o) { return BitConverter.ToInt32(b, o); } static int S(byte[] b, int o) { return BitConverter.ToUInt16(b, o); }
  static string W(uint a) { var b = Rd(a, 48); var s = Encoding.Unicode.GetString(b); int z = s.IndexOf('\0'); return (z < 0 ? s : s.Substring(0, z)).Replace("\"", ""); }
  public static void Open(int pid) { h = OpenProcess(0x0410, false, pid); }
  public static void Watch(string path, int secs, int gap) { var sw = Stopwatch.StartNew(); var last = new Dictionary<uint, string>(); string kl = "";
    using (var f = new StreamWriter(path, false, new UTF8Encoding(false))) { while (sw.ElapsedMilliseconds < secs * 1000L) {
      uint g = U(Rd(0x912e94, 4), 0); if (g == 0) { Thread.Sleep(gap); continue; } var gb = Rd(g, 0x320); uint w = U(gb, 0x1a4); if (w == 0) { Thread.Sleep(gap); continue; }
      var wb = Rd(w, 0x200); int n = S(wb, 0xc4); uint tab = U(wb, 0xdc); if (n < 2 || n > 400 || tab == 0) { Thread.Sleep(gap); continue; }
      string head = String.Format("\"wall\":{0},\"game\":{1},\"load\":{2},\"set\":{3}", sw.ElapsedMilliseconds, U(gb, 0x318), I(gb, 0x19c), I(gb, 0x188));
      var ks = new StringBuilder(); int kn = I(wb, 0x1b0); uint kd = U(wb, 0x1ac); for (int i = 0; i < kn && i < 400; i++) { uint k = U(Rd(kd + 4 * i, 4), 0); if (k == 0) continue; var kb = Rd(k, 0x2c0); if (ks.Length > 0) ks.Append(",");
        ks.AppendFormat("[{0},\"{1}\",{2},{3},{4},{5},{6}]", S(kb, 0x20), W(U(kb, 0x10)), I(kb, 0x294), I(kb, 0x298), S(kb, 0x2b8), kb[0x129], I(kb, 0x2c)); }
      string kt = ks.ToString(); if (kt != kl) { kl = kt; f.WriteLine("{{{0},\"me\":{1},\"ks\":[{2}]}}", head, S(gb, 0x1ac), kt); }
      var t = Rd(tab, (n + 1) * (n + 1) * 4);
      for (int a = 1; a <= n; a++) for (int b = a + 1; b <= n; b++) { int o = (n * a + b) * 4; if (o + 4 > t.Length) continue; uint p = U(t, o); if (p == 0) continue; var y = Rd(p, 0x60);
        string ev = "null"; uint e = U(y, 0x3c); if (e != 0) { var x = Rd(e, 0x30); ev = String.Format("[{0},{1},{2},{3},{4},{5},{6},{7},{8},{9},{10},{11},{12}]", S(x, 0), S(x, 2), I(x, 4), I(x, 8), I(x, 0xc), I(x, 0x10), I(x, 0x14), I(x, 0x18), I(x, 0x1c), I(x, 0x20), I(x, 0x24), I(x, 0x28), I(x, 0x2c)); }
        string s = String.Format("\"p\":[{0},{1}],\"s\":{2},\"rel\":{3},\"t\":{4},\"kin\":{5},\"near\":{6},\"since\":{7},\"score\":[{8},{9}],\"ev\":{10}", a, b, I(y, 0x10), I(y, 0x1c), y[0x2c], I(y, 0x58), I(y, 0x38), I(y, 0x14), I(y, 0x40), I(y, 0x44), ev), q;
        if (last.TryGetValue((uint)(a * 1000 + b), out q) && q == s) continue; last[(uint)(a * 1000 + b)] = s; f.WriteLine("{{{0},{1}}}", head, s); }
      f.Flush(); Thread.Sleep(gap); } } }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
[KohDipl]::Open($p.Id)
[KohDipl]::Watch($Out, $Secs, $GapMs)
