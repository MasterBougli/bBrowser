param($Exe,$Dir,$How,$Rounds)
# Demarre, arrete (normal = fermeture de la fenetre, force = taskkill), redemarre aussitot ; compte les pages non creees.
Add-Type 'using System;using System.Runtime.InteropServices;public class W{[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);}'
New-Item -ItemType Directory -Force $Dir | Out-Null; [IO.File]::WriteAllText("$Dir\config.toml","restore_session = false`ntray_icon = false`nauto_update = false`n"); $env:BBROWSER_DATA=$Dir; $log="$Dir\bbrowser.log"
function Get-N($t){ if(Test-Path $log){ (Select-String $log -Pattern $t).Count }else{0} }
$delays=@()
for($i=0;$i -lt $Rounds;$i++){ $n=Get-N 'page view created'; $p=Start-Process $Exe -ArgumentList 'https://example.com/' -PassThru; $null=$p.Handle; $t=Get-Date
  while((Get-N 'page view created') -le $n -and ((Get-Date)-$t).TotalSeconds -lt 60){ Start-Sleep -Milliseconds 100 }; $delays+=[int]((Get-Date)-$t).TotalMilliseconds; Start-Sleep -Milliseconds 900
  if($How -eq 'force' -or $i -eq $Rounds-1){ taskkill /PID $p.Id /T /F | Out-Null } else { $p.Refresh(); [void][W]::PostMessage($p.MainWindowHandle,0x10,[IntPtr]::Zero,[IntPtr]::Zero); if(-not $p.WaitForExit(8000)){ 'fermeture trop longue'; taskkill /PID $p.Id /T /F | Out-Null } } }
"$How : $Rounds demarrages, pages creees $(Get-N 'page view created'), moteur occupe $(Get-N 'still holds the profile') fois, attente ms $($delays -join ' ')"
