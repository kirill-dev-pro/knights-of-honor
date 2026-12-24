# Sample a live realtime battle of KoH.exe 1.05.1532 (Q28): raw CSquad / CUnit objects at a fixed wall period.
# battle_rt.ps1 -Out C:\koh\mem\b.bin -Secs 60 -GapMs 100 -UnitEvery 5   -> parse with battle_rt.py on the Mac.
# -Wait 1: started before the battle (menu, "Играть" not pressed yet) - waits for the first squad, then records from the first tick.
# Record: 'S' | wall ms u32 | game ms u32 | n squads u32 | n units u32 | squads {addr u32, 0x1c0 bytes} | units {addr u32, vt.. 0xc0 bytes}
param([string]$Out = "C:\koh\mem\b.bin", [int]$Secs = 60, [int]$GapMs = 100, [int]$UnitEvery = 5, [int]$RescanSecs = 20, [int]$Wait = 0, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public static class KohRt {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [StructLayout(LayoutKind.Sequential)] struct MBI { public IntPtr Base, AllocBase; public uint AllocProtect; public ushort Part; public IntPtr Size; public uint State, Protect, Type; }
  [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr h, IntPtr a, out MBI m, IntPtr len);
  [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint ms);
  const uint SQ = 0x7f4a14;
  static readonly uint[] UN = { 0x7fa6b4, 0x7f853c, 0x7f8ccc, 0x7f8024 };
  static IntPtr h;
  static uint U32(long a) { var b = new byte[4]; IntPtr r; ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(4), out r); return BitConverter.ToUInt32(b, 0); }
  static void Scan(List<uint> sq, List<uint> un) {
    sq.Clear(); un.Clear(); long a = 0x10000; MBI m;
    while (a < 0xfff00000L && VirtualQueryEx(h, new IntPtr(a), out m, new IntPtr(Marshal.SizeOf(typeof(MBI)))) != IntPtr.Zero) {
      long sz = m.Size.ToInt64(); if (sz <= 0) break;
      if (m.State == 0x1000 && (m.Protect & 0xff) == 4) {
        var b = new byte[sz]; IntPtr r; ReadProcessMemory(h, m.Base, b, m.Size, out r); long n = r.ToInt64(); uint ba = (uint)m.Base.ToInt64();
        for (int i = 0; i + 4 <= n; i += 4) { if (b[i + 2] != 0x7f || b[i + 3] != 0) continue; uint v = BitConverter.ToUInt32(b, i);
          if (v == SQ) sq.Add(ba + (uint)i); else if (Array.IndexOf(UN, v) >= 0) un.Add(ba + (uint)i); }
      }
      a = m.Base.ToInt64() + sz;
    }
  }
  public static void Run(int pid, string path, int secs, int gap, int every, int rescan, int wait) {
    h = OpenProcess(0x0410, false, pid); timeBeginPeriod(1);
    var sq = new List<uint>(); var un = new List<uint>(); var sw = Stopwatch.StartNew(); long scanAt = 0, next = 0; int k = 0;
    if (wait > 0) { do { Thread.Sleep(100); Scan(sq, un); } while (sq.Count == 0 && sw.ElapsedMilliseconds < 120000); Console.WriteLine("battle after {0} ms", sw.ElapsedMilliseconds); sw.Restart(); }
    using (var f = new BinaryWriter(new BufferedStream(File.Create(path), 1 << 20))) {
      while (sw.ElapsedMilliseconds < secs * 1000L) {
        if (sw.ElapsedMilliseconds >= scanAt) { long t0 = sw.ElapsedMilliseconds; Scan(sq, un); Console.WriteLine("scan {0} ms: {1} squads, {2} units", sw.ElapsedMilliseconds - t0, sq.Count, un.Count); scanAt = sw.ElapsedMilliseconds + (wait > 0 && sw.ElapsedMilliseconds < 4000 ? 400L : rescan * 1000L); next = sw.ElapsedMilliseconds; }
        bool u = k % every == 0; k++;
        uint g = U32(0x912e94);
        f.Write((byte)'S'); f.Write((uint)sw.ElapsedMilliseconds); f.Write(U32((long)g + 0x318)); f.Write((uint)sq.Count); f.Write(u ? (uint)un.Count : 0u);
        IntPtr r; var bs = new byte[0x1c0]; var bu = new byte[0xc0];
        foreach (var a in sq) { ReadProcessMemory(h, new IntPtr((long)a), bs, new IntPtr(bs.Length), out r); f.Write(a); f.Write(bs); }
        if (u) foreach (var a in un) { ReadProcessMemory(h, new IntPtr((long)a), bu, new IntPtr(bu.Length), out r); f.Write(a); f.Write(bu); }
        next += gap; long w = next - sw.ElapsedMilliseconds; if (w > 0) Thread.Sleep((int)w);
      }
    }
  }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
[KohRt]::Run($p.Id, $Out, $Secs, $GapMs, $UnitEvery, $RescanSecs, $Wait)
