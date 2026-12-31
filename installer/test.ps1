# Tries setup.ps1 on made-up launchers in a folder of its own. Nothing real is read or changed.
param([string]$Kit, [string]$Only = '')
$ErrorActionPreference = 'Stop'
$root = Join-Path (Split-Path -Parent $PSScriptRoot) 'lf-play'
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$ps = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$good = 0; $bad = 0
function F([string]$path, [string]$text = 'x') { $p = "$script:t\$path"; [void][IO.Directory]::CreateDirectory((Split-Path $p)); [IO.File]::WriteAllText($p, $text) }
function T($name, [scriptblock]$make, [string]$more, [string[]]$want, [string[]]$files, [string[]]$gone = @(), $code = 0, [scriptblock]$meanwhile = $null, [string]$do = 'Install') {
    if ($Only -and $name -notlike $Only) { return }
    $script:t = "$root\$name"
    foreach ($d in 'local', 'roaming', 'user', 'pc', 'temp') { [void][IO.Directory]::CreateDirectory("$script:t\$d") }
    Copy-Item $Kit "$script:t\kit" -Recurse
    & $make
    $i = New-Object Diagnostics.ProcessStartInfo $ps
    $i.Arguments = "-NoProfile -ExecutionPolicy Bypass -Command `"& '$script:t\$(if ($name -eq 'inside_mods') { 'pc\t\mods' } else { 'kit' })\files\setup.ps1' -Do $do -SearchIn '$script:t\pc' -NoPause $more; exit `$LASTEXITCODE`""
    $i.UseShellExecute = $false; $i.RedirectStandardOutput = $true; $i.RedirectStandardError = $true; $i.CreateNoWindow = $true
    $i.EnvironmentVariables['LOCALAPPDATA'] = "$script:t\local"; $i.EnvironmentVariables['APPDATA'] = "$script:t\roaming"; $i.EnvironmentVariables['USERPROFILE'] = "$script:t\user"
    $i.EnvironmentVariables['TEMP'] = "$script:t\temp"; $i.EnvironmentVariables['TMP'] = "$script:t\temp"; $i.EnvironmentVariables['LF_DEBUG'] = '1'
    foreach ($v in 'VIPER_HOME', 'VICTORY_HOME', 'DARNER_HOME', 'LARP_MODS_DIR', 'LARP_NO_MODS') { $i.EnvironmentVariables.Remove($v) }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $p = [Diagnostics.Process]::Start($i)
    $err = $p.StandardError.ReadToEndAsync(); $outT = $p.StandardOutput.ReadToEndAsync()
    if ($meanwhile) { & $meanwhile }
    if (-not $p.WaitForExit(60000)) { $p.Kill() }
    $text = $outT.Result + $err.Result
    if ($script:game -and -not $script:game.HasExited) { $script:game.Kill(); $script:game.WaitForExit() }
    $wrong = @()
    if ($p.ExitCode -ne $code) { $wrong += "exit $($p.ExitCode)" }
    foreach ($w in $want) { if ($w.StartsWith('!')) { if ($text.Contains($w.Substring(1))) { $wrong += "unexpected <$($w.Substring(1))>" } } elseif (-not $text.Contains($w)) { $wrong += "missing <$w>" } }
    foreach ($f in $files) {
        $n, $like = $f -split '=', 2
        if (-not (Test-Path -LiteralPath "$script:t\$n")) { $wrong += "no file $n" }
        elseif ($like -and [IO.File]::ReadAllText("$script:t\$n") -ne [IO.File]::ReadAllText("$script:t\kit\$like")) { $wrong += "$n isn't $like" }
    }
    foreach ($f in $gone) { if (Test-Path -LiteralPath "$script:t\$f") { $wrong += "file $f" } }
    if ($wrong) { $script:bad++; "FAIL $name ($([int]$clock.Elapsed.TotalSeconds) s): $($wrong -join '; ')"; ($text -split "`r?`n" | ForEach-Object { "       $($_ -replace [regex]::Escape($script:t), '~')" }) }
    else { $script:good++; "ok   $name ($([int]$clock.Elapsed.TotalSeconds) s)"; if ($env:SHOW) { ($text -split "`r?`n" | ForEach-Object { "       $($_ -replace [regex]::Escape($script:t), '~')" }) } }
}
$a = 'LeonidaFashion.asi'
$mods = 'xx LARP_NO_MODS xx'
$head = "---- 2026-12-29 10:00:00  LeonidaFashion 0.9.6`r`n[   0.1] loaded from C:\x\$a`r`n[   0.1] by C:\x\vodka.exe`r`n"
function LogLine([string]$text) { $d = "$script:t\local\LeonidaFashion\mods"; [void][IO.Directory]::CreateDirectory($d); [IO.File]::AppendAllText("$d\viper-wardrobe-fashion-loader.log", $text) }
function Fake([string]$path, [int]$seconds) { $p = "$script:t\$path"; [void][IO.Directory]::CreateDirectory((Split-Path $p)); Copy-Item "$env:SystemRoot\System32\PING.EXE" $p -Force; $script:game = Start-Process $p -ArgumentList '-n', "$seconds", '127.0.0.1' -WindowStyle Hidden -PassThru }

