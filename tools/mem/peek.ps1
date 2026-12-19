# Sample KoH game time (G+0x318, ms) against a wall-clock stopwatch inside the guest.
param([int]$N = 7, [int]$GapMs = 10000, [string]$Proc = "KoH")
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class KohPeek {
  [DllImport("kernel32.dll", SetLastError=true)] public static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  public static uint U32(IntPtr h, long a) { var b = new byte[4]; IntPtr r; ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(4), out r); return BitConverter.ToUInt32(b, 0); }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
$h = [KohPeek]::OpenProcess(0x0410, $false, $p.Id)
$sw = [System.Diagnostics.Stopwatch]::StartNew()
for ($i = 0; $i -lt $N; $i++) {
  $g = [KohPeek]::U32($h, 0x912e94)
  $t = [KohPeek]::U32($h, [long]$g + 0x318)
  "{0} {1}" -f $sw.ElapsedMilliseconds, $t
  if ($i -lt $N - 1) { Start-Sleep -Milliseconds $GapMs }
}
