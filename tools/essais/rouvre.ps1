param($Exe,$Dir,$Url='https://example.com/',$Extra='',$Rounds=12)
# Ferme bBrowser normalement et le rouvre aussitot ; compte le temps entre la fermeture et la nouvelle page.
Add-Type 'using System;using System.Runtime.InteropServices;public class W{[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);}'
New-Item -ItemType Directory -Force $Dir | Out-Null; [IO.File]::WriteAllText("$Dir\config.toml","restore_session = false`ntray_icon = false`nauto_update = false`nextra_browser_args = '$Extra'`n"); $env:BBROWSER_DATA=$Dir; $log="$Dir\bbrowser.log"
function Get-N($t){ if(Test-Path $log){ (Select-String $log -Pattern $t).Count }else{0} }
function Wait-N($t,$n,$s){ $e=(Get-Date).AddSeconds($s); while((Get-N $t) -le $n -and (Get-Date) -lt $e){ Start-Sleep -Milliseconds 40 } }
$page=@(); $left=@(); $old=$null; $closed=$null
for($i=0;$i -le $Rounds;$i++){ $n=Get-N 'page view created'; $p=Start-Process $Exe -ArgumentList $Url -PassThru; $null=$p.Handle; Wait-N 'page view created' $n 40
  if($closed){ $page+=[math]::Round(((Get-Date)-$closed).TotalSeconds,1); if($old.WaitForExit(25000)){ $left+=[math]::Round(($old.ExitTime-$closed).TotalSeconds,1) }else{ $left+=99 } }
  Start-Sleep -Milliseconds 1300; if($i -eq $Rounds){ taskkill /PID $p.Id /T /F | Out-Null; break }
  $x=Get-N 'bBrowser exited'; $p.Refresh(); [void][W]::PostMessage($p.MainWindowHandle,0x10,[IntPtr]::Zero,[IntPtr]::Zero); Wait-N 'bBrowser exited' $x 20; $closed=Get-Date; $old=$p }
$a=$page | Measure-Object -Average -Maximum; "{0} reouvertures : page en {1:n1} s en moyenne, pire {2:n1} s, {3} au-dela de 3 s | {4} | ancien bBrowser parti apres (s) {5}" -f $page.Count,$a.Average,$a.Maximum,@($page | Where-Object { $_ -ge 3 }).Count,($page -join ' '),($left -join ' ')
