# Dump committed private/RW memory of KoH.exe to a file: records [u32 base][u32 size][bytes]
param([string]$Out = "C:\koh\mem\koh.mem", [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Runtime.InteropServices;
public static class KohMem {
  [StructLayout(LayoutKind.Sequential)]
  public struct MBI { public IntPtr BaseAddress; public IntPtr AllocationBase; public uint AllocationProtect; public ushort PartitionId; public IntPtr RegionSize; public uint State; public uint Protect; public uint Type; }
  [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr VirtualQueryEx(IntPtr h, IntPtr addr, out MBI mbi, IntPtr len);
  public static long Dump(int pid, string path) {
    IntPtr h = OpenProcess(0x0410, false, pid);
    if (h == IntPtr.Zero) throw new Exception("OpenProcess " + Marshal.GetLastWin32Error());
    long total = 0; long addr = 0x10000;
    using (var fs = new FileStream(path, FileMode.Create)) using (var bw = new BinaryWriter(fs)) {
      while (addr < 0xFFFF0000L) {
        MBI m;
        if (VirtualQueryEx(h, new IntPtr(addr), out m, new IntPtr(Marshal.SizeOf(typeof(MBI)))) == IntPtr.Zero) break;
        long b = m.BaseAddress.ToInt64(); long sz = m.RegionSize.ToInt64();
        bool rw = (m.Protect & 0x04) != 0 || (m.Protect & 0x40) != 0 || (m.Protect & 0x08) != 0 || (m.Protect & 0x02) != 0 || (m.Protect & 0x20) != 0;
        bool guard = (m.Protect & 0x100) != 0;
        if (m.State == 0x1000 && rw && !guard && (m.Type == 0x20000 || m.Type == 0x1000000)) {
          // private memory, or image (to get .data of KoH.exe)
          long off = 0;
          while (off < sz) {
            int chunk = (int)Math.Min(sz - off, 1 << 24);
            var buf = new byte[chunk]; IntPtr rd;
            if (ReadProcessMemory(h, new IntPtr(b + off), buf, new IntPtr(chunk), out rd) && rd.ToInt64() > 0) {
              bw.Write((uint)(b + off)); bw.Write((uint)rd.ToInt64()); bw.Write(buf, 0, (int)rd.ToInt64()); total += rd.ToInt64();
            }
            off += chunk;
          }
        }
        addr = b + sz;
      }
    }
    return total;
  }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
$n = [KohMem]::Dump($p.Id, $Out)
"pid=$($p.Id) bytes=$n ws=$($p.WorkingSet64)"
