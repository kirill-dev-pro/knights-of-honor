# Q30: armies and sea battles (CBattle type 13) of a live KoH.exe 1.05.1532. Read-only, except -Stage.
# sea.ps1 -List                          every army: id, kingdom, state, at sea (bit 14 of +0x20), men; battles by type
# sea.ps1 -Out C:\koh\mem\sea.jsonl -Secs 600 -GapMs 100 [-Type 13]   one JSON line per change of a battle of that type
# -Stage: WRITES game memory. Every field or zone battle (types 0 and 8) still in its first 9 s becomes a sea battle: type 13 and the
#         at-sea bit on all its armies; the bit goes away when the battle ends. Only in a throwaway session, never save after it.
param([switch]$List, [switch]$Stage, [string]$Out = "C:\koh\mem\sea.jsonl", [int]$Secs = 600, [int]$GapMs = 100, [int]$RescanSecs = 5, [int]$Type = 13, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohSea {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr done);
  static void Wr(long a, uint v) { IntPtr r; WriteProcessMemory(h, new IntPtr(a), BitConverter.GetBytes(v), new IntPtr(4), out r); }
  static void Sea(byte[] b, bool on) { foreach (uint id in Lst(b, 0xb0)) foreach (uint a in A) { var y = Rd(a, 0x24); if (U(y, 0) != ARMY || (U(y, 0x1c) & 0xffffff) != (id & 0xffffff)) continue; uint f = U(y, 0x20); Wr(a + 0x20, on ? f | 0x4000u : f & ~0x4000u); } }
  // the attacker list may hold armies the last scan missed: stage only when all are known and both sides have men
  static bool Ready(byte[] b) { int s0 = 0, s1 = 0; foreach (uint id in Lst(b, 0xb0)) { bool ok = false; foreach (uint a in A) { var y = Rd(a, 0x160); if (U(y, 0) != ARMY || (U(y, 0x1c) & 0xffffff) != (id & 0xffffff)) continue; ok = true; int m; Squads(y, out m); if (S(y, 0xb8) == S(b, 0x80)) s0 += m; else s1 += m; } if (!ok) return false; } return s0 > 0 && s1 > 0; }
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
  public static void Open(int pid) { h = OpenProcess(0x0438, false, pid); timeBeginPeriod(1); }
  public static void ListAll() { Scan(); Console.WriteLine("game {0} ms", Game());
    foreach (uint a in A) { var b = Rd(a, 0x160); int men; string q = Squads(b, out men); Console.WriteLine("army {0:x} id {1:x} k {2} state {3} sea {4} battle {5:x} men {6} {7}", a, U(b, 0x1c), S(b, 0x38), S(b, 0xe0), U(b, 0x20) >> 14 & 1, U(b, 0xb4), men, q); }
    foreach (uint x in B) { var b = Rd(x, 0xd0); Console.WriteLine("battle {0:x} type {1} phase {2} start {3} {4}->{5} cnt {6}", x, I(b, 0x40), I(b, 0x44), U(b, 0x54), S(b, 0x80), S(b, 0x82), I(b, 0xc4)); } }
  public static void Watch(string path, int secs, int gap, int rescan, int type, bool stage) { var sw = Stopwatch.StartNew(); long scanAt = 0; var last = new Dictionary<uint, string>(); var staged = new HashSet<uint>();
    using (var f = new StreamWriter(path)) while (sw.ElapsedMilliseconds < secs * 1000L) {
      if (sw.ElapsedMilliseconds >= scanAt) { Scan(); Slots(B, 0x380); Slots(A, 0x200); scanAt = sw.ElapsedMilliseconds + rescan * 1000L; }
      foreach (uint x in B) { var b = Rd(x, 0x340); if (U(b, 0) != BATTLE) continue;
        if (stage && (I(b, 0x40) == 0 || I(b, 0x40) == 8) && I(b, 0x44) == 0 && Game() - U(b, 0x54) < 9000 && Ready(b)) { Console.WriteLine("staged {0:x} type {1} at {2} ms", x, I(b, 0x40), Game() - U(b, 0x54)); Sea(b, true); Wr(x + 0x40, 13); staged.Add(x); b = Rd(x, 0x340); }
        if (staged.Contains(x) && I(b, 0x44) >= 2) { Sea(b, false); staged.Remove(x); }
        if (I(b, 0x40) != type) continue;
        var ids = Lst(b, 0xb0); var s = new StringBuilder(); s.AppendFormat("\"b\":\"{0:x}\",\"phase\":{1},\"t0\":{2},\"t1\":{3},\"k\":[{4},{5}],\"win\":{6},\"adv\":{7},\"mult\":[{8},{9},{10},{11},{12},{13}],\"est\":[{14},{15}],\"armies\":[", x, I(b, 0x44), U(b, 0x54), U(b, 0x58), S(b, 0x80), S(b, 0x82), S(b, 0x9c), I(b, 0xa0), I(b, 0x84), I(b, 0x88), I(b, 0x8c), I(b, 0x90), I(b, 0x94), I(b, 0x98), I(b, 0xa0), I(b, 0xa4));
        bool c = false; foreach (uint id in ids) foreach (uint a in A) { var y = Rd(a, 0x160); if (U(y, 0) != ARMY || (U(y, 0x1c) & 0xffffff) != (id & 0xffffff)) continue; int men; string q = Squads(y, out men); if (c) s.Append(","); c = true; s.AppendFormat("{{\"id\":\"{0:x}\",\"k\":{1},\"side\":{2},\"state\":{3},\"sea\":{4},\"men\":{5},\"sq\":{6}}}", id, S(y, 0x38), S(y, 0xb8), S(y, 0xe0), U(y, 0x20) >> 14 & 1, men, q); }
        string t = s.Append("]").ToString(), o; if (last.TryGetValue(x, out o) && o == t) continue; last[x] = t; f.WriteLine("{{\"wall\":{0},\"game\":{1},\"cnt\":{2},{3}}}", sw.ElapsedMilliseconds, Game(), I(b, 0xc4), t); f.Flush(); }
      Thread.Sleep(gap); } }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
[KohSea]::Open($p.Id)
if ($List) { [KohSea]::ListAll() } else { [KohSea]::Watch($Out, $Secs, $GapMs, $RescanSecs, $Type, [bool]$Stage) }
