# The language of SwiftPad itself.
. "$PSScriptRoot\probe.ps1"
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class Names{[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetMenuStringW(IntPtr m,int i,StringBuilder b,int n,int f);public static string Row(IntPtr m,int i){var b=new StringBuilder(200);GetMenuStringW(m,i,b,200,1024);return b.ToString();}[DllImport("user32.dll")]public static extern int GetMenuItemCount(IntPtr m);}'
$set="$env:LOCALAPPDATA\SwiftPad\settings.txt";$own="$env:LOCALAPPDATA\SwiftPad\languages"
function Start-It($language){if($language){[IO.File]::WriteAllText($set,"remember=off`nlanguage=$language")};$script:p=Start-Process $swift -PassThru;$script:h=[Probe]::Opened($p.Id);Wait-App 400}
function Close-Menu{[void][Probe]::PostMessage($h,256,27,1);foreach($i in 1..60){if([Probe]::Popup($p.Id,'#32768') -eq 0){break};Start-Sleep -Milliseconds 50}}
# The first row of the menu that Alt and this key open.
function Get-First($key){
 [Probe]::Press((Get-Editor),$key,'a');foreach($i in 1..60){$m=[Probe]::Popup($p.Id,'#32768');if($m -ne 0){break};Start-Sleep -Milliseconds 50}
 if($m -eq 0){throw 'FAILED no menu opened'};Wait-App 200;$menu=[IntPtr][Probe]::S($m,0x1e1)
 # While it is open, the program draws the rows and has their texts.
 $n=[Names]::GetMenuItemCount($menu);Close-Menu;Wait-App 100;$row=[Names]::Row($menu,0);"$n $row"
}
# The labels of a message, for which this command is.
function Get-Labels($command){
 Send-Command $command 300;foreach($i in 1..60){$d=[Probe]::Popup($p.Id,'SwiftPadPopup');if($d -ne 0){break};Start-Sleep -Milliseconds 50}
 if($d -eq 0){throw 'FAILED no message opened'}
 $all=@([Probe]::Children($d,'Static')+[Probe]::Children($d,'Button')|ForEach-Object{[Probe]::Text($_)})
 [void][Probe]::PostMessage($d,16,0,0);Wait-App 200;$all
}
try{
 Start-It en;$english=Get-First 70
 Assert-Editor ((Get-Labels 41) -contains 'Website' -and [Probe]::Text($h) -like '*new 1*') 'English'
 Assert-Editor ($english -like "* New`tCtrl+N") "the menus too ($english)"
 # Pick Portuguese in the menu. It shows at once, and the next start has it as well.
 Send-Command 742 600
 Assert-Editor ((Get-First 70) -like "* Novo`tCtrl+N") 'another language shows right away'
 Assert-Editor ((Get-Labels 41) -contains 'Fechar') 'also in messages'
 Assert-Editor ([IO.File]::ReadAllText($set) -match 'language=pt-BR') 'it is remembered'
 Send-Command 1;Assert-Editor ([Probe]::Text($h) -like '*novo 1*') "new tabs have a name in it ($([Probe]::Text($h)))"
 Stop-Editor;Start-It
 Assert-Editor ((Get-First 70) -like "* Novo`tCtrl+N") 'the next start has it'
 Stop-Editor;Start-It zh-CN
 Assert-Editor ((Get-First 70) -like "* 新建`tCtrl+N" -and (Get-Labels 41) -contains '关闭') 'Chinese'
 Send-Command 741 600;Assert-Editor ((Get-First 70) -eq $english) 'and back to English'
 Stop-Editor
 # A file in the folder, for a language that isn't built in. Texts it doesn't have stay English.
 [void][IO.Directory]::CreateDirectory($own)
 [IO.File]::WriteAllText("$own\test.po","msgid `"`"`nmsgstr `"`"`n`"Language: eo\n`"`n`"X-Name: Esperanto\n`"`n`nmsgid `"Website`"`nmsgstr `"Retejo`"`n")
 Start-It eo;$all=Get-Labels 41
 Assert-Editor ($all -contains 'Retejo' -and $all -contains 'Close') 'a file of your own'
 Stop-Editor;Remove-Item "$own\test.po";Start-It eo
 Assert-Editor ((Get-Labels 41) -contains 'Website') 'English without that file'
}finally{Stop-Editor}
