# Cut and copy. The test copy of the program can't reach the real clipboard: its calls
# are only counted, so whatever you copied stays there.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Runtime.InteropServices;public class Clip{[DllImport("kernel32.dll",CharSet=CharSet.Ansi)]static extern IntPtr GetProcAddress(IntPtr m,string n);[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern IntPtr LoadLibrary(string n);[DllImport("kernel32.dll")]static extern bool WriteProcessMemory(IntPtr p,IntPtr a,byte[] b,IntPtr n,IntPtr d);[DllImport("kernel32.dll")]static extern bool ReadProcessMemory(IntPtr p,IntPtr a,byte[] b,IntPtr n,IntPtr d);[DllImport("kernel32.dll")]static extern IntPtr VirtualAllocEx(IntPtr p,IntPtr a,IntPtr n,int t,int f);[DllImport("kernel32.dll")]static extern bool VirtualProtectEx(IntPtr p,IntPtr a,IntPtr n,int f,out int o);static IntPtr at;
static bool Put(IntPtr p,string n,byte[] b){var a=GetProcAddress(LoadLibrary("user32.dll"),n);int o;return VirtualProtectEx(p,a,(IntPtr)b.Length,0x40,out o)&&WriteProcessMemory(p,a,b,(IntPtr)b.Length,IntPtr.Zero)&&VirtualProtectEx(p,a,(IntPtr)b.Length,o,out o);}
// The same for Arm processors. The functions only jump to code in the memory at "at".
static byte[] Code(long data,params uint[] w){var b=new byte[w.Length*4+(data==0?0:8)];Buffer.BlockCopy(w,0,b,0,w.Length*4);if(data!=0)BitConverter.GetBytes(data).CopyTo(b,w.Length*4);return b;}
static bool Jump(IntPtr p,string n,int to,byte[] b){return WriteProcessMemory(p,at+to,b,(IntPtr)b.Length,IntPtr.Zero)&&Put(p,n,Code(at.ToInt64()+to,0x58000050,0xD61F0200));}
static bool Arm(IntPtr p){const uint ret=0xD65F03C0,nop=0xD503201F;long a=at.ToInt64();var yes=Code(0,0x52800020,ret);
var t=System.Text.Encoding.Unicode.GetBytes("new \0");WriteProcessMemory(p,at+64,t,(IntPtr)t.Length,IntPtr.Zero);
return Jump(p,"OpenClipboard",256,Code(a+8,0x58000088,0xB9400100,ret,nop))
&&Jump(p,"GetClipboardData",320,Code(a+64,0x7100341F,0x54000061,0x58000080,ret,0xD2800000,ret))
&&Jump(p,"SetClipboardData",384,Code(a,0x580000C8,0xB9400109,0x11000529,0xB9000109,0xAA0103E0,ret))
&&Put(p,"EmptyClipboard",yes)&&Put(p,"CloseClipboard",yes);}
public static bool Do(IntPtr p){at=VirtualAllocEx(p,IntPtr.Zero,(IntPtr)4096,0x3000,0x40);if(RuntimeInformation.ProcessArchitecture==Architecture.Arm64){Open(p,true);return at!=IntPtr.Zero&&Arm(p);}var yes=new byte[]{0xB8,1,0,0,0,0xC3};var c=new byte[16];c[0]=0x48;c[1]=0xB8;BitConverter.GetBytes(at.ToInt64()).CopyTo(c,2);c[10]=0xFF;c[11]=0;c[12]=0x48;c[13]=0x89;c[14]=0xD0;c[15]=0xC3;
Open(p,true);var q=new byte[13];q[0]=0x48;q[1]=0xB8;BitConverter.GetBytes(at.ToInt64()+8).CopyTo(q,2);q[10]=0x8B;q[11]=0;q[12]=0xC3;
var t=System.Text.Encoding.Unicode.GetBytes("new \0");WriteProcessMemory(p,at+64,t,(IntPtr)t.Length,IntPtr.Zero);
// The text above for Unicode text, and nothing for other kinds.
var g=new byte[]{0x83,0xF9,13,0x75,11,0x48,0xB8,0,0,0,0,0,0,0,0,0xC3,0x31,0xC0,0xC3};BitConverter.GetBytes(at.ToInt64()+64).CopyTo(g,7);
return at!=IntPtr.Zero&&Put(p,"OpenClipboard",q)&&Put(p,"GetClipboardData",g)&&Put(p,"EmptyClipboard",yes)&&Put(p,"CloseClipboard",yes)&&Put(p,"SetClipboardData",c);}
public static void Open(IntPtr p,bool yes){WriteProcessMemory(p,at+8,BitConverter.GetBytes(yes?1:0),(IntPtr)4,IntPtr.Zero);}
[StructLayout(LayoutKind.Sequential)]struct Gui{public int cb,flags;public IntPtr active,focus,capture,menu,move,caret;public int l,t,r,b;}
[DllImport("user32.dll")]static extern bool GetGUIThreadInfo(int t,ref Gui g);[DllImport("user32.dll")]static extern int GetWindowThreadProcessId(IntPtr h,IntPtr p);[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);
// Keep it in use for this long. Returns a thread that notes how long it really was.
public static long Held;
public static System.Threading.Thread Busy(IntPtr p,int ms){Open(p,false);var w=System.Diagnostics.Stopwatch.StartNew();var t=new System.Threading.Thread(()=>{System.Threading.Thread.Sleep(ms);Open(p,true);Held=w.ElapsedMilliseconds;});t.Priority=System.Threading.ThreadPriority.Highest;t.Start();return t;}
public static IntPtr Focus(IntPtr h){var g=new Gui();g.cb=Marshal.SizeOf(g);GetGUIThreadInfo(GetWindowThreadProcessId(h,IntPtr.Zero),ref g);return g.focus;}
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
 # Another program uses the clipboard for a moment, or for too long.
 function Use-Busy($ms,$key){
  $script:n=[Clip]::Count($p.Handle);$t=[Clip]::Busy($p.Handle,$ms);[Probe]::Press($e,$key,'c');$t.Join();Wait-App 300
 }
 [void][Probe]::S($e,2160,0,4);Use-Busy 500 88
 Assert-Editor ((Get-Text) -eq "two`nthree`n" -and [Clip]::Count($p.Handle) -gt $n) "cutting waits for it (in use for $([Clip]::Held) ms)";Send-Command 2176
 [void][Probe]::S($e,2160,0,4);Use-Busy 2000 88
 Assert-Editor ((Get-Text) -eq $all -and [Clip]::Count($p.Handle) -eq $n) 'and never removes text that it could not copy'
 [void][Probe]::S($e,2025,1);Use-Busy 2000 88;Assert-Editor ((Get-Text) -eq $all) 'nor a line'
 [void][Probe]::S($e,2025,0);Use-Busy 500 86;Assert-Editor ((Get-Text) -eq "new $all") "pasting waits as well (in use for $([Clip]::Held) ms)";Send-Command 2176
 # Back from another program, the keyboard is for the text again.
 foreach($i in 1..3){
  [void][Clip]::ShowWindow($h,6);Start-Sleep -Milliseconds 300;[void][Clip]::ShowWindow($h,9);Wait-App 300
  if([Clip]::Focus($h) -ne $e){throw "FAILED the text has no focus after coming back: $([Probe]::Class([Clip]::Focus($h)))"}
  [void][Probe]::PostMessage($h,6,0,0);[void][Probe]::PostMessage($h,6,1,0);Wait-App 200
  if([Clip]::Focus($h) -ne $e){throw 'FAILED the text has no focus after the window got it'}
 }
 'PASS the text has the keyboard after coming back'
 [void][Probe]::S($e,2171,1,0);Wait-App 300;$n=[Clip]::Count($p.Handle);[Probe]::Press($e,88,'c');Wait-App 200
 Assert-Editor ((Get-Text) -eq $all -and [Clip]::Count($p.Handle) -eq $n) 'a read-only file stays as it is'
}finally{Stop-Editor;Remove-Item $f}