T 'vodka' { F 'local\VODKA\vodka.exe'; F "local\VODKA\mods\WardrobeFashion.asi" 'old' } '-NoGame' @('OK       VODKA') @("local\VODKA\mods\$a=$a", 'local\VODKA\mods\WardrobeFashion.asi.old') @('local\VODKA\mods\WardrobeFashion.asi')
T 'vodka_update' { F 'local\VODKA\vodka.exe'; F "local\VODKA\mods\$a" 'old one' } '-NoGame' @('OK       VODKA') @("local\VODKA\mods\$a=$a", "local\VODKA\mods\$a.old")
T 'vodka_dir' { F 'local\VODKA\vodka.exe'; F "pc\my mods\$a" 'old'; F 'roaming\app.skuza.vodka\launcher-config.json' ('{"paths":{"modsDir":"' + ("$script:t\pc\my mods" -replace '\\', '\\') + '"}}') } '-NoGame' @('OK       VODKA') @("pc\my mods\$a=$a")
T 'lmb8_vise' { $m = 'pc\Games\larp-more-better-v0.8.2'; F "$m\larp-launcher.exe"; F "$m\bin\larp.exe" $mods; F "$m\bin\version.json" '{"version":"0.8.2"}'; F "$m\bin\vise_core.dll"; F "$m\bin\plugins\$a" 'old' } '-NoGame' @('OK       LARP More Better', '!VIper') @("pc\Games\larp-more-better-v0.8.2\mods\$a=$a", "pc\Games\larp-more-better-v0.8.2\bin\plugins\$a=$a")
T 'lmb8_viper' { $m = 'pc\LMB'; F "$m\larp-launcher.exe"; F "$m\bin\larp.exe" $mods; F "$m\lmb.toml"; F 'local\VIper\core\viper_core.dll'; F 'local\VIper\mods\viper_wardrobe_fashion.dll' 'older' } '-NoGame' @('OK       LARP More Better', '!VIper:') @("pc\LMB\mods\$a=$a", 'local\VIper\mods\viper_wardrobe_fashion.dll')
T 'lmb9_apart' { F 'pc\LMB\larp-launcher.exe'; F 'pc\LMB\tools\larp-convert.exe'; F 'pc\LMB\release-manifest.json' '{"version":"0.9.0"}'; F 'pc\GTA6\larp.exe'; F 'pc\GTA6\larp_runtime.dll' } '-NoGame' @('OK       LARP More Better') @("local\larp\mods\$a=$a", "pc\GTA6\mods\$a=$a")
T 'lmb9_together' { F 'pc\LMB\larp-launcher.exe'; F 'pc\LMB\tools\larp-convert.exe'; F 'pc\LMB\larp.exe'; F 'pc\LMB\larp_runtime.dll' } '-NoGame' @('OK       LARP More Better') @("pc\LMB\mods\$a=$a")
T 'larp_new' { F 'pc\LarpCity\bin\larp.exe' $mods } '-NoGame' @('OK       LARP') @("pc\LarpCity\mods\$a=$a")
T 'larp_old_vise' { F 'pc\CNF\bin\larp.exe' 'nothing'; F 'pc\CNF\bin\vise_core.dll' } '-NoGame' @('OK       LARP with VISE') @("pc\CNF\bin\plugins\$a=$a") @("pc\CNF\mods\$a")
T 'larp_old_viper' { F 'pc\CNF\bin\larp.exe' 'nothing'; F 'local\VIper\core\viper_core.dll' } '-NoGame' @('OK       VIper') @('local\VIper\mods\viper_wardrobe_fashion.dll=viper_wardrobe_fashion.dll')
T 'larp_old' { F 'pc\CNF\bin\larp.exe' 'nothing' } '-NoGame' @('is too old to load mods', "couldn't find your launcher") @() @("pc\CNF\mods\$a") 3
T 'turned_off' { F 'pc\Clancy\bin\clancy.exe'; F "pc\Clancy\mods\$a.disabled" 'old' } '-NoGame' @('OK       Clancy') @("pc\Clancy\mods\$a=$a", "pc\Clancy\mods\$a.old") @("pc\Clancy\mods\$a.disabled")
T 'old_dll' { F 'pc\d\darner.exe'; F 'pc\d\mods\viper_wardrobe_fashion.dll' '0.3.0' } '-NoGame' @('OK       darner') @("pc\d\mods\$a=$a", 'pc\d\mods\viper_wardrobe_fashion.dll.old') @('pc\d\mods\viper_wardrobe_fashion.dll')
T 'inside_mods' { F 'pc\t\tequila.exe'; [void][IO.Directory]::CreateDirectory("$script:t\pc\t\mods"); Copy-Item "$script:t\kit\*" "$script:t\pc\t\mods" -Recurse } '-NoGame' @('OK       Tequila') @("pc\t\mods\$a=$a", 'pc\t\mods\viper_wardrobe_fashion.dll=viper_wardrobe_fashion.dll') @("pc\t\mods\$a.old")
T 'nothing' { } '-NoGame' @("couldn't find your launcher") @() @() 3
T 'no_files' { F 'local\VODKA\vodka.exe'; Remove-Item "$script:t\kit\$a" } '-NoGame' @('Extract All') @() @("local\VODKA\mods\$a") 3
T 'brackets' { F 'pc\my [GTA] & stuff\Tequila\tequila.exe' } '-NoGame' @('OK       Tequila') @("pc\my [GTA] & stuff\Tequila\mods\$a=$a")
T 'given' { F 'user\deep\in here\darner.exe' } "-NoGame -Where '$root\given\user\deep\in here\ '" @('OK       darner') @("user\deep\in here\mods\$a=$a")
T 'given_only' { F 'user\v\vodka.exe'; F 'local\larp\mods\other.dll'; F 'local\victory\mods\WardrobeFashion.asi' 'old' } "-NoGame -Where '$root\given_only\user\v '" @('OK       VODKA', 'OK       VIctory') @("user\v\mods\$a=$a", "local\victory\mods\$a=$a") @("local\larp\mods\$a")
T 'stage' { F 'local\VODKA\vodka.exe'; F 'local\vodka.install-stage.ab12\vodka.exe'; F 'pc\vodka.install-stage.ab12\vodka.exe' } '-NoGame' @('OK       VODKA') @("local\VODKA\mods\$a=$a") @("pc\vodka.install-stage.ab12\mods\$a")
T 'shared' { F 'local\larp\mods\other.dll' } '-NoGame' @('OK       LARP') @("local\larp\mods\$a=$a")
T 'given_exe' { F 'user\deep\in here\vodka.exe' } "-NoGame -Where '$root\given_exe\user\deep\in here\vodka.exe '" @('OK       VODKA') @("user\deep\in here\mods\$a=$a")
T 'victory' { F 'pc\v\victory-nvidia.exe' } '-NoGame' @('OK       VIctory') @("local\victory\mods\$a=$a")
T 'used_before' { F "pc\unknown\mods\$a" 'old'; LogLine "---- 2026-12-29 10:00:00  LeonidaFashion 0.8.0`r`n[   0.1] loaded from $script:t\pc\unknown\mods\$a`r`n" } '-NoGame' @('OK       Used before') @("pc\unknown\mods\$a=$a")
T 'in_use' { F 'local\VODKA\vodka.exe'; F "local\VODKA\mods\$a" 'old'; $script:h = [IO.File]::Open("$script:t\local\VODKA\mods\$a", 'Open', 'Read', 'Read') } '-NoGame' @('still open') @() @() 3 { Start-Sleep 5; $script:h.Dispose() }
T 'runs' { Fake 'local\VODKA\vodka.exe' 1; $script:game.WaitForExit() } '-LoadSeconds 8' @('LAST STEP', 'I see the game', 'THE MOD IS RUNNING') @() @() 0 { Start-Sleep 7; Fake 'local\VODKA\vodka.exe' 9; Start-Sleep 3; LogLine $head; Start-Sleep 2; LogLine "[   5.2] running`r`n" }
T 'not_loaded' { Fake 'local\VODKA\vodka.exe' 1; $script:game.WaitForExit() } '-LoadSeconds 6' @('did not load the mod', 'virus scanner', 'I wrote a report') @('kit\Leonida Fashion report.txt') @() 3 { Start-Sleep 7; Fake 'local\VODKA\vodka.exe' 14 }
T 'wrong_game' { Fake 'local\VODKA\vodka.exe' 1; $script:game.WaitForExit() } '' @('needs version 1.0.2.1') @() @() 3 { Start-Sleep 7; Fake 'local\VODKA\vodka.exe' 6; LogLine ($head + "[   0.2] this is another version of the game (0x1) than the one`r`n[   0.2] the mod does not run`r`n") }
T 'older_runs' { Fake 'local\VODKA\vodka.exe' 1; $script:game.WaitForExit() } '' @('still loads version 0.6.1 from C:\y\') @() @() 3 { Start-Sleep 7; Fake 'local\VODKA\vodka.exe' 6; LogLine "---- 2026-12-29 10:00:00  LeonidaFashion 0.6.1`r`n[   0.1] loaded from C:\y\$a`r`n[   0.1] running`r`n" }
T 'other_launcher' { F 'local\VODKA\vodka.exe' } '-LoadSeconds 12' @('another launcher than the ones I found', 'OK       Tequila', 'THE MOD IS RUNNING') @("user\hidden\mods\$a=$a") @() 0 { Start-Sleep 6; Fake 'user\hidden\tequila.exe' 9; Start-Sleep 11; Fake 'user\hidden\tequila.exe' 6; LogLine ($head + "[   5.2] running, in front of what was there (x.dll)`r`n") }
T 'open_already' { F "local\VODKA\mods\$a"; Copy-Item "$script:t\kit\$a" "$script:t\local\VODKA\mods\$a"; Fake 'local\VODKA\vodka.exe' 14; LogLine ($head -replace '2026-12-29 10:00:00', (Get-Date -Format 'yyyy-MM-dd HH:mm:ss')); LogLine "[   5.2] running`r`n" } '' @('THE MOD IS RUNNING', '!LAST STEP') @() @() 0 $null 'Check'
T 'check_none' { F 'local\VODKA\vodka.exe' } '-NoGame' @('NOT YET  VODKA', 'The mod is in no launcher', 'I wrote a report') @('kit\Leonida Fashion report.txt') @("local\VODKA\mods\$a") 3 $null 'Check'
T 'check_two' { F 'local\VODKA\vodka.exe'; F 'pc\Clancy\bin\clancy.exe'; [void][IO.Directory]::CreateDirectory("$script:t\local\VODKA\mods"); Copy-Item "$script:t\kit\$a" "$script:t\local\VODKA\mods\$a"; F "local\LeonidaFashion\mods\viper-wardrobe-fashion.log" 'C:\Users\Some One\x' } '-NoGame' @('OK       VODKA', 'NOT YET  Clancy', 'if you play with one of the launchers in yellow') @('kit\Leonida Fashion report.txt') @("pc\Clancy\mods\$a") 0 $null 'Check'
T 'other_version' { F 'local\VODKA\vodka.exe'; F "local\VODKA\mods\$a" 'older' } '-NoGame' @('OLD      VODKA') @() @() 3 $null 'Check'
T 'update' { (Get-Content "$script:t\kit\files\setup.ps1" -Raw) -replace "Version = '[\d.]+'", "Version = '0.5.0'" | Set-Content "$script:t\kit\files\setup.ps1"; F 'local\VODKA\vodka.exe' } "-NoGame -Where '$root\update\local\VODKA'" @('Downloading version') @() @() $(if ($env:RELEASED) { 0 } else { 3 }) $null 'Update'
T 'newest' { } '' @('This is the newest version') @() @() 0 $null 'Update'

# The .bat files themselves, with a dragged folder: strange names, and a backslash at the end.
foreach ($c in @('bat', 'my & launcher (1)', ''), @('bat_slash', 'my launcher', '\'), @('bat_exe', 'my launcher', '\tequila.exe')) {
    if ($Only -and $c[0] -notlike $Only) { continue }
    $t = "$root\$($c[0]) (2) & co"
    foreach ($d in 'local', 'roaming', 'user', 'temp') { [void][IO.Directory]::CreateDirectory("$t\$d") }
    Copy-Item $Kit "$t\kit" -Recurse
    F "$($c[1])\tequila.exe"
    $i = New-Object Diagnostics.ProcessStartInfo "$env:SystemRoot\System32\cmd.exe"
    $i.Arguments = "/d /s /c `"`"$t\kit\Install.bat`" `"$t\$($c[1])$($c[2])`"`""
    $i.UseShellExecute = $false; $i.RedirectStandardOutput = $true; $i.RedirectStandardInput = $true; $i.CreateNoWindow = $true
    $i.EnvironmentVariables['LOCALAPPDATA'] = "$t\local"; $i.EnvironmentVariables['APPDATA'] = "$t\roaming"; $i.EnvironmentVariables['TEMP'] = "$t\temp"
    $p = [Diagnostics.Process]::Start($i); $outT = $p.StandardOutput.ReadToEndAsync()
    Start-Sleep 6; LogLine ($head + "[   5.2] running`r`n"); $p.StandardInput.WriteLine(''); $p.StandardInput.Close()
    if (-not $p.WaitForExit(20000)) { & taskkill.exe /T /F /PID $p.Id | Out-Null }
    $text = $outT.Result
    if ($p.ExitCode -eq 0 -and $text.Contains('THE MOD IS RUNNING') -and $text.Contains('OK       Tequila') -and (Test-Path -LiteralPath "$t\$($c[1])\mods\$a")) { $good++; "ok   $($c[0])" } else { $bad++; "FAIL $($c[0]) exit $($p.ExitCode)"; $text }
}
if (-not $Only -or 'bat_alone' -like $Only) {
    # Started from inside the zip: Windows takes out only that file.
    $t = "$root\alone"; [void][IO.Directory]::CreateDirectory($t); Copy-Item "$Kit\Install.bat" $t
    $text = ('' | & "$env:SystemRoot\System32\cmd.exe" /d /c "$t\Install.bat") -join "`n"
    if ($text.Contains('choose Extract All, and start Install.bat')) { $good++; 'ok   bat_alone' } else { $bad++; 'FAIL bat_alone'; $text }
}
"$good ok, $bad failed"
