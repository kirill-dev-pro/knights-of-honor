# Make the single battle ("Сражение" -> "Битва на открытой местости") of a running KoH.exe 1.05.1532 load another
# battle template: every "open field" entry of the template list gets the path of the wanted one (Q29: rafts).
# Memory of the process only: the game's files are not touched, restart the game to undo.
#   battle_swap.ps1                                        # list
#   battle_swap.ps1 -Type "river crossing" -Path "maps/templates/river crossing 2" -Write 1
# Run it when the game has read the list: after one battle was opened and left, before the next "Играть".
# Entry: +0 type, +8 region, +0x10 path, +0x18 name (pointers to wide strings).
param([string]$Type = "river crossing", [string]$Path = "maps/templates/river crossing 2", [int]$Write = 0)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class MD {
 [StructLayout(LayoutKind.Sequential)] struct MBI { public IntPtr b, ab; public uint ap; public ushort part; public IntPtr size; public uint st, pr, ty; }
 [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a,bool b,int p);
 [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h,IntPtr a,byte[] b,IntPtr n,out IntPtr r);
 [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr h,IntPtr a,byte[] b,IntPtr n,out IntPtr r);
 [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr h,IntPtr a,out MBI m,IntPtr n);
 static IntPtr h;
 static string Str(uint a){ if(a<0x10000||a>0x7ffe0000) return null; var b=new byte[160]; IntPtr r; if(!ReadProcessMemory(h,new IntPtr((long)a),b,new IntPtr(160),out r)) return null; var s=Encoding.Unicode.GetString(b); int i=s.IndexOf('\0'); return i<0?null:s.Substring(0,i); }
 static int Find(byte[] b,byte[] k,int from){ for(int i=from;i+k.Length<=b.Length;i+=2){ int j=0; while(j<k.Length&&b[i+j]==k[j]) j++; if(j==k.Length) return i; } return -1; }
 public static void Go(int pid,string type,string path,int write){
  h=OpenProcess(0x438,false,pid); var regs=new List<KeyValuePair<long,byte[]>>(); long a=0x10000; MBI m; IntPtr r;
  while(a<0x7ffe0000 && VirtualQueryEx(h,new IntPtr(a),out m,new IntPtr(Marshal.SizeOf(typeof(MBI))))!=IntPtr.Zero){ long n=m.size.ToInt64();
   if(m.st==0x1000 && (m.pr&0xff)==4 && (m.pr&0x100)==0 && m.ty==0x20000 && n<0x4000000){ var b=new byte[n]; if(ReadProcessMemory(h,m.b,b,m.size,out r)) regs.Add(new KeyValuePair<long,byte[]>(m.b.ToInt64(),b)); }
   a=m.b.ToInt64()+n; }
  var key=Encoding.Unicode.GetBytes(path+"\0"); var strs=new HashSet<uint>();
  foreach(var g in regs) for(int i=Find(g.Value,key,0);i>=0;i=Find(g.Value,key,i+2)) strs.Add((uint)(g.Key+i));
  Console.WriteLine("strings "+strs.Count); uint found=0;
  foreach(var g in regs) for(int i=0x10;i+4<=g.Value.Length;i+=4){ uint v=BitConverter.ToUInt32(g.Value,i); if(!strs.Contains(v)) continue; string t=Str(BitConverter.ToUInt32(g.Value,i-0x10)); Console.WriteLine((g.Key+i).ToString("x")+" type="+t); if(t==type) found=v; }
  int c=0; foreach(var g in regs) for(int i=0;i+0x14<=g.Value.Length;i+=4){ uint v=BitConverter.ToUInt32(g.Value,i), q=BitConverter.ToUInt32(g.Value,i+0x10); if(v<0x10000||q<0x10000||v>0x7ffe0000||q>0x7ffe0000) continue; if((v&1)!=0||(q&1)!=0) continue; if(Str(v)!="open field") continue; string s=Str(q); if(s==null||!s.StartsWith("maps/templates/field ")) continue; c++; Console.WriteLine((g.Key+i).ToString("x")+" "+s); if(write==1&&found!=0) WriteProcessMemory(h,new IntPtr(g.Key+i+0x10),BitConverter.GetBytes(found),new IntPtr(4),out r); }
  Console.WriteLine("entries "+c+" path "+found.ToString("x")); } }
"@
[MD]::Go((Get-Process KoH).Id, $Type, $Path, $Write)
