# Cut and copy. The test copy of the program can't reach the real clipboard: its calls
# are only counted, so whatever you copied stays there.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Clip{[DllImport("kernel32.dll",CharSet=CharSet.Ansi)]static extern IntPtr GetProcAddress(IntPtr m,string n);[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern IntPtr LoadLibrary(string n);[DllImport("kernel32.dll")]static extern bool WriteProcessMemory(IntPtr p,IntPtr a,byte[] b,IntPtr n,IntPtr d);[DllImport("kernel32.dll")]static extern bool ReadProcessMemory(IntPtr p,IntPtr a,byte[] b,IntPtr n,IntPtr d);[DllImport("kernel32.dll")]static extern IntPtr VirtualAllocEx(IntPtr p,IntPtr a,IntPtr n,int t,int f);[DllImport("kernel32.dll")]static extern bool VirtualProtectEx(IntPtr p,IntPtr a,IntPtr n,int f,out int o);static IntPtr at;
static bool Put(IntPtr p,string n,byte[] b){var a=GetProcAddress(LoadLibrary("user32.dll"),n);int o;return VirtualProtectEx(p,a,(IntPtr)b.Length,0x40,out o)&&WriteProcessMemory(p,a,b,(IntPtr)b.Length,IntPtr.Zero)&&VirtualProtectEx(p,a,(IntPtr)b.Length,o,out o);}
public static bool Do(IntPtr p){at=VirtualAllocEx(p,IntPtr.Zero,(IntPtr)4096,0x3000,4);var yes=new byte[]{0xB8,1,0,0,0,0xC3};var c=new byte[16];c[0]=0x48;c[1]=0xB8;BitConverter.GetBytes(at.ToInt64()).CopyTo(c,2);c[10]=0xFF;c[11]=0;c[12]=0x48;c[13]=0x89;c[14]=0xD0;c[15]=0xC3;
return at!=IntPtr.Zero&&Put(p,"OpenClipboard",yes)&&Put(p,"EmptyClipboard",yes)&&Put(p,"CloseClipboard",yes)&&Put(p,"SetClipboardData",c);}
public static int Count(IntPtr p){var b=new byte[4];ReadProcessMemory(p,at,b,(IntPtr)4,IntPtr.Zero);return BitConverter.ToInt32(b,0);}}'
$f="$work\clip-$PID.txt";$all="one two`nthree`n"
function Get-Text{$n=[Probe]::S($e,2006);-join(0..$n|Where-Object{$_ -lt $n}|ForEach-Object{[char][Probe]::S($e,2007,$_,0)})}
function Try-It($name,$from,$to,$left,[scriptblock]$do){
 [void][Probe]::S($e,2160,$from,$to);Wait-App 200;$n=[Clip]::Count($p.Handle);& $do;Wait-App 200
 $text=Get-Text;Assert-Editor ([Clip]::Count($p.Handle) -gt $n -and $text -eq $left) "$name ($($text -replace "`n",'\n'))"
 if($left -ne $all){Send-Command 2176;Assert-Editor ((Get-Text) -eq $all) 'one undo brings it back'}
}
function Push-Button($x){$a=$x+65536*45;[void][Probe]::PostMessage($h,513,1,$a);[void][Probe]::PostMessage($h,514,0,$a)}
[IO.File]::WriteAllText($f,$all);$p=Start-Process $swift -ArgumentList "`"$f`"" -PassThru
try{
 $h=[Probe]::Opened($p.Id);Wait-App 400;$e=Get-Editor;if(![Clip]::Do($p.Handle)){throw 'FAILED the clipboard could not be kept apart'}
 Try-It 'Ctrl+C copies the selection' 0 3 $all {[Probe]::Press($e,67,'c')}
 Try-It 'Ctrl+X cuts the selection' 0 4 "two`nthree`n" {[Probe]::Press($e,88,'c')}
 Try-It 'Ctrl+C copies the line' 1 1 $all {[Probe]::Press($e,67,'c')}
 Try-It 'Ctrl+X cuts the line' 1 1 "three`n" {[Probe]::Press($e,88,'c')}
 Try-It 'the copy button copies the line' 1 1 $all {Push-Button 280}
 Try-It 'the cut button cuts the line' 9 9 "one two`n" {Push-Button 254}
 Try-It 'the cut button cuts the selection' 0 4 "two`nthree`n" {Push-Button 254}
 [void][Probe]::S($e,2171,1,0);Wait-App 300;$n=[Clip]::Count($p.Handle);[Probe]::Press($e,88,'c');Wait-App 200
 Assert-Editor ((Get-Text) -eq $all -and [Clip]::Count($p.Handle) -eq $n) 'a read-only file stays as it is'
}finally{Stop-Editor;Remove-Item $f}
