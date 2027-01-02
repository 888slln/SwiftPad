# For the update tests: a small server on this PC that answers like GitHub, a copy of
# SwiftPad that may be replaced, and a newer version of it.
. "$PSScriptRoot\probe.ps1"
Add-Type @'
using System;using System.Collections.Generic;using System.IO;using System.Net;using System.Net.Sockets;using System.Text;using System.Threading;
public class Hub{
 public static string Page="";public static byte[] Zip=new byte[0];public static int Code=200,Wait=0;public static List<string> Asked=new List<string>();static TcpListener l;
 public static int Start(){l=new TcpListener(IPAddress.Loopback,0);l.Start();var t=new Thread(Run);t.IsBackground=true;t.Start();return((IPEndPoint)l.LocalEndpoint).Port;}
 public static void Stop(){l.Stop();}
 static void Run(){try{while(true)using(var c=l.AcceptTcpClient()){
  var s=c.GetStream();var b=new StringBuilder();int x;while(!b.ToString().EndsWith("\r\n\r\n")&&(x=s.ReadByte())>=0)b.Append((char)x);
  lock(Asked)Asked.Add(b.ToString());
  var body=b.ToString().StartsWith("GET /latest.zip")?Zip:Encoding.UTF8.GetBytes(Page);
  if(body==Zip)Thread.Sleep(Wait);
  var head=Encoding.ASCII.GetBytes("HTTP/1.1 "+Code+" X\r\nSet-Cookie: id=1234\r\nContent-Length: "+body.Length+"\r\nConnection: close\r\n\r\n");
  s.Write(head,0,head.Length);s.Write(body,0,body.Length);s.Flush();
 }}catch(SocketException){}catch(IOException){Run();}}
}
'@
$app="$work\updates-$PID";$exe="$app\SwiftPad.exe";$new="$app-new\SwiftPad"
[void][IO.Directory]::CreateDirectory($app);[void][IO.Directory]::CreateDirectory($new)
Copy-Item $swift,"$(Split-Path $swift)\Scintilla.dll","$(Split-Path $swift)\Lexilla.dll" $app
Copy-Item "$app\*" $new
# The new version is the same program with another version number in it.
$now=[regex]::Match([IO.File]::ReadAllText("$root\Cargo.toml"),'version = "([^"]+)"').Groups[1].Value;$next='9'+$now.Substring(1)
$l=[Text.Encoding]::Latin1;$text=$l.GetString([IO.File]::ReadAllBytes("$new\SwiftPad.exe"))
foreach($c in [Text.Encoding]::UTF8,[Text.Encoding]::Unicode){$text=$text.Replace($l.GetString($c.GetBytes($now)),$l.GetString($c.GetBytes($next)))}
[IO.File]::WriteAllBytes("$new\SwiftPad.exe",$l.GetBytes($text));[IO.File]::WriteAllText("$new\guide.md",'new')
Compress-Archive $new "$app.zip" -Force
[Hub]::Zip=[IO.File]::ReadAllBytes("$app.zip");$sum=(Get-FileHash "$app.zip").Hash
$port=[Hub]::Start();$env:SWIFTPAD_UPDATES="http://127.0.0.1:$port/latest"
function Set-Release($tag,$digest=$sum,$url="http://127.0.0.1:$port/latest.zip"){[Hub]::Page="{`"tag_name`":`"$tag`",`"body`":`"a \`"quote\`"`",`"assets`":[{`"name`":`"SwiftPad-$arch.zip`",`"digest`":`"sha256:$digest`",`"browser_download_url`":`"$url`"}]}"}
$state="$env:LOCALAPPDATA\SwiftPad";$stamp="$state\updates.txt";$old=(Get-FileHash $exe).Hash;$fresh=(Get-FileHash "$new\SwiftPad.exe").Hash
function Get-Now{(Get-FileHash $exe).Hash}
function Start-It{$script:p=Start-Process $exe -PassThru;$script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor;Wait-App 300}
function Get-Message{foreach($i in 1..100){$w=[Probe]::Popup($p.Id,'SwiftPadPopup');if($w -ne 0){return $w};Start-Sleep -Milliseconds 100};throw 'FAILED no message'}
# Agree to the question after a click on the box.
function Agree-It{$w=Get-Message;$t=[Probe]::Text($w);Send-Key $w 13;foreach($i in 1..40){if([Probe]::Popup($p.Id,'SwiftPadPopup') -ne $w){break};Start-Sleep -Milliseconds 50};$t}
function Install-It{[void][Probe]::PostMessage($h,0x8001,113,0);[void](Agree-It);$w=Get-Message;[Probe]::Text($w);Send-Key $w 27;Wait-App 300}
function Get-New{$script:p=$null;[void](Wait-For {$script:p=Get-Process SwiftPad -ErrorAction Ignore|Where-Object{$_.Path -eq $exe}|Select-Object -First 1;$script:p});$script:h=[Probe]::Opened($p.Id);$script:e=Get-Editor;Wait-App 500}
# Ask for an update, and return what SwiftPad says.
function Ask-It{[void][Probe]::PostMessage($h,0x8001,398,0);$w=Get-Message;[Probe]::Text($w);Send-Key $w 27;Wait-App 300}
# The box sits left of the window buttons, which are 132 wide. Its edge has the accent colour.
Add-Type -AssemblyName System.Drawing
Add-Type 'using System;using System.Runtime.InteropServices;public class Top{[StructLayout(LayoutKind.Sequential)]public struct R{public int l,t,r,b;}[DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern int GetDpiForWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,int f);}'
function Get-Spot{$r=[Top+R]::new();[void][Top]::GetClientRect($h,[ref]$r);$k=[Top]::GetDpiForWindow($h)/96;@($r.r,[int]($r.r-172*$k),[int](15*$k),[int](6*$k))}
function Test-Box{
 $r=Get-Spot;$b=[Drawing.Bitmap]::new($r[0],60);$g=[Drawing.Graphics]::FromImage($b);$dc=$g.GetHdc();[void][Top]::PrintWindow($h,$dc,3);$g.ReleaseHdc($dc)
 if($env:SHOT){$b.Save($env:SHOT)}
 $in=$b.GetPixel($r[1],$r[3]);$out=$b.GetPixel($r[1],1);$g.Dispose();$b.Dispose();$in.ToArgb() -ne $out.ToArgb()
}
function Push-Box{$r=Get-Spot;$at=[IntPtr]($r[2]*65536+$r[1]);[void][Probe]::PostMessage($h,0x201,1,$at);[void][Probe]::PostMessage($h,0x202,0,$at)}
function Wait-For([scriptblock]$ok){foreach($i in 1..100){if(& $ok){return $true};Start-Sleep -Milliseconds 100};$false}
