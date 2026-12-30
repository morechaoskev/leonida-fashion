# Leonida Fashion: finds your GTA VI launcher, puts the mod into its mods folder and checks that the game runs it.
# Install.bat, Check.bat and Update.bat start this. It changes nothing but the mod's own files.
param(
    [ValidateSet('Install', 'Check', 'Update')][string]$Do = 'Install',
    [string]$Where = '',       # a launcher, or its folder, dragged onto Install.bat
    [string[]]$SearchIn = @(), # look only in these folders
    [int]$SearchSeconds = 25,  # how long to look through the drives
    [int]$WaitMinutes = 20,    # how long to wait for the game
    [int]$LoadSeconds = 120,   # how long the game may take to load the mod
    [switch]$NoGame,           # don't wait for the game
    [switch]$NoPause
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Version = '0.9.0'
$Repo = 'morechaoskev/leonida-fashion'
$Page = "https://github.com/$Repo"
$Asi = 'LeonidaFashion.asi'
$OldAsi = 'WardrobeFashion.asi'         # its name up to version 0.5
$Dll = 'viper_wardrobe_fashion.dll'     # the same mod for VIper
$Here = Split-Path -Parent $PSScriptRoot
$Local = $env:LOCALAPPDATA
$Roaming = $env:APPDATA
$Log = "$Local\LeonidaFashion\mods\viper-wardrobe-fashion-loader.log"
$ModLog = "$Local\LeonidaFashion\mods\viper-wardrobe-fashion.log"
$Works = 'THE MOD IS RUNNING. Press F3 in the game to open it.'

# ---- text ------------------------------------------------------------------------------------------------------------

$script:Said = New-Object System.Collections.Generic.List[string]
function Say([string]$text = '', [string]$color = 'Gray') {
    $script:Said.Add($text)
    Write-Host $text -ForegroundColor $color
}
function Good([string]$text) { Say $text 'Green' }
function Bad([string]$text) { Say $text 'Red' }
function Note([string]$text) { Say $text 'Yellow' }

# ---- files -----------------------------------------------------------------------------------------------------------

function Is-File([string]$path) { $path -and [IO.File]::Exists($path) }
function Is-Folder([string]$path) { $path -and [IO.Directory]::Exists($path) }
function Up([string]$path) { if ($path) { [IO.Path]::GetDirectoryName($path) } }
function Leaf([string]$path) { if ($path) { [IO.Path]::GetFileName($path.TrimEnd('\')) } }
function Inside([string]$path, [string]$of) { $path -eq $of -or $path.StartsWith("$($of.TrimEnd('\'))\", [StringComparison]::OrdinalIgnoreCase) }

function Hash([string]$path) {
    try {
        $in = [IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete')
        try { [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($in)) -replace '-' } finally { $in.Dispose() }
    } catch { '' }
}
function Same([string]$a, [string]$b) { (Is-File $a) -and (Is-File $b) -and (Hash $a) -eq (Hash $b) }

# Whether a program holds the file, as the game does while it runs.
function In-Use([string]$path) {
    if (-not (Is-File $path)) { return $false }
    try { [IO.File]::Open($path, 'Open', 'ReadWrite', 'None').Dispose(); $false }
    catch [UnauthorizedAccessException] { $false }
    catch { $true }
}

# The game may be writing to the file at the same time.
function Read-From([string]$path, [long]$at = 0) {
    try {
        $in = [IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            if ($at -gt $in.Length) { $at = 0 }
            [void]$in.Seek($at, 'Begin')
            (New-Object IO.StreamReader($in, [Text.Encoding]::UTF8)).ReadToEnd()
        } finally { $in.Dispose() }
    } catch { '' }
}
function Size([string]$path) {
    try { $in = [IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete'); try { $in.Length } finally { $in.Dispose() } } catch { 0 }
}

# ---- launchers -------------------------------------------------------------------------------------------------------

# The programs that run the game. Every one of these loads mods from a "mods" folder, except the first larps.
$Programs = @{
    'vodka.exe' = 'VODKA'; 'vodka-launcher.exe' = 'VODKA'
    'vodka-continued.exe' = 'Vodka Continued'; 'vodka-native.exe' = 'Vodka Continued'
    'tequila.exe' = 'Tequila'
    'larp-launcher.exe' = 'LARP'; 'larp.exe' = 'LARP'; 'larp-znver5.exe' = 'LARP'; 'larp-nerr.exe' = 'Nerr'
    'clancy.exe' = 'Clancy'; 'clancy launcher.exe' = 'Clancy'; 'jaxe.exe' = 'jaxe'
    'darner.exe' = 'darner'; 'minixs.exe' = 'MiniXS'; 'kovak.exe' = 'Kovak'
    'victory.exe' = 'VIctory'; 'victory-nvidia.exe' = 'VIctory'; 'victory-amd.exe' = 'VIctory'; 'victory-intel.exe' = 'VIctory'
}
# The folder these read wherever they are themselves.
$Shared = @{
    'LARP' = "$Local\larp\mods"; 'LARP More Better' = "$Local\larp\mods"; 'Nerr' = "$Local\larp\mods"
    'Clancy' = "$Local\clancy\mods"; 'jaxe' = "$Local\jaxe\mods"; 'MiniXS' = "$Local\minixs\mods"; 'Kovak' = "$Roaming\app.kovak\mods"
    'darner' = $(if ($env:DARNER_HOME) { "$env:DARNER_HOME\mods" } else { "$Local\darner\mods" })
    'VIctory' = $(if ($env:VICTORY_HOME) { "$env:VICTORY_HOME\mods" } else { "$Local\victory\mods" })
}

$script:Found = [ordered]@{} # main folder -> launcher
$script:Vise = @()           # folders with VISE in them
$script:Given = $false       # the player showed me the launcher

# One launcher, named by a program in its folder.
function Add-Program([string]$exe) {
    $name = $Programs["$(Leaf $exe)"]
    # VODKA's own setup can leave a half-made copy behind.
    if (-not $name -or -not (Is-File $exe) -or $exe -like '*.install-stage.*') { return }
    $dir = Up $exe
    if (-not $dir) { return }
    # The program can be in a folder of the launcher.
    $main = $dir
    $in = if ($name -eq 'Vodka Continued') { 'native' } elseif ('LARP', 'Nerr', 'Clancy', 'jaxe', 'darner' -contains $name) { 'bin' } else { '' }
    if ($in -and (Leaf $dir) -eq $in -and (Up $dir)) { $main = Up $dir }
    if ($name -eq 'LARP') {
        if ((Up $dir) -and (Is-File "$(Up $dir)\larp-launcher.exe")) { $main = Up $dir }
        $better = (Is-File "$main\tools\larp-convert.exe") -or (Is-File "$dir\larp_runtime.dll") -or (Is-File "$main\lmb.toml") -or $main -match 'more[-_ ]?better'
        if ($better) { $name = 'LARP More Better' }
    }
    $key = $main.ToLower()
    if ($script:Found.Contains($key)) {
        $l = $script:Found[$key]
        if ($l.Exe -like '*launcher*') { $l.Exe = $exe }
        if ($name -eq 'LARP More Better') { $l.Name = $name }
        return
    }
    $mods = "$main\mods"
    if ('VIctory', 'Kovak', 'MiniXS' -contains $name -and -not (Is-Folder $mods)) { $mods = $Shared[$name] }
    # Version 0.9 makes its larp.exe where you tell it to, which can be somewhere else.
    if ($name -eq 'LARP More Better' -and -not (Is-File "$main\larp.exe") -and -not (Is-Folder "$main\bin")) { $mods = $Shared[$name] }
    $script:Found[$key] = [pscustomobject]@{ Name = $name; Main = $main; Exe = $exe; Mods = $mods; Loads = (Loads-Mods $name $main $exe) }
}

# The first larps load no mods. They are named like those that do, so this looks into the program for the word.
function Loads-Mods([string]$name, [string]$main, [string]$exe) {
    if ($name -ne 'LARP' -or (Is-File "$main\larp-launcher.exe")) { return $true }
    try {
        $in = [IO.File]::Open($exe, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            $one = [Text.Encoding]::GetEncoding(28591)
            $part = New-Object byte[] 4194304
            $before = ''
            while (($n = $in.Read($part, 0, $part.Length)) -gt 0) {
                $text = $before + $one.GetString($part, 0, $n)
                if ($text.IndexOf('LARP_NO_MODS', [StringComparison]::Ordinal) -ge 0) { return $true }
                $before = $text.Substring([Math]::Max(0, $text.Length - 16))
            }
        } finally { $in.Dispose() }
        $false
    } catch { $true }
}

# Every launcher in one folder.
function Add-Folder([string]$dir) {
    try { $files = [IO.Directory]::GetFiles($dir, '*.exe') } catch { return }
    foreach ($f in $files) { if ($Programs.ContainsKey([IO.Path]::GetFileName($f))) { Add-Program $f } }
    if ([IO.File]::Exists("$dir\vise_core.dll") -and $script:Vise -notcontains $dir) { $script:Vise += $dir }
}

function Add-Around([string]$dir) {
    if (-not (Is-Folder $dir)) { return }
    $dir = $dir.TrimEnd('\')
    foreach ($d in $dir, "$dir\bin", "$dir\native") { if (Is-Folder $d) { Add-Folder $d } }
}

# What runs right now shows best where the launcher is.
function Get-Running([switch]$Game) {
    $names = $Programs.Keys | ForEach-Object { $_ -replace '\.exe$' }
    foreach ($p in @(Get-Process -Name $names -ErrorAction SilentlyContinue)) {
        if ($Game -and $p.ProcessName -like '*launcher*') { continue }
        $path = try { $p.Path } catch { '' }
        $since = try { $p.StartTime } catch { [datetime]::MinValue }
        [pscustomobject]@{ Path = "$path"; Id = $p.Id; Since = $since }
    }
}

# Where shortcuts on the desktop, in the start menu and in the taskbar lead.
function Get-Shortcuts {
    $dirs = @('Desktop', 'CommonDesktopDirectory', 'Programs', 'CommonPrograms' | ForEach-Object { [Environment]::GetFolderPath($_) })
    $dirs += "$Roaming\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
    try { $shell = New-Object -ComObject WScript.Shell } catch { return }
    foreach ($d in $dirs | Where-Object { Is-Folder $_ } | Select-Object -Unique) {
        foreach ($l in @(Get-ChildItem -LiteralPath $d -Filter *.lnk -Recurse -Depth 2 -ErrorAction SilentlyContinue | Select-Object -First 400)) {
            try { $s = $shell.CreateShortcut($l.FullName); $s.TargetPath; $s.WorkingDirectory } catch { }
        }
    }
}

# Looks through the drives, the likely places first, for a limited time.
function Search-Drives {
    $todo = New-Object 'System.Collections.Generic.Queue[object]'
    if ($SearchIn) { foreach ($s in $SearchIn) { $todo.Enqueue(@($s, 6)) } }
    else {
        foreach ($s in [Environment]::GetFolderPath('Desktop'), "$env:USERPROFILE\Downloads", [Environment]::GetFolderPath('MyDocuments'), $env:USERPROFILE) { $todo.Enqueue(@($s, 6)) }
        foreach ($s in $Local, "$Local\Programs", $Roaming) { $todo.Enqueue(@($s, 3)) }
        foreach ($d in [IO.DriveInfo]::GetDrives()) { if ($d.DriveType -eq 'Fixed' -and $d.IsReady) { $todo.Enqueue(@($d.RootDirectory.FullName, 6)) } }
    }
    $never = 'appdata', '$recycle.bin', 'system volume information', 'windowsapps', 'node_modules', '.git', '.cargo', '.rustup', '.vscode', 'packages', 'temp'
    $atTop = 'windows', 'programdata', 'recovery', 'perflogs', 'msocache', '$windows.~bt', '$windows.~ws', 'windows.old'
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($todo.Count -and $clock.Elapsed.TotalSeconds -lt $SearchSeconds) {
        $dir, $left = $todo.Dequeue()
        if (-not $dir -or -not [IO.Directory]::Exists($dir) -or -not $seen.Add($dir)) { continue }
        Add-Folder $dir
        if ($left -le 0) { continue }
        $top = $dir.Length -le 3
        try {
            foreach ($sub in [IO.Directory]::EnumerateDirectories($dir)) {
                $name = [IO.Path]::GetFileName($sub)
                if ($never -contains $name -or ($top -and $atTop -contains $name)) { continue }
                # A link to another place. OneDrive marks its own folders the same way.
                if (([IO.File]::GetAttributes($sub) -band [IO.FileAttributes]::ReparsePoint) -and $sub -notlike '*OneDrive*') { continue }
                $todo.Enqueue(@($sub, ($left - 1)))
            }
        } catch { }
    }
}

# A folder or program the player gave.
function Add-Given([string]$given) {
    $w = $given.Trim().Trim('"').TrimEnd('\')
    if (Is-File $w) { Add-Program $w; $w = Up $w }
    if ('mods', 'plugins', 'bin' -contains (Leaf $w)) { $w = Up $w }
    Add-Around $w
    if (-not $script:Found.Count -and -not $script:Vise) { foreach ($d in @(try { [IO.Directory]::GetDirectories($w) } catch { })) { Add-Around $d } }
    $w
}

function Find-Launchers {
    if ($Where.Trim()) {
        $w = Add-Given $Where
        if ($script:Found.Count -or $script:Vise) { $script:Given = $true; return }
        Note "There is no launcher I know in $w, so I look for it myself."
    }
    if (-not $SearchIn) {
        foreach ($p in Get-Running) { if ($p.Path) { Add-Program $p.Path; Add-Around (Up $p.Path) } }
        foreach ($t in Get-Shortcuts) { if (Is-File $t) { Add-Program $t; Add-Around (Up $t) } else { Add-Around $t } }
    }
    # The zip may have been extracted into the launcher's folder.
    $d = $Here
    for ($i = 0; $i -lt 3 -and $d; $i++) { Add-Around $d; $d = Up $d }
    foreach ($n in 'VODKA', 'larp-more-better', 'larp', 'CNF-Larp-Community', 'CNF-Larp-AMD', 'CNF-Larp', 'gimzzylarp', 'clancy', 'jaxe', 'darner', 'minixs', 'victory',
        'Tequila', 'Programs\Tequila', 'Programs\VODKA', 'AmericasLauncher\sources\vodka\target\release') { Add-Around "$Local\$n" }
    try {
        $c = [IO.File]::ReadAllText("$Local\AmericasLauncher\config.json") | ConvertFrom-Json
        foreach ($r in $c.VodkaInstallDir, $c.CustomRunnersDir) { if ($r) { Add-Around $r; Add-Around "$r\sources\vodka\target\release" } }
    } catch { }
    Say "Looking for your launcher (up to $SearchSeconds seconds)..."
    Search-Drives
}

# ---- places ----------------------------------------------------------------------------------------------------------

# Every folder this launcher reads: a copy of the mod there counts too, and an old one could win.
function Get-Folders($l) {
    $all = @($l.Mods, "$($l.Main)\mods", "$($l.Main)\bin\mods")
    if ($l.Name -like 'LARP*' -and (Up $l.Main)) { $all += "$(Up $l.Main)\mods" }
    if ($Shared[$l.Name]) { $all += $Shared[$l.Name] }
    if ($l.Name -like 'Vodka*') {
        try { $all += ([IO.File]::ReadAllText("$Roaming\app.skuza.vodka\launcher-config.json") | ConvertFrom-Json).paths.modsDir } catch { }
    }
    if ($env:LARP_MODS_DIR) { $all += $env:LARP_MODS_DIR }
    foreach ($v in $script:Vise) { if (Inside $v $l.Main) { $all += "$v\plugins" } }
    $seen = @{}
    foreach ($f in $all) { if ($f -and -not $seen["$f"]) { $seen["$f"] = 1; "$f" } }
}

function Has-Mod([string]$dir) {
    foreach ($f in $Asi, $OldAsi, "$Asi.disabled", "$Asi.off", $Dll) { if (Is-File "$dir\$f") { return $true } }
    $false
}

# Where the mod was loaded from, as it wrote itself.
function Get-Loaded([string]$text) {
    foreach ($m in [regex]::Matches($text, '(?m)\] loaded from (.+?)\s*$')) { $m.Groups[1].Value }
}

function Get-Viper {
    $h = if ($env:VIPER_HOME) { $env:VIPER_HOME } else { "$Local\VIper" }
    if (Is-File "$h\core\viper_core.dll") { $h }
}

# One place for each launcher, and every place that has the mod already.
function Get-Places {
    $places = [ordered]@{}
    $add = {
        param($name, $dir, $file)
        $to = "$dir\$file"
        if (-not $places.Contains($to.ToLower())) { $places[$to.ToLower()] = [pscustomobject]@{ Name = $name; Dir = $dir; To = $to; File = $file } }
    }
    $no = @()
    foreach ($l in $script:Found.Values) {
        $have = @(Get-Folders $l | Where-Object { Has-Mod $_ })
        foreach ($d in $have) { & $add $l.Name $d $Asi }
        if ($l.Loads) {
            # A copy that only VISE reads isn't enough where VISE itself isn't loaded.
            if (-not @($have | Where-Object { (Leaf $_) -ne 'plugins' })) { & $add $l.Name $l.Mods $Asi }
        } elseif (-not $have) {
            $v = @($script:Vise | Where-Object { Inside $_ $l.Main })
            if ($v) { & $add "$($l.Name) with VISE" "$($v[0])\plugins" $Asi } else { $no += $l }
        }
    }
    # Folders launchers read that are there without the launcher having turned up.
    foreach ($s in @('VODKA', "$Local\VODKA\mods"), @('LARP', "$Local\larp\mods"), @('VIctory', $Shared['VIctory']), @('darner', $Shared['darner']),
        @('Vodka-RDNA', "$Roaming\app.vglalala.vodka-rdna\mods"), @('Kovak', $Shared['Kovak']), @('ReVIctory', "$Local\revictory\mods")) {
        $known = @($script:Found.Values | Where-Object { $_.Name -like "$($s[0])*" }).Count
        if ((Is-Folder $s[1]) -and ((-not $known -and -not $script:Given) -or (Has-Mod $s[1]))) { & $add $s[0] $s[1] $Asi }
    }
    # Where the game took it from before.
    foreach ($f in @(Get-Loaded (Read-From $Log) | Select-Object -Unique)) {
        if ((Leaf $f) -eq $Asi -and (Is-File $f)) { & $add 'Used before' (Up $f) $Asi }
    }
    # VISE beside a program I don't know.
    if (-not $places.Count) { foreach ($v in $script:Vise) { & $add 'VISE' "$v\plugins" $Asi } }
    # VIper gets its own file where nothing else can start the mod. Beside the other file it isn't needed.
    $viper = Get-Viper
    if ($viper -and ($no -or -not $places.Count)) { & $add 'VIper' "$viper\mods" $Dll; $no = @() }
    foreach ($l in $no) { Note "The LARP in $($l.Main) is too old to load mods. Get a newer one, such as LARP More Better, then run this again." }
    @($places.Values)
}

# ---- installing ------------------------------------------------------------------------------------------------------

function Put-Mod($place) {
    $from = "$Here\$($place.File)"
    $to = $place.To
    $tries = 0
    while (-not (Same $from $to)) {
        if (In-Use $to) {
            Note "The game is still open and uses the mod in $($place.Dir)."
            if ($NoPause) { throw 'Close the game and run this again.' }
            if (++$tries -gt 20) { throw 'Close the game and run this again.' }
            [void](Read-Host 'Close the game and its launcher, then press Enter')
            continue
        }
        try {
            [void][IO.Directory]::CreateDirectory($place.Dir)
            if (Is-File $to) { Copy-Item -LiteralPath $to -Destination "$to.old" -Force }
            Copy-Item -LiteralPath $from -Destination $to -Force
        } catch [UnauthorizedAccessException] {
            throw "Windows doesn't let me write to $($place.Dir). Right-click Install.bat and choose Run as administrator."
        }
        break
    }
    Unblock-File -LiteralPath $to -ErrorAction SilentlyContinue
    if ($place.File -ne $Asi) { return }
    # A launcher switches a mod off by giving its file another ending. Old versions must not run beside the new one.
    foreach ($o in "$Asi.disabled", "$Asi.off", $OldAsi, $Dll) {
        $o = "$($place.Dir)\$o"
        if (Same $o "$Here\$Dll") { continue } # the zip was extracted right here
        if (Is-File $o) { try { Move-Item -LiteralPath $o -Destination "$($o -replace '\.(disabled|off)$').old" -Force } catch { Note "Delete this old file yourself: $o" } }
    }
}

# Reads every copy again after a moment: virus scanners take files away without a word.
function Test-Places($places) {
    $fine = 0
    foreach ($p in $places) {
        $from = "$Here\$($p.File)"
        if (-not (Is-File $p.To)) {
            if ($Do -eq 'Install') { Bad "  MISSING  $($p.Name): $($p.To)" } else { Note "  NOT YET  $($p.Name): $($p.Dir)" }
        }
        elseif (-not (Is-File $from)) { Good "  THERE    $($p.Name): $($p.To)"; $fine++ }
        elseif (Same $from $p.To) { Good "  OK       $($p.Name): $($p.To)"; $fine++ }
        else { Note "  OLD      $($p.Name): $($p.To) is another version" }
    }
    $fine
}

# ---- the game --------------------------------------------------------------------------------------------------------

# What the mod wrote about its last start: 'runs', 'no', 'waits', 'old', or nothing.
function Read-Start([string]$text) {
    $i = $text.LastIndexOf('---- ')
    if ($i -lt 0) { return }
    $last = $text.Substring($i)
    $is = if ($last -match '^---- \S+ \S+\s+\S+ (\d+\.\d+\.\d+)') { $Matches[1] } else { $Version }
    if ($last -match 'VIper has this mod itself') { return 'runs', 'VIper runs it.' }
    if ($last -match 'is an older version of this mod and runs already') { return 'no', "The old $OldAsi runs. Delete that file." }
    if ($is -ne $Version) { return 'old', "The game still loads version $is from $(@(Get-Loaded $last)[0])" }
    if ($last -match '(?m)\] running(,|\s*$)') { return 'runs', '' }
    if ($last -match 'another version of the game') { return 'no', 'Your game is another version. The mod needs version 1.0.2.1.' }
    if ($last -match "code isn't what it should be|something unknown is in place|hook doesn't fit|couldn't be hooked") {
        return 'no', 'Another mod, or your version of the launcher, changed the part of the game the mod needs.'
    }
    if ($last -match "didn't show up|does not run") { return 'no', 'It was loaded, but it found no game to run in.' }
    'waits', ''
}

function Show-Hints([string]$path) {
    $l = @($script:Found.Values | Where-Object { $path -and (Inside $path $_.Main) })[0]
    Note 'Try this:'
    if ($env:LARP_NO_MODS -eq '1') { Note '  - Windows has the setting LARP_NO_MODS=1, which turns all mods off. Remove it from the environment variables.' }
    if ($l -and (Is-File "$($l.Main)\mods\all-off.txt")) { Note "  - $($l.Main)\mods\all-off.txt turns all mods off. Delete it." }
    if (-not $l -or $l.Name -like 'LARP*') {
        Note '  - LARP: start with the normal Play button. A clean launch and safe mode have no mods.'
        Note '  - LARP: after a crash the next start can be in safe mode. Close the game normally and start it again.'
    }
    if (-not $l -or $l.Name -eq 'Nerr' -or $l.Name -eq 'LARP') { Note '  - Nerr and GIMZZY: turn the mod on in the Mods page of the launcher.' }
    if (-not $l -or $l.Name -like 'Vodka*') { Note '  - VODKA: switch Native mods on in the Mods tab of its launcher.' }
    if (Is-Folder "$Local\revictory") { Note '  - ReVIctory: set VICTORY_MODS=1 under Launch Overrides in its launcher.' }
    Note "  - Look whether your virus scanner took $Asi away, and allow it there."
}

# Waits until the game says that the mod runs.
function Wait-Game {
    $viperLog = "$(Get-Viper)\mods\viper-wardrobe-fashion.log"
    $viperWas = Read-From $viperLog
    $at = Size $Log
    $open = @(Get-Running -Game)
    Say
    if ($open) {
        # The game is open already. Its last start tells whether it has the mod.
        $all = Read-From $Log
        $when = [datetime]::MinValue
        if ($all -match '(?s).*---- (\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)') { $when = [datetime]::ParseExact($Matches[1], 'yyyy-MM-dd HH:mm:ss', [Globalization.CultureInfo]::InvariantCulture) }
        $since = ($open | Sort-Object Since | Select-Object -First 1).Since
        if ($when -ge $since.AddSeconds(-5)) {
            $state, $why = Read-Start $all
            if ($state -eq 'runs') { Good "$Works $why".TrimEnd(); return $true }
            if ($state -eq 'no') { Bad "The game loaded the mod, but it can't run. $why"; return $false }
        }
        Note 'The game is open, but it started without the new mod. Close it first.'
    }
    Say "$(if ($Do -eq 'Install') { 'LAST STEP: start' } else { 'Start' }) your game now, the way you always do. Leave this window open." 'Cyan'
    Say 'It tells you here whether the mod runs. (If you want to skip this, just close the window.)'
    $skip = @($open | ForEach-Object { $_.Id })
    $end = (Get-Date).AddMinutes($WaitMinutes)
    $first = $null
    $waits = $false
    $added = $false
    while ((Get-Date) -lt $end) {
        Start-Sleep -Milliseconds 700
        $state, $why = Read-Start (Read-From $Log $at)
        if (-not $state) {
            $v = Read-From $viperLog
            if ($v -ne $viperWas -and $v -match 'running viper-wardrobe-fashion') { $state = 'runs'; $why = 'VIper runs it.' }
        }
        if ($state -eq 'runs') { Say; Good "$Works $why".TrimEnd(); return $true }
        if ($state -eq 'no') { Say; Bad "The game loaded the mod, but it can't run. $why"; return $false }
        if ($state -eq 'old') {
            Say
            Bad "$why"
            Note $(if ($Do -eq 'Install') { 'Close the game and start Install.bat again. It knows that folder now.' } else { 'Close the game and start Install.bat. It knows that folder now.' })
            return $false
        }
        if ($state -eq 'waits') {
            if (-not $waits) { $waits = $true; Say 'Your launcher loaded the mod. Waiting for the game itself...' }
            continue
        }
        $p = @(Get-Running -Game | Where-Object { $skip -notcontains $_.Id })[0]
        if (-not $p) { $first = $null; continue }
        if (-not $first) { $first = Get-Date; Say "I see the game$(if ($p.Path) { ": $($p.Path)" } else { '.' })" }
        $seconds = ((Get-Date) - $first).TotalSeconds
        if ($seconds -gt ($LoadSeconds / 4) -and $p.Path -and -not $added -and -not @($script:Found.Values | Where-Object { Inside $p.Path $_.Main })) {
            # Another launcher than the ones I found.
            $added = $true
            Add-Program $p.Path
            $new = @(Get-Places | Where-Object { -not (Is-File $_.To) })
            if ($new -and $Do -ne 'Install') { Say; Bad 'The mod is not in the folder of this launcher. Start Install.bat while the game is open.'; return $false }
            if ($new) {
                Say
                Note 'This is another launcher than the ones I found. I add the mod there:'
                foreach ($n in $new) { Put-Mod $n }
                [void](Test-Places $new)
                Note 'Now close the game and start it again.'
                $skip += $p.Id
                $first = $null
                continue
            }
        }
        if ($seconds -gt $LoadSeconds) {
            Say
            Bad 'The game is running, but it did not load the mod.'
            Show-Hints $p.Path
            return $false
        }
    }
    Say
    Note 'No game started, so I stop waiting. Start Check.bat any time to look again.'
    $null
}

# ---- report ----------------------------------------------------------------------------------------------------------

function Write-Report($places) {
    $r = New-Object System.Collections.Generic.List[string]
    $r.Add("Leonida Fashion $Version report, $(Get-Date -Format 'yyyy-MM-dd HH:mm')")
    $r.Add("Windows $([Environment]::OSVersion.Version)")
    $r.Add(''); $r.Add('LAUNCHERS')
    foreach ($l in $script:Found.Values) {
        $v = ''
        foreach ($j in "$($l.Main)\release-manifest.json", "$($l.Main)\bin\version.json") {
            if (-not $v -and (Is-File $j)) { try { $v = ([IO.File]::ReadAllText($j) | ConvertFrom-Json).version } catch { } }
        }
        $f = Get-Item -LiteralPath $l.Exe
        if (-not $v) { $v = $f.VersionInfo.FileVersion }
        $r.Add("$($l.Name) $v  $($l.Exe)  ($($f.LastWriteTime.ToString('yyyy-MM-dd')))$(if (-not $l.Loads) { '  loads no mods' })")
        foreach ($d in Get-Folders $l) {
            if (-not (Is-Folder $d)) { continue }
            $n = @(Get-ChildItem -LiteralPath $d -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '\.(asi|dll|disabled|off)$|^all-off' } | ForEach-Object { $_.Name })
            $r.Add("   $d : $(if ($n) { $n -join ', ' } else { 'empty' })")
        }
    }
    if (-not $script:Found.Count) { $r.Add('none found') }
    foreach ($v in $script:Vise) {
        $r.Add("VISE in $v")
        if ((Leaf $v) -eq 'bin' -and (Is-File "$(Up $v)\larp.exe")) { $r.Add('   The game is in the folder above, so nothing loads VISE there. The mod does not need it.') }
    }
    if ($viper = Get-Viper) { $r.Add("VIper in $viper : $(@(Get-ChildItem -LiteralPath "$viper\mods" -Filter *.dll -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ', ')") }
    $r.Add(''); $r.Add('THIS WINDOW'); $r.AddRange($script:Said)
    foreach ($f in @('THE LAST STARTS OF THE MOD', $Log), @('THE MOD', $ModLog)) {
        $r.Add(''); $r.Add($f[0])
        if (Is-File $f[1]) { foreach ($t in @((Read-From $f[1]) -split "\r?\n" | Select-Object -Last 45)) { $r.Add($t) } } else { $r.Add('It never started.') }
    }
    # Nobody has to see the name of the player.
    $text = ($r -join "`r`n") -replace [regex]::Escape($env:USERPROFILE), '%USERPROFILE%' -replace '(?i)(\\Users\\)(?!Public\\)[^\\\r\n"]+', '$1...'
    foreach ($d in $Here, [Environment]::GetFolderPath('Desktop'), $env:TEMP) {
        $to = "$d\Leonida Fashion report.txt"
        try { [IO.File]::WriteAllText($to, $text, (New-Object Text.UTF8Encoding($true))); return $to } catch { }
    }
}

# ---- updating --------------------------------------------------------------------------------------------------------

# Downloads the newest version and gives its setup, or nothing if this one is the newest.
function Get-Update {
    Say 'Looking for the newest version...'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    try { $new = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$Repo/releases/latest" }
    catch { throw "I can't reach GitHub right now. Try again later, or look here: $Page/releases" }
    $tag = $new.tag_name -replace '^v'
    if ([version]$tag -le [version]$Version) { Good "This is the newest version ($Version)."; return }
    $zip = @($new.assets | Where-Object { $_.name -like 'leonida-fashion-*.zip' })[0]
    if (-not $zip) { throw "Version $tag has no download yet. Look at $Page/releases" }
    $dir = "$([IO.Path]::GetTempPath().TrimEnd('\'))\leonida-fashion-$tag"
    if (Is-Folder $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    [void][IO.Directory]::CreateDirectory($dir)
    Say "Downloading version $tag..."
    Invoke-WebRequest -UseBasicParsing $zip.browser_download_url -OutFile "$dir\new.zip"
    if ($zip.digest -and $zip.digest -ne "sha256:$((Hash "$dir\new.zip").ToLower())") { throw 'The download is damaged. Nothing was changed. Run this again.' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::ExtractToDirectory("$dir\new.zip", "$dir\new")
    if (-not (Is-File "$dir\new\files\setup.ps1")) { throw "Download version $tag yourself: $Page/releases" }
    "$dir\new\files\setup.ps1"
}

# ---- start -----------------------------------------------------------------------------------------------------------

$done = $null
try {
    Say "Leonida Fashion $Version" 'Cyan'
    Say
    if ($Do -eq 'Update') {
        $setup = Get-Update
        if ($setup) { & $setup -Do Install -Where $Where -NoPause:$NoPause -NoGame:$NoGame; exit $LASTEXITCODE }
    } else {
        if ($Do -eq 'Install' -and -not ((Is-File "$Here\$Asi") -and (Is-File "$Here\$Dll"))) {
            throw "The mod's files are not beside Install.bat. Right-click the zip, choose Extract All, and start Install.bat from the new folder. If they were there before, your virus scanner took them away."
        }
        Find-Launchers
        $places = @(Get-Places)
        for ($i = 0; $i -lt 10 -and -not $places -and $Do -eq 'Install' -and -not $NoPause; $i++) {
            Say
            Note "I couldn't find your launcher."
            Note 'Start it now and press Enter. Or drag its folder into this window and press Enter.'
            $given = "$(Read-Host 'Folder')"
            if ($given.Trim()) {
                $w = Add-Given $given
                $places = @(Get-Places)
                if (-not $places -and (Is-Folder $w)) {
                    # A launcher I don't know: nearly all of them read a "mods" folder of their own.
                    $file = if (Is-File "$w\core\viper_core.dll") { $Dll } else { $Asi }
                    $places = @([pscustomobject]@{ Name = 'Your launcher'; Dir = "$w\mods"; To = "$w\mods\$file"; File = $file })
                }
            } else {
                foreach ($p in Get-Running) { if ($p.Path) { Add-Program $p.Path; Add-Around (Up $p.Path) } }
                $places = @(Get-Places)
            }
        }
        if (-not $places -and $Do -eq 'Install') { throw "I couldn't find your launcher. Copy $Asi into its mods folder yourself." }
        if ($Do -eq 'Install') {
            foreach ($p in $places) { Put-Mod $p }
            Start-Sleep 2
        }
        Say
        Say $(if ($Do -eq 'Install') { 'Installed and checked:' } else { 'The mod is here:' })
        $fine = Test-Places $places
        if (-not $fine -and $Do -eq 'Check') { Bad 'The mod is in no launcher. Start Install.bat first. If you did that already, your virus scanner takes the file away: allow it there.' }
        elseif ($fine -lt $places.Count) {
            if ($Do -eq 'Install') { Bad 'Something is wrong with the lines in red. If a file goes missing, your virus scanner takes it away: allow it there and start Install.bat again.' }
            else { Note 'Start Install.bat if you play with one of the launchers in yellow.' }
        }
        $done = $fine -gt 0
        if ($done -and -not $NoGame) { $done = Wait-Game }
        if ($Do -eq 'Check' -or $done -eq $false) {
            $report = Write-Report $places
            Say
            if ($report) { Say "I wrote a report: $report"; Say "If the mod doesn't work, post that file here: $Page/issues" }
        }
    }
} catch {
    Say
    Bad $_.Exception.Message
    if ($env:LF_DEBUG) { Bad $_.ScriptStackTrace }
    $done = $false
}
if (-not $NoPause) { Say; [void](Read-Host 'Press Enter to close') }
exit $(if ($done -eq $false) { 3 } else { 0 }) # any other number: Windows didn't let this run
