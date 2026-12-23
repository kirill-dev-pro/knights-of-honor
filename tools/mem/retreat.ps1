# Q34: AI armies leaving battles of a live KoH.exe 1.05.1532 (x:57c280). Read-only.
# retreat.ps1 -Out C:\koh\mem\retreat.jsonl -Secs 600 [-GapMs 20]   one JSON line per change
# "b" lines: a battle, its advantage (+0xa0, the attackers' side), men and guards lost by side (+0xc8/+0xd4, +0x1c8/+0x1d4), its armies:
#   state (+0xe0: 8 fights, 9 on its way, 10 leaves, 16 walks away), e2 bit 0x40 "loses", e3 bit 2 "stays" / bit 4 "will leave",
#   marshal [royal, level], x, y. "a" lines: an army in state 10 or 16 and where it is, and the first line after that.
param([string]$Out = "C:\koh\mem\retreat.jsonl", [int]$Secs = 600, [int]$GapMs = 20, [int]$RescanSecs = 5, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohRetreat {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [StructLayout(LayoutKind.Sequential)] struct MBI { public IntPtr Base, AllocBase; public uint AllocProtect; public ushort Part; public IntPtr Size; public uint State, Protect, Type; }
  [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr h, IntPtr a, out MBI m, IntPtr len);
  [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
  const uint ARMY = 0x7c2f2c, BATTLE = 0x7c4ffc;
  static IntPtr h; static List<uint> A = new List<uint>(), B = new List<uint>();
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); } static int I(byte[] b, int o) { return BitConverter.ToInt32(b, o); } static int S(byte[] b, int o) { return BitConverter.ToInt16(b, o); }
  static void Scan() { A.Clear(); B.Clear(); long a = 0x10000; MBI m;
    while (a < 0xfff00000L && VirtualQueryEx(h, new IntPtr(a), out m, new IntPtr(Marshal.SizeOf(typeof(MBI)))) != IntPtr.Zero) { long sz = m.Size.ToInt64(); if (sz <= 0) break;
      if (m.State == 0x1000 && (m.Protect & 0xff) == 4) { long ba = m.Base.ToInt64(); var b = Rd(ba, (int)sz);
        for (int i = 0; i + 4 <= b.Length; i += 4) { if (b[i + 2] != 0x7c || b[i + 3] != 0) continue; uint v = U(b, i); if (v == ARMY) A.Add((uint)(ba + i)); else if (v == BATTLE) B.Add((uint)(ba + i)); } }
      a = m.Base.ToInt64() + sz; } }
  // both live in pools (0x380 and 0x200 bytes a slot): poll the neighbouring free slots too, or at x8 a new battle is found after its first 10 s
  static void Slots(List<uint> l, uint step) { if (l.Count == 0) return; var have = new HashSet<uint>(l); foreach (uint a in new List<uint>(l)) for (int i = -12; i <= 12; i++) { uint x = (uint)(a + i * step); if (have.Add(x)) l.Add(x); } }
  static List<uint> Lst(byte[] b, int o) { var l = new List<uint>(); int n = I(b, o + 4); uint p = U(b, o + 8); while (p != 0 && l.Count < n && l.Count < 64) { var x = Rd(p, 8); l.Add(U(x, 0)); p = U(x, 4); } return l; }
  // squad: [type, men, level, morale(+0x10), status(+0x50), damage(+0x54)]
  static string Squads(byte[] b, out int men) { men = 0; var s = new StringBuilder("["); foreach (uint q in Lst(b, 0x9c)) { var x = Rd(q, 0x68); int m = S(x, 6); men += m; if (s.Length > 1) s.Append(","); s.AppendFormat("[{0},{1},{2},{3},{4},{5}]", x[4], m, x[8], I(x, 0x10), S(x, 0x50), I(x, 0x54)); } return s.Append("]").ToString(); }
  static uint Game() { return U(Rd((long)U(Rd(0x912e94, 4), 0) + 0x318, 4), 0); }
  public static void Open(int pid) { h = OpenProcess(0x0410, false, pid); timeBeginPeriod(1); }
  static string Marshal_(byte[] y) { var l = Lst(y, 0x9c); if (l.Count == 0) return "null"; var q = Rd(l[0], 0x68); uint k = U(q, 0x3c); if (q[4] != 2 || S(q, 6) == 0 || k == 0) return "null"; var x = Rd(k, 0xb4); return "[" + (U(x, 0x2c) != 0 ? 1 : 0) + "," + x[0xb2] + "]"; }
  public static void Watch(string path, int secs, int gap, int rescan) { var sw = Stopwatch.StartNew(); long scanAt = 0; var last = new Dictionary<uint, string>(); var gone = new HashSet<uint>();
    uint g = U(Rd(0x912e94, 4), 0); int me = S(Rd(g + 0x1ac, 2), 0);
    using (var f = new StreamWriter(path)) { f.WriteLine("{{\"me\":{0}}}", me); while (sw.ElapsedMilliseconds < secs * 1000L) {
      if (sw.ElapsedMilliseconds >= scanAt) { Scan(); Slots(B, 0x380); Slots(A, 0x200); scanAt = sw.ElapsedMilliseconds + rescan * 1000L; }
      uint now = Game(); var arm = new Dictionary<uint, byte[]>();
      foreach (uint a in A) { var y = Rd(a, 0x178); if (U(y, 0) != ARMY) continue; uint id = U(y, 0x1c); arm[id & 0xffffff] = y; int st = S(y, 0xe0);
        bool away = st == 10 || st == 16; if (!away && !gone.Contains(a)) continue; if (away) gone.Add(a); else gone.Remove(a);
        string t = String.Format("\"a\":\"{0:x}\",\"k\":{1},\"state\":{2},\"x\":{3},\"y\":{4}", id, S(y, 0x38), st, I(y, 0x28), I(y, 0x2c)), o; if (last.TryGetValue(a, out o) && o == t) continue; last[a] = t; f.WriteLine("{{\"game\":{0},{1}}}", now, t); }
      foreach (uint x in B) { var b = Rd(x, 0x340); if (U(b, 0) != BATTLE) continue; var s = new StringBuilder();
        s.AppendFormat("\"b\":\"{0:x}\",\"type\":{1},\"phase\":{2},\"t0\":{3},\"k\":[{4},{5}],\"x\":{6},\"y\":{7},\"adv\":{8},\"lost\":[{9},{10},{11},{12}],\"armies\":[", U(b, 0x1c), I(b, 0x40), I(b, 0x44), U(b, 0x54), S(b, 0x80), S(b, 0x82), I(b, 0x28), I(b, 0x2c), I(b, 0xa0), I(b, 0xc8), I(b, 0xd4), I(b, 0x1c8), I(b, 0x1d4));
        bool c = false; foreach (uint id in Lst(b, 0xb0)) { byte[] y; if (!arm.TryGetValue(id & 0xffffff, out y)) continue; int men; string q = Squads(y, out men); if (c) s.Append(","); c = true;
          s.AppendFormat("{{\"id\":\"{0:x}\",\"k\":{1},\"side\":{2},\"state\":{3},\"e2\":{4},\"e3\":{5},\"kind\":{6},\"sea\":{7},\"marshal\":{8},\"men\":{9},\"x\":{10},\"y\":{11},\"sq\":{12}}}", U(y, 0x1c), S(y, 0x38), S(y, 0xb8), S(y, 0xe0), y[0xe2], y[0xe3], I(y, 0x144), U(y, 0x20) >> 14 & 1, Marshal_(y), men, I(y, 0x28), I(y, 0x2c), q); }
        string t = s.Append("]").ToString(), o; if (last.TryGetValue(x, out o) && o == t) continue; last[x] = t; f.WriteLine("{{\"game\":{0},\"cnt\":{1},{2}}}", now, I(b, 0xc4), t); }
      f.Flush(); Thread.Sleep(gap); } } }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
[KohRetreat]::Open($p.Id)
[KohRetreat]::Watch($Out, $Secs, $GapMs, $RescanSecs)
