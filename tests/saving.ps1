# The Save as window with its types, and what stays with a file when it is saved.
. "$PSScriptRoot\probe.ps1"
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Box{[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr SendMessage(IntPtr h,int m,IntPtr a,StringBuilder b);[DllImport("user32.dll")]static extern IntPtr GetParent(IntPtr h);[DllImport("user32.dll")]static extern int GetDlgCtrlID(IntPtr h);[DllImport("user32.dll")]static extern IntPtr SendMessage(IntPtr h,int m,IntPtr a,IntPtr b);public static string Row(IntPtr h,int i){var b=new StringBuilder(600);SendMessage(h,0x148,(IntPtr)i,b);return b.ToString();}public static void Pick(IntPtr h,int i){SendMessage(h,0x14f,(IntPtr)1,IntPtr.Zero);SendMessage(h,0x14e,(IntPtr)i,IntPtr.Zero);foreach(int c in new[]{1,8})SendMessage(GetParent(h),0x111,(IntPtr)(GetDlgCtrlID(h)|c<<16),h);SendMessage(h,0x14f,IntPtr.Zero,IntPtr.Zero);}}'
# Not in the temporary folder, where some programs that run tests have their own copy.
# Windows makes a sound with the question to replace a file. This turns it off in the
# program that is being tested.
Add-Type 'using System;using System.Runtime.InteropServices;public class Mute{[DllImport("kernel32.dll",CharSet=CharSet.Ansi)]static extern IntPtr GetProcAddress(IntPtr m,string n);[DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern IntPtr LoadLibrary(string n);[DllImport("kernel32.dll")]static extern bool WriteProcessMemory(IntPtr p,IntPtr a,byte[] b,IntPtr n,IntPtr d);[DllImport("kernel32.dll")]static extern bool VirtualProtectEx(IntPtr p,IntPtr a,IntPtr n,int f,out int o);public static bool Do(IntPtr p){var a=GetProcAddress(LoadLibrary("user32.dll"),"MessageBeep");int o;var b=RuntimeInformation.ProcessArchitecture==Architecture.Arm64?new byte[]{0x20,0,0x80,0x52,0xC0,3,0x5F,0xD6}:new byte[]{0xB8,1,0,0,0,0xC3};var n=(IntPtr)b.Length;return VirtualProtectEx(p,a,n,0x40,out o)&&WriteProcessMemory(p,a,b,n,IntPtr.Zero)&&VirtualProtectEx(p,a,n,o,out o);}}'
$folder="$root\target\saving-$PID";[void][IO.Directory]::CreateDirectory($folder)
function Open-SaveAs{
 [void][Probe]::PostMessage($h,0x8001,5,0)
 foreach($i in 1..200){$d=[Probe]::Popup($p.Id,'#32770');if($d -ne 0){$script:types=[Probe]::Children($d,'ComboBox')|Where-Object{[Box]::Row($_,0) -like 'All types*'}|Select-Object -First 1;if($types){break}};Start-Sleep -Milliseconds 50}
 if(!$types){throw 'FAILED the Save as window did not open'};Start-Sleep -Milliseconds 300;$d
}
function Get-Type{[Box]::Row($types,[Probe]::S($types,0x147))}
function Get-Folder($d){
 $c=[Windows.Automation.Condition]::TrueCondition
 foreach($x in [Windows.Automation.AutomationElement]::FromHandle($d).FindAll('Descendants',$c)){if($x.Current.Name -match '^Address: (.*)'){return Split-Path $Matches[1] -Leaf}}
}
# Type a name unless the one that is there is fine, save, and wait for this file.
function Save-As($d,$name,$file){
 $edit=[Probe]::Children($d,'Edit')|Select-Object -First 1
 if($name){[void][Probe]::S($edit,177,0,-1);foreach($c in "$folder\$name".ToCharArray()){[void][Probe]::PostMessage($edit,258,[int]$c,1)};Start-Sleep -Milliseconds 300}
 [void][Probe]::PostMessage($d,273,1,0)
 foreach($i in 1..100){if(Test-Path "$folder\$file"){break};Start-Sleep -Milliseconds 50};Wait-App 300
 Assert-Editor ((Test-Path "$folder\$file") -and [Probe]::Popup($p.Id,'#32770') -eq 0) "it is saved as $file (there: $((Get-ChildItem $folder -Name) -join ', '); open: $([Probe]::Popup($p.Id,'#32770')))"
}
try{
 $p=Start-Process $swift -PassThru;$h=[Probe]::Opened($p.Id);$e=Get-Editor
 [void][Probe]::PostMessage($e,258,97,1);Wait-App 100
 $d=Open-SaveAs
 $rows=0..([Probe]::S($types,0x146)-1)|ForEach-Object{[Box]::Row($types,$_)}
 Assert-Editor ($rows.Count -gt 90 -and $rows -contains 'AutoIt (*.au3)' -and $rows -contains 'Verilog file (*.v;*.sv;*.vh;*.svh)') "the window has all types of file ($($rows.Count))"
 Assert-Editor ((Get-Type) -eq 'Normal text file (*.txt)') 'a new tab starts as a text file'
 Save-As $d 'note' 'note.txt'
 # Without a folder in the name, it has to be the one that the file is in.
 $d=Open-SaveAs;[Box]::Pick($types,[array]::IndexOf($rows,'Python file (*.py;*.pyw)'));Start-Sleep -Milliseconds 200
 # Windows leaves the extension out here when it is set to hide them.
 $name=[Probe]::Text([Probe]::Children($d,'Edit')[0])
 Assert-Editor ($name -in 'note.py','note') "another type changes the extension ($name)"
 Assert-Editor ((Get-Folder $d) -eq (Split-Path $folder -Leaf)) "the window opens in the folder of the file ($(Get-Folder $d))"
 Save-As $d '' 'note.py'
 $d=Open-SaveAs;Assert-Editor ((Get-Type) -like 'Python*') 'the type follows the file'
 [Box]::Pick($types,0);Start-Sleep -Milliseconds 200
 Save-As $d 'Makefile' 'Makefile'
 $d=Open-SaveAs;[Box]::Pick($types,1);Start-Sleep -Milliseconds 200
 Save-As $d 'own.log' 'own.log'
 # Save it again under the name that is filled in, and agree to replace the file.
 [void][Probe]::PostMessage((Get-Editor),258,98,1);Wait-App 200
 $d=Open-SaveAs;$name=[Probe]::Text([Probe]::Children($d,'Edit')[0])
 if(![Mute]::Do($p.Handle)){throw 'FAILED the question would make a sound'}
 [void][Probe]::PostMessage($d,273,1,0)
 foreach($i in 1..60){$ask=[Probe]::Popup($p.Id,'#32770');if($ask -ne 0 -and $ask -ne $d){[void][Probe]::PostMessage($ask,0x466,6,0);break};Start-Sleep -Milliseconds 50}
 foreach($i in 1..60){if([IO.File]::ReadAllText("$folder\own.log") -match 'b'){break};Start-Sleep -Milliseconds 50}
 $files=(Get-ChildItem $folder -Name) -join ', '
 Assert-Editor ([IO.File]::ReadAllText("$folder\own.log") -match 'b' -and !(Test-Path "$folder\own")) "a type that isn't in the list keeps its extension ($name; there: $files)"
 Stop-Editor
 foreach($kind in 'hidden','created','stream','access'){
  $f="$folder\$kind.txt";[IO.File]::WriteAllText($f,'hello');$i=Get-Item $f
  switch($kind){
   'hidden'{$i.Attributes='Hidden,Archive'}
   'created'{$i.CreationTime='2020-02-03'}
   'stream'{Set-Content $f -Stream note 'kept'}
   'access'{$c=Get-Acl $f;$c.SetAccessRuleProtection($true,$true);Set-Acl $f $c}
  }
  $p=Start-Process $swift -ArgumentList "`"$f`"" -PassThru;$h=[Probe]::Opened($p.Id);$e=Get-Editor
  [void][Probe]::PostMessage($e,258,97,1);Save-File $f {Send-Command 4};Stop-Editor;$i=Get-Item $f -Force
  $ok=switch($kind){'hidden'{"$($i.Attributes)" -match 'Hidden'}'created'{$i.CreationTime.Year -eq 2020}'stream'{[bool](Get-Item $f -Stream note -EA 0)}'access'{(Get-Acl $f).AreAccessRulesProtected}}
  Assert-Editor ($ok -and [IO.File]::ReadAllText($f) -eq 'ahello' -and !(Get-ChildItem $folder -Filter '.swiftpad*' -Force)) "saving keeps this: $kind"
 }
}finally{
 Stop-Editor
 # Something that syncs or scans files can still have one open.
 foreach($i in 1..20){Remove-Item $folder -Recurse -Force -ErrorAction Ignore;if(!(Test-Path $folder)){break};Start-Sleep -Milliseconds 250}
}
