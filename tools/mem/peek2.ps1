# Sample game time and realm population (+0xac) / growth accumulator (+0xb0) for given realm addresses.
param([int]$N = 5, [int]$GapMs = 20000, [string]$Realms = "", [string]$Proc = "KoH")
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class KohPeek2 {
  [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint a, bool b, int pid);
  [DllImport("kernel32.dll")] public static extern bool ReadProcessMemory(IntPtr h, IntPtr addr, byte[] buf, IntPtr size, out IntPtr read);
  public static int I32(IntPtr h, long a) { var b = new byte[4]; IntPtr r; ReadProcessMemory(h, new IntPtr(a), b, new IntPtr(4), out r); return BitConverter.ToInt32(b, 0); }
}
"@
$p = Get-Process $Proc | Select-Object -First 1
$h = [KohPeek2]::OpenProcess(0x0410, $false, $p.Id)
$rs = $Realms.Split(',') | ForEach-Object { [Convert]::ToInt64($_, 16) }
$sw = [System.Diagnostics.Stopwatch]::StartNew()
for ($i = 0; $i -lt $N; $i++) {
  $g = [KohPeek2]::I32($h, 0x912e94); $t = [KohPeek2]::I32($h, [long]$g + 0x318)
  $pops = ($rs | ForEach-Object { "{0}/{1}" -f [KohPeek2]::I32($h, $_ + 0xac), [KohPeek2]::I32($h, $_ + 0xb0) }) -join ' '
  "{0} {1} {2}" -f $sw.ElapsedMilliseconds, $t, $pops
  if ($i -lt $N - 1) { Start-Sleep -Milliseconds $GapMs }
}
