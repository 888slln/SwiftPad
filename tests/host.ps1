# Windows keeps the language bar in ctfmon.exe, which a hidden desktop doesn't have.
# The first window there has to load it instead, at about 2 MiB. This window takes
# that role, so it doesn't end up in a random program that is being measured.
Add-Type -AssemblyName System.Windows.Forms
$form=[Windows.Forms.Form]@{Text='Language bar';ShowInTaskbar=$false}
$form.Controls.Add([Windows.Forms.TextBox]::new())
$form.Add_Shown({$form.Activate();[void]$form.Controls[0].Focus()})
[Windows.Forms.Application]::Run($form)
