# Pack the program files for the setup program: .\tools\pack.ps1 files... -Out file
param([Parameter(Mandatory)][string[]]$Files,[Parameter(Mandatory)][string]$Out)
$ErrorActionPreference='Stop'
Add-Type @'
using System;using System.ComponentModel;using System.Runtime.InteropServices;
public class Packer{
 [DllImport("cabinet.dll",SetLastError=true)]static extern bool CreateCompressor(uint kind,IntPtr a,out IntPtr h);
 [DllImport("cabinet.dll",SetLastError=true)]static extern bool SetCompressorInformation(IntPtr h,int what,ref uint value,UIntPtr n);
 [DllImport("cabinet.dll",SetLastError=true)]static extern bool Compress(IntPtr h,byte[] a,UIntPtr n,byte[] b,UIntPtr m,out UIntPtr size);
 [DllImport("cabinet.dll")]static extern bool CloseCompressor(IntPtr h);
 public static byte[] Pack(byte[] a){
  IntPtr h;uint block=16<<20;UIntPtr n;var b=new byte[a.Length+65536];
  // 5 is LZMS, the strongest that Windows has built in.
  if(!CreateCompressor(5,IntPtr.Zero,out h)||!SetCompressorInformation(h,1,ref block,(UIntPtr)4)||!Compress(h,a,(UIntPtr)a.Length,b,(UIntPtr)b.Length,out n))throw new Win32Exception();
  CloseCompressor(h);Array.Resize(ref b,(int)n);return b;
 }
}
'@
$all=[IO.MemoryStream]::new();$w=[IO.BinaryWriter]::new($all)
foreach($f in Get-Item $Files){
 $name=[Text.Encoding]::UTF8.GetBytes($f.Name)
 $w.Write([uint32]$name.Length);$w.Write($name);$w.Write([uint32]$f.Length);$w.Write([IO.File]::ReadAllBytes($f.FullName))
}
$data=$all.ToArray()
[void](New-Item -ItemType Directory -Force (Split-Path $Out))
$packed=[Packer]::Pack($data)
[IO.File]::WriteAllBytes($Out,[BitConverter]::GetBytes([uint64]$data.Length)+$packed)
"Packed {0:n1} MB into {1:n1} MB" -f ($data.Length/1e6),($packed.Length/1e6)
