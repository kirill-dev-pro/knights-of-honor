# Q40: every army and world battle of a live KoH.exe 1.05.1532, raw, once in GameMs of game time. Read-only.
# orders.ps1 -Out C:\koh\mem\orders.bin -Secs 900 [-GameMs 3000]   read by orders.py
# sample: "SMPL", u32 game time, u32 armies, u32 battles; an army: u32 address, u16 men, u16 squads, 0x178 bytes; a battle: u32 address, 0x200 bytes
param([string]$Out = "C:\koh\mem\orders.bin", [int]$Secs = 900, [int]$GameMs = 3000, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohOrders {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [StructLayout(LayoutKind.Sequential)] struct MBI { public IntPtr Base, AllocBase; public uint AllocProtect; public ushort Part; public IntPtr Size; public uint State, Protect, Type; }
  [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr h, IntPtr a, out MBI m, IntPtr len);
  const uint ARMY = 0x7c2f2c, BATTLE = 0x7c4ffc;
  static IntPtr h; static volatile List<uint> A = new List<uint>(), B = new List<uint>(); static volatile bool stop;
  static byte[] Rd(long a, int n) { var b = new byte[n]; IntPtr r; if (a > 0xffff) ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(n), out r); return b; }
  static uint U(byte[] b, int o) { return BitConverter.ToUInt32(b, o); }
  static uint Game() { return U(Rd((long)U(Rd(0x912e94, 4), 0) + 0x318, 4), 0); }
  static void Scan() { var l = new List<uint>(); var bl = new List<uint>(); long a = 0x10000; MBI m;
    while (a < 0xfff00000L && VirtualQueryEx(h, new IntPtr(a), out m, new IntPtr(Marshal.SizeOf(typeof(MBI)))) != IntPtr.Zero) { long sz = m.Size.ToInt64(); if (sz <= 0) break;
      if (m.State == 0x1000 && (m.Protect & 0xff) == 4) { long ba = m.Base.ToInt64(); var b = Rd(ba, (int)sz); for (int i = 0; i + 4 <= b.Length; i += 4) if (b[i + 2] == 0x7c && b[i + 3] == 0) { uint v = U(b, i); if (v == ARMY) l.Add((uint)(ba + i)); else if (v == BATTLE) bl.Add((uint)(ba + i)); } }
      a = m.Base.ToInt64() + sz; } A = l; B = bl; }
  public static void Run(int pid, string path, int secs, int gap) { h = OpenProcess(0x0410, false, pid); Scan();
    var t = new Thread(() => { while (!stop) { Thread.Sleep(700); Scan(); } }); t.IsBackground = true; t.Start();
    var sw = Stopwatch.StartNew(); long last = -1;
    using (var f = new BinaryWriter(new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.ReadWrite))) {
      while (sw.Elapsed.TotalSeconds < secs) { uint now = Game(); if (last >= 0 && now >= last && now - last < gap) { Thread.Sleep(30); continue; } last = now;
        var o = new MemoryStream(); var w = new BinaryWriter(o); int n = 0, k = 0;
        foreach (uint a in A) { var y = Rd(a, 0x178); if (U(y, 0) != ARMY || U(y, 0x1c) == 0) continue; int men = 0, c = 0, q = (int)U(y, 0xa0); uint p = U(y, 0xa4); while (p != 0 && c < q && c < 32) { var x = Rd(p, 8); men += BitConverter.ToUInt16(Rd((long)U(x, 0) + 6, 2), 0); p = U(x, 4); c++; }
          w.Write(a); w.Write((ushort)men); w.Write((ushort)c); w.Write(y); n++; }
        foreach (uint a in B) { var y = Rd(a, 0x200); if (U(y, 0) != BATTLE) continue; w.Write(a); w.Write(y); k++; }
        f.Write(0x4c504d53); f.Write(now); f.Write(n); f.Write(k); f.Write(o.ToArray()); f.Flush(); } }
    stop = true; }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
[KohOrders]::Run($p.Id, $Out, $Secs, $GameMs)
