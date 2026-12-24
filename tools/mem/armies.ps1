# Q38: every army of a live KoH.exe 1.05.1532, once. Read-only. The input of the diplomacy's `str` argument (x:5a4e70, x:55a1d0).
# armies.ps1 -Out C:\koh\mem\armies.jsonl   "a": army id, k: kingdom, p: province (+0xfc), home: its castle's id (+0xbc), sq: [type, men, level] each
# first line: "ctk": [[type, melee, ranged]] of the unit table.
param([string]$Out = "C:\koh\mem\armies.jsonl", [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
if (-not ("KohArmies" -as [type])) { Add-Type -TypeDefinition @"
using System; using System.IO; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class KohArmies {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [StructLayout(LayoutKind.Sequential)] struct MBI { public IntPtr Base, AllocBase; public uint AllocProtect; public ushort Part; public IntPtr Size; public uint State, Protect, Type; }
  [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr h, IntPtr a, out MBI m, IntPtr len);
  const uint ARMY = 0x7c2f2c; static IntPtr h;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); } static int I(byte[] b, int o) { return BitConverter.ToInt32(b, o); } static int S(byte[] b, int o) { return BitConverter.ToUInt16(b, o); }
  static List<uint> Lst(byte[] b, int o) { var l = new List<uint>(); int n = I(b, o + 4); uint p = U(b, o + 8); while (p != 0 && l.Count < n && l.Count < 64) { var x = Rd(p, 8); l.Add(U(x, 0)); p = U(x, 4); } return l; }
  static List<uint> Scan() { var l = new List<uint>(); long a = 0x10000; MBI m;
    while (a < 0xfff00000L && VirtualQueryEx(h, new IntPtr(a), out m, new IntPtr(Marshal.SizeOf(typeof(MBI)))) != IntPtr.Zero) { long sz = m.Size.ToInt64(); if (sz <= 0) break;
      if (m.State == 0x1000 && (m.Protect & 0xff) == 4) { long ba = m.Base.ToInt64(); var b = Rd(ba, (int)sz); for (int i = 0; i + 4 <= b.Length; i += 4) if (b[i + 2] == 0x7c && b[i + 3] == 0 && U(b, i) == ARMY) l.Add((uint)(ba + i)); }
      a = m.Base.ToInt64() + sz; } return l; }
  public static void Run(int pid, string path) { h = OpenProcess(0x0410, false, pid); uint g = U(Rd(0x912e94, 4), 0), units = U(Rd(0x914298, 4), 0);
    using (var f = new StreamWriter(path)) { var s = new StringBuilder();
      for (int i = 0; i < 90; i++) { var u = Rd(units + i * 0x130 + 0x38, 0x80); if (i > 0) s.Append(","); s.AppendFormat("[{0},{1},{2}]", i, I(u, 0x74), I(u, 0x78)); }
      f.WriteLine("{{\"game\":{0},\"ctk\":[{1}]}}", U(Rd(g + 0x318, 4), 0), s);
      foreach (uint a in Scan()) { var y = Rd(a, 0x178); if (U(y, 0x1c) == 0) continue; var q = new StringBuilder(); foreach (uint z in Lst(y, 0x9c)) { var x = Rd(z, 0x10); if (q.Length > 0) q.Append(","); q.AppendFormat("[{0},{1},{2}]", x[4], S(x, 6), x[8]); }
        f.WriteLine("{{\"a\":\"{0:x}\",\"k\":{1},\"p\":{2},\"home\":\"{3:x}\",\"sq\":[{4}]}}", U(y, 0x1c), S(y, 0x38), S(y, 0xfc), U(y, 0xbc), q); } } }
}
"@ }
$p = Get-Process $Proc | Select-Object -First 1
[KohArmies]::Run($p.Id, $Out)
