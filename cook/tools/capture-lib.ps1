$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$phase = if ($env:ROQA_CAPTURE_PHASE) { $env:ROQA_CAPTURE_PHASE } else { 'r11' }
$out = if ($env:ROQA_CAPTURE_DIR) { $env:ROQA_CAPTURE_DIR } else { "$root\cook\stills\$phase" }
$exe = "$root\target\release\roqa.exe"

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
# A compile error must stop the run (it used to be swallowed); a second load in one session finds the type already there.
if (-not ('NativeProbe' -as [type])) { Add-Type -Path "$root\tests\NativeProbe.cs" -ReferencedAssemblies System.Drawing }
if (-not ('Cap' -as [type])) { Add-Type -Path "$PSScriptRoot\Cap.cs" -ReferencedAssemblies System.Drawing }

[NativeProbe]::EnablePhysicalPixels()
# All coordinates below are local to the test monitor (scripts\monitor.ps1); Mouse07 and Shot add its origin.
. "$root\scripts\monitor.ps1"
$screen = Get-TestScreen
[Mouse07]::Ox = $screen.Bounds.X; [Mouse07]::Oy = $screen.Bounds.Y
# The screen copy uses the same monitor and pixels as the mouse and the probe, and refuses anything outside it.
[Cap]::UseMonitor($screen.Bounds.X, $screen.Bounds.Y, $screen.Bounds.Width, $screen.Bounds.Height)
$dpi = [int][Win]::MonitorDpi(($screen.Bounds.X + 10), ($screen.Bounds.Y + 10))
# Scaling is not built: every crop and click below is in 100% pixels, so another scale is refused, not mislabelled.
if ($dpi -ne 96) { throw "The test monitor is at $dpi dpi; the capture coordinates are for 96 dpi (100%). Set it to 100% or build scaling first." }
New-Item -ItemType Directory -Force $out | Out-Null
if (Test-Path -LiteralPath $exe) {
    $provFile = "$out\provenance.json"
    if (-not (Test-Path -LiteralPath $provFile)) {
        [ordered]@{phase=$phase;capturedUtc=[DateTime]::UtcNow.ToString('o');binary=$exe;bytes=(Get-Item $exe).Length;sha256=(Get-FileHash $exe -Algorithm SHA256).Hash;backdrop='#696969';dpi=$dpi} | ConvertTo-Json | Set-Content $provFile -Encoding UTF8
    }
}

function Wait-Ms($ms) { Start-Sleep -Milliseconds $ms }
function Raise-Backdrop {
    $back = [Mouse07]::Backdrop()
    if ($back -eq [IntPtr]::Zero) { throw 'Gray backdrop missing' }
    [void][NativeProbe]::SetWindowPos($back, [IntPtr](-1), 0, 0, 0, 0, 67)
}
function Park { [Mouse07]::Move(1650, 600) }

# ---- What a round must hold -------------------------------------------------------------------------------------
# The twelve Settings destinations in rail order come from the source, never from a list kept here.
$routesText = Get-Content -Raw -LiteralPath "$root\src\settings_window\routes.rs"
$routeNames = @([regex]::Matches($routesText, 'Route \{\s*name: "([^"]+)",\s*caption') | ForEach-Object { $_.Groups[1].Value })
$routeCaptions = @([regex]::Matches($routesText, 'Route \{\s*name: "[^"]+",\s*caption: "([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
if ($routeNames.Count -ne 12 -or $routeCaptions.Count -ne 12) { throw "routes.rs lists $($routeNames.Count) destinations; this tool was written for 12. Update it." }
$captureTabs = @('media','weather','prayer','timer','shelf','widgets')
$captureThemes = @('classic','midnight','light','ember','moss','frosted-tint','liquid-glass')
# Every notch tab (Dhikr on) is also captured in these themes: dark, light and glass.
$tabThemes = @('classic','light','liquid-glass')
$hello = @('80-hello-drop-closed','81-hello-drop-open','82-hello-drag','83-hello-menu')
$safety = @('84-safety-trial','85-safety-reopen')
# One distinctive control per Settings destination (the first control of its first page); a second, independent cue
# next to the rail selection and the title text.
$pageCue = @{ General='Show the dock'; Appearance='Improve text contrast'; Dock='Icons at the start'; Notch='Mascot eyes'
    Timers='Finish sound'; Water='Water reminders'; Weather='Detect location automatically'; Prayer='Prayer reminders'
    Limits='Show AI limits in the dock'; Agents='Show agent status'; Hotkeys='Open or close the notch'; About='Check for updates' }
# Text that must be readable on a notch tab (OCR); null when the tab has none that is fixed. The rail glyph is checked too.
$tabCue = @{ media='media|\d:\d\d'; weather='cairo'; prayer='fajr|dhuhr|asr|maghrib|isha'; timer='how long|stopwatch|focus|remind|\d+ min'; shelf='files'; widgets='today'; dhikr='dhikr|subhan|tap to count' }
# The dock context menus of the dock phase: which slot (after the folder, the fixture's own pinned apps), what its menu must
# and must not say, and the row the pointer rests on in the hover still.
$dockMenus = @(
    @{ No = 44; Name = 'folder';  Slot = 0; Expect = @('open together', 'rename', 'split folder'); Forbid = 'close'; Hover = 'rename' }
    @{ No = 45; Name = 'stopped'; Slot = 1; Expect = @('new instance', 'unpin from dock'); Forbid = 'close'; Hover = 'unpin from dock' }
    @{ No = 46; Name = 'one';     Slot = 2; Expect = @('unpin from dock', 'close window'); Forbid = 'close all'; Hover = 'close window' }
    @{ No = 47; Name = 'two';     Slot = 3; Expect = @('unpin from dock', 'close all windows'); Forbid = $null; Hover = 'close all windows' }
)
function Page-File($name) { 'settings-' + $name.ToLowerInvariant() }

# Names of every still a phase must produce. Scrolled Settings pages that fit their window are recorded as skipped instead.
function Get-Expected($which) {
    $names = @()
    switch ($which) {
        'matrix' {
            foreach ($t in $captureTabs) { $names += "01-$t-collapsed", "10-$t-rest" }
            $names += '11-timer-running', '11-timer-collapsed', '12-shelf-copied', '13-rail-hover', '14-rail-reordered-dhikr', '14-rail-reordered-weather'
            $names += '20-settings-general', '21-settings-combo-open', '22-settings-scrolled', '23-settings-live-light-appearance', '24-settings-live-light-general', '25-settings-live-classic-general'
            foreach ($th in $captureThemes) { $names += "30-$th-collapsed", "31-$th-dock", "32-$th-prayer", "33-$th-settings" }
            foreach ($th in $tabThemes) { foreach ($t in $captureTabs + 'dhikr') { $names += "34-$th-$t" } }
        }
        'dock' { foreach ($s in 'floating','attached') {
            $names += "40-$s-folder-closed", "41-$s-folder-hover", "42-$s-folder-popover", "43-$s-hover-label", "48-$s-click-list"
            foreach ($v in $dockMenus) { $names += "$($v.No)-$s-menu-$($v.Name)-rest", "$($v.No)-$s-menu-$($v.Name)-hover" }
        } }
        'eyes' { $names += '50-wake-contact' }
        'extra' {
            foreach ($r in $routeNames) { $names += ('70-' + (Page-File $r)); $names += ('71-' + (Page-File $r) + '-scrolled') }
            $names += '72-settings-compact-general', '72-settings-compact-prayer'
            $names += $hello
            $names += $safety
        }
    }
    $names
}
# Stills that legitimately hold the same pixels as another still of the same theme.
function Test-AllowedDuplicate($a, $b) {
    foreach ($n in @($a, $b)) { if ($n -like '*-collapsed') { return $true } }
    $groups = @(
        @('20-settings-general', '25-settings-live-classic-general', '33-classic-settings'),
        @('10-prayer-rest', '32-classic-prayer'),
        @('24-settings-live-light-general', '33-light-settings')
    )
    foreach ($g in $groups) { if ($g -contains $a -and $g -contains $b) { return $true } }
    return $false
}

# ---- Recording ----------------------------------------------------------------------------------------------------
$script:Records = New-Object System.Collections.ArrayList
$script:Skipped = New-Object System.Collections.ArrayList
$script:Theme = 'classic'
$script:VisibleTabs = @($captureTabs)
function Add-Record($name, $page, $state, $layout, $cue, $extraFields = @{}) {
    $file = "$out\$name.png"
    $rec = [ordered]@{ name = $name; page = $page; state = $state; layout = $layout; theme = $script:Theme; cue = $cue; sha256 = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash }
    foreach ($k in $extraFields.Keys) { $rec[$k] = $extraFields[$k] }
    $existing = @($script:Records | Where-Object { $_.name -eq $name })
    foreach ($e in $existing) { $script:Records.Remove($e) }
    [void]$script:Records.Add([pscustomobject]$rec)
}

function Shot($name, $x = 560, $y = 0, $w = 800, $h = 300, [switch]$Settle, [int[]]$Mask = @(), [switch]$NoRecord) {
    if ([Mouse07]::Backdrop() -eq [IntPtr]::Zero) { throw 'Backdrop closed before capture' }
    # The window can exist yet be covered (r14 caught the desktop): check a pixel ROQA never draws on.
    $probe = New-Object Drawing.Bitmap 1, 1
    $pg = [Drawing.Graphics]::FromImage($probe)
    $pg.CopyFromScreen(40 + $screen.Bounds.X, 540 + $screen.Bounds.Y, 0, 0, $probe.Size)
    $c = $probe.GetPixel(0, 0); $pg.Dispose(); $probe.Dispose()
    if ($c.R -ne 105 -or $c.G -ne 105 -or $c.B -ne 105) { throw 'Backdrop not visible; refusing to capture the desktop' }
    $path = "$out\$name.png"
    if ($Settle) { [Cap]::Still(($x + $screen.Bounds.X), ($y + $screen.Bounds.Y), $w, $h, $path, $Mask, 150, 4000) }
    else { [Cap]::Raw(($x + $screen.Bounds.X), ($y + $screen.Bounds.Y), $w, $h, $path) }
    if (-not $NoRecord -and $name -notlike 'eyes\*') { Add-Record $name '' '' '' 'none' }
}
function Control($action) {
    $control = Start-Process $exe -ArgumentList "--$action" -WindowStyle Hidden -PassThru
    if (-not $control.WaitForExit(6000)) { throw 'control timeout' }
}

# The notch tabs the store will show, in order: the default order or `pageorder=`, minus switched-off tabs, plus Dhikr when on.
function Get-VisibleTabs([string[]]$extra) {
    $default = @('media','weather','prayer','timer','shelf','widgets','dhikr')
    $order = @()
    $line = $extra | Where-Object { $_ -like 'pageorder=*' } | Select-Object -Last 1
    if ($line) { $order = @($line.Substring(10) -split ',' | Where-Object { $_ -in $default }) }
    $order = @($order + $default | Select-Object -Unique)
    $on = @{ dhikr = [bool]($extra -contains 'tabdhikr=1') }
    foreach ($t in $default) { if (-not $on.ContainsKey($t)) { $on[$t] = -not ($extra -contains "tab$t=0") } }
    @($order | Where-Object { $on[$_] })
}

function Start-Roqa($tab='media', [string[]]$extra=@(), $tag='default') {
    Raise-Backdrop
    # ROQA is single-instance: a copy still shutting down makes the new one exit at once, which looked like a crash.
    for ($i = 0; $i -lt 25 -and (Get-Process roqa -ErrorAction SilentlyContinue); $i++) { Wait-Ms 200 }
    if (Get-Process roqa -ErrorAction SilentlyContinue) { throw 'Another ROQA is still running; quit it before capturing' }
    $dir = "$out\private\$tag-$([guid]::NewGuid().ToString('N').Substring(0,8))"
    New-Item -ItemType Directory -Force "$dir\ROQA" | Out-Null
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $hour = (Get-Date).Hour
    # clipcopy=0: collecting copied text defaults on, and what the owner copies during a run must never reach disk.
    $lines = @('version=2','dock=1','eyes=0','fshide=0','city=Cairo','notchauto=0','dockauto=0','clipcopy=0','wxplace=300444,312357,0,Cairo',"wxdata=$now,285,1,310,190,$($hour):285:1,$(($hour+1)%24):290:2,$(($hour+2)%24):280:3", "lasttab=$tab",'tablimits=1') + $extra + @(Get-TestOffLines) + @('end')
    [IO.File]::WriteAllLines("$dir\ROQA\store.roqa", $lines, (New-Object Text.UTF8Encoding $false))
    $script:VisibleTabs = @(Get-VisibleTabs $extra)
    $themeLine = $extra | Where-Object { $_ -like 'theme=*' } | Select-Object -Last 1
    $script:Theme = if ($themeLine) { $themeLine.Substring(6) } else { 'classic' }
    $old = $env:LOCALAPPDATA
    try {
        $env:LOCALAPPDATA = $dir
        $process = Start-Process $exe -WindowStyle Hidden -PassThru
    } finally {
        $env:LOCALAPPDATA = $old
    }
    Wait-Ms 1200
    if ($process.HasExited) { throw "ROQA exited $($process.ExitCode)" }
    Park
    return $process
}
function Stop-Roqa($process) {
    Control 'quit'
    if ($process) { [void]$process.WaitForExit(6000) }
    Wait-Ms 250
}
function Open-Notch {
    Control 'show-notch'
    [Mouse07]::Move(960, 4)
    Wait-Ms 100
    [Mouse07]::Move(962, 6)
    Wait-Ms 1100
}
function Settings-Rect {
    for ($i = 0; $i -lt 30; $i++) {
        $handle = [NativeProbe]::FindWindow('#32770', 'ROQA settings')
        if ($handle -ne [IntPtr]::Zero) {
            $rect = New-Object NativeProbe+Rect
            if ([NativeProbe]::GetWindowRect($handle, [ref]$rect)) {
                $b = $screen.Bounds
                if ($rect.Left -lt $b.Left -or $rect.Top -lt $b.Top -or $rect.Right -gt $b.Right -or $rect.Bottom -gt $b.Bottom) {
                    # The dialog opens on the primary monitor: centre it on the test monitor.
                    [void][NativeProbe]::SetWindowPos($handle, [IntPtr]::Zero, ($b.Left + [int](($b.Width - $rect.Width) / 2)), ($b.Top + [int](($b.Height - $rect.Height) / 2)), 0, 0, 69)
                    [void][NativeProbe]::GetWindowRect($handle, [ref]$rect)
                }
                # Local to the test monitor, like every other coordinate here.
                $rect.Left -= $b.X; $rect.Right -= $b.X; $rect.Top -= $b.Y; $rect.Bottom -= $b.Y
                return $rect
            }
        }
        Wait-Ms 200
    }
    throw 'Settings not found'
}
function Settings-RectHandle {
    for ($i = 0; $i -lt 30; $i++) {
        $handle = [NativeProbe]::FindWindow('#32770', 'ROQA settings')
        if ($handle -ne [IntPtr]::Zero) { return $handle }
        Wait-Ms 200
    }
    throw 'Settings not found'
}

# ---- Reading text off a still (the visible cue) -----------------------------------------------------------------
$script:OcrReady = $false
function Init-Ocr {
    if ($script:OcrReady) { return }
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    [void][Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType = WindowsRuntime]
    [void][Windows.Globalization.Language, Windows.Foundation, ContentType = WindowsRuntime]
    [void][Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType = WindowsRuntime]
    [void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
    $script:AsTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
    $script:Engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language]::new('en-US'))
    if (-not $script:Engine) { throw 'The English OCR language pack is not installed; the capture cues cannot be read.' }
    $script:OcrReady = $true
}
function Wait-Op($op, $type) { $t = $script:AsTask.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(-1); $t.Result }
# The OCR result for a region of a saved still, with the clamped region origin (the crop is read at 3x).
function Get-OcrResult($path, $x, $y, $w, $h) {
    Init-Ocr
    $src = New-Object Drawing.Bitmap $path
    $x = [Math]::Max(0, $x); $y = [Math]::Max(0, $y); $w = [Math]::Min($w, $src.Width - $x); $h = [Math]::Min($h, $src.Height - $y)
    $crop = New-Object Drawing.Bitmap ($w * 3), ($h * 3)
    $g = [Drawing.Graphics]::FromImage($crop); $g.InterpolationMode = 'HighQualityBicubic'
    $g.DrawImage($src, (New-Object Drawing.Rectangle 0, 0, ($w * 3), ($h * 3)), $x, $y, $w, $h, [Drawing.GraphicsUnit]::Pixel)
    $g.Dispose(); $src.Dispose()
    $tmp = [IO.Path]::GetTempFileName() + '.png'
    try {
        $crop.Save($tmp); $crop.Dispose()
        $file = Wait-Op ([Windows.Storage.StorageFile]::GetFileFromPathAsync($tmp)) ([Windows.Storage.StorageFile])
        $stream = Wait-Op ($file.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
        $dec = Wait-Op ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
        $bmp = Wait-Op ($dec.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
        $res = Wait-Op ($script:Engine.RecognizeAsync($bmp)) ([Windows.Media.Ocr.OcrResult])
        $stream.Dispose()
        return [pscustomobject]@{ Result = $res; X = $x; Y = $y }
    } finally { Remove-Item -LiteralPath $tmp -ErrorAction SilentlyContinue }
}
# Lower-case text found in a region of a saved still ("" when none).
function Read-Ocr($path, $x, $y, $w, $h) { (Get-OcrResult $path $x $y $w $h).Result.Text.ToLowerInvariant() }
# The first line of text in a region that matches $regex: its centre and box in still pixels, or $null.
function Find-OcrLine($path, $x, $y, $w, $h, $regex) {
    $o = Get-OcrResult $path $x $y $w $h
    foreach ($line in $o.Result.Lines) {
        if ($line.Text.ToLowerInvariant() -notmatch $regex) { continue }
        $l = [double]::MaxValue; $t = [double]::MaxValue; $r = 0.0; $b = 0.0
        foreach ($word in $line.Words) {
            $rc = $word.BoundingRect
            $l = [Math]::Min($l, $rc.X); $t = [Math]::Min($t, $rc.Y); $r = [Math]::Max($r, $rc.X + $rc.Width); $b = [Math]::Max($b, $rc.Y + $rc.Height)
        }
        return [pscustomobject]@{ Text = $line.Text; X = [int]($o.X + ($l + $r) / 6); Y = [int]($o.Y + ($t + $b) / 6); L = [int]($o.X + $l / 3); T = [int]($o.Y + $t / 3); R = [int]($o.X + $r / 3); B = [int]($o.Y + $b / 3) }
    }
    return $null
}

# ---- Notch tabs: by name -----------------------------------------------------------------------------------------
# A resting rail cell is 16 wide with 10 between (src/layout.rs rail_item), so cell centres sit 26 apart around the
# window centre however many tabs show; the tab's place comes from its name in the visible order, never a fixed slot.
function Tab-Slot($tab) {
    $i = [array]::IndexOf($script:VisibleTabs, $tab)
    if ($i -lt 0) { throw "Notch tab '$tab' is not shown in this store (shown: $($script:VisibleTabs -join ', '))" }
    $i
}
function Tab-X($tab) { [int]($screen.Bounds.Width / 2 + 26 * ((Tab-Slot $tab) - ($script:VisibleTabs.Count - 1) / 2.0)) }
function Select-Tab($tab) {
    $x = Tab-X $tab
    [Mouse07]::Move($x, 135)
    Wait-Ms 150
    [Mouse07]::Click($x, 135)
    Wait-Ms 350
    [Mouse07]::Move(960, 40)
    Wait-Ms 1000
}
# Null when the still shows $tab selected (rail glyph and readable text), else why not.
function Test-NotchTab($path, $tab) {
    $slot = Tab-Slot $tab
    $n = $script:VisibleTabs.Count
    $centres = @(0..($n - 1) | ForEach-Object { [int](400 + 26 * ($_ - ($n - 1) / 2.0)) })
    $counts = [Cap]::WarmCells($path, 124, 24, [int[]]$centres, 12, ($script:Theme -eq 'light'))
    $best = [array]::IndexOf($counts, [int]($counts | Measure-Object -Maximum).Maximum)
    $second = @($counts | Sort-Object -Descending)[1]
    if ($counts[$best] -lt 6 -or $best -ne $slot -or ($second -gt 0 -and $counts[$best] -lt 1.5 * $second)) {
        return "rail glyph: expected '$tab' (slot $slot) selected, warm pixels per slot are $($counts -join ',')"
    }
    $cue = $tabCue[$tab]
    if ($cue) {
        $text = Read-Ocr $path 220 0 360 128
        if ($text -notmatch $cue) { return "text: expected /$cue/ for '$tab', read '$text'" }
    }
    return $null
}
# Selects the tab and captures it until the cue and the settled check both pass (three tries), then records it.
function Notch-Shot($name, $tab, $state = 'rest', $expect = $null) {
    $expect = if ($expect) { $expect } else { $tab }
    $why = ''
    for ($try = 0; $try -lt 3; $try++) {
        Select-Tab $tab
        $mask = if ($tab -eq 'media') { @(500, 0, 100, 32) } else { @() }
        try { Shot $name -Settle -Mask $mask -NoRecord } catch { $why = $_.Exception.Message; continue }
        $why = Test-NotchTab "$out\$name.png" $expect
        if (-not $why) { Add-Record $name $tab $state 'notch' "rail+text ok"; return }
        Remove-Item -LiteralPath "$out\$name.png" -ErrorAction SilentlyContinue
    }
    throw "Still '$name' is not the '$expect' tab after 3 tries: $why"
}

# For a still that is not a plain tab (a state after a click): its text must be readable in the box, or the run stops.
function Text-Cue($name, $page, $state, $regex, [int[]]$box = @(220, 0, 360, 128)) {
    $text = Read-Ocr "$out\$name.png" $box[0] $box[1] $box[2] $box[3]
    if ($text -notmatch $regex) { Remove-Item -LiteralPath "$out\$name.png" -ErrorAction SilentlyContinue; throw "Still '$name' does not show /$regex/ (read '$text')" }
    Add-Record $name $page $state 'notch' "text /$regex/"
}

# ---- Settings: by label ------------------------------------------------------------------------------------------
function Get-Kids($h) {
    [Win]::Children($h) | ForEach-Object {
        $f = $_ -split '\|', 6
        $r = $f[4] -split ','
        [pscustomobject]@{ H = [IntPtr][int64]$f[0]; Class = $f[1]; Vis = ($f[2] -eq '1'); Id = [int]$f[3]; L = [int]$r[0]; T = [int]$r[1]; R = [int]$r[2]; B = [int]$r[3]; Text = $f[5] }
    }
}
function Get-SettingsView($h) {
    $kids = @(Get-Kids $h)
    $list = $kids | Where-Object { $_.Class -eq 'ListBox' -and $_.Vis } | Select-Object -First 1
    $combo = $kids | Where-Object { $_.Class -eq 'ComboBox' -and $_.Id -eq 97 -and $_.Vis } | Select-Object -First 1
    $page = $kids | Where-Object { $_.Class -eq 'RoqaSettingsPage' -and $_.Vis }
    $view = $kids | Where-Object { $_.Class -eq 'RoqaSettingsView' } | Select-Object -First 1
    $selected = $null
    if ($list) { $selected = [Win]::ListText($list.H, [Win]::ListSel($list.H)) }
    elseif ($combo) { $selected = [Win]::ComboText($combo.H, [Win]::ComboSel($combo.H)) }
    [pscustomobject]@{ Kids = $kids; List = $list; Combo = $combo; Layout = $(if ($list) { 'full' } elseif ($combo) { 'compact' } else { 'unknown' }); Page = @($page); View = $view; Selected = $selected }
}
# Null when Settings shows destination $name (selection, then a control that only that page has), else why not.
function Test-SettingsPage($h, $name) {
    $v = Get-SettingsView $h
    if ($v.Layout -eq 'unknown') { return 'Settings shows neither the rail nor the picker' }
    if ($v.Selected -ne $name) { return "the $($v.Layout) layout has '$($v.Selected)' selected, not '$name'" }
    if ($v.Page.Count -ne 1) { return "$($v.Page.Count) page windows are visible" }
    $cue = $pageCue[$name]
    if (-not ($v.Kids | Where-Object { $_.Vis -and $_.Text -eq $cue })) { return "the control '$cue' of '$name' is not visible" }
    return $null
}
# Clicks a rail row by its label (position measured from the list box) or, compact, picks it in the picker by its text.
function Open-Page($name) {
    $idx = [array]::IndexOf($routeNames, $name)
    if ($idx -lt 0) { throw "Unknown Settings destination: $name" }
    for ($try = 0; $try -lt 3; $try++) {
        # The backdrop is topmost over the whole monitor: Settings must be above it, on the test monitor, or the click hits the backdrop.
        Raise-Backdrop
        $h = Settings-RectHandle
        [void][NativeProbe]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 67)
        [void](Settings-Rect)
        $v = Get-SettingsView $h
        if ($v.List) {
            $count = [Win]::ListCount($v.List.H)
            if ($count -ne $routeNames.Count) { throw "The rail has $count rows but routes.rs lists $($routeNames.Count)." }
            for ($i = 0; $i -lt $count; $i++) { if ([Win]::ListText($v.List.H, $i) -ne $routeNames[$i]) { throw "Rail row $i is '$([Win]::ListText($v.List.H, $i))', routes.rs says '$($routeNames[$i])'." } }
            # Calibrate the pitch from the first and last rows; every row must sit on that grid.
            $first = [Win]::ListItemRect($v.List.H, 0) -split ','
            $last = [Win]::ListItemRect($v.List.H, $count - 1) -split ','
            $pitch = ([int]$last[1] - [int]$first[1]) / ($count - 1)
            $mine = [Win]::ListItemRect($v.List.H, $idx) -split ','
            if ([Math]::Abs([int]$first[1] + $pitch * $idx - [int]$mine[1]) -gt 1) { throw "Rail row $idx is off the measured pitch $pitch." }
            $client = [Win]::Client($v.List.H) -split ','
            $x = [int]$client[0] + ([int]$mine[0] + [int]$mine[2]) / 2 - $screen.Bounds.X
            $y = [int]$client[1] + ([int]$mine[1] + [int]$mine[3]) / 2 - $screen.Bounds.Y
            [Mouse07]::Click([int]$x, [int]$y)
        } elseif ($v.Combo) {
            $at = -1
            for ($i = 0; $i -lt [Win]::ComboCount($v.Combo.H); $i++) { if ([Win]::ComboText($v.Combo.H, $i) -eq $name) { $at = $i } }
            if ($at -lt 0) { throw "The picker has no entry '$name'." }
            [void][NativeProbe]::SendMessage($v.Combo.H, 0x14E, [UIntPtr]::new([uint32]$at), [IntPtr]::Zero)
            [void][NativeProbe]::SendMessage($h, 0x111, [UIntPtr]::new([uint32](65536 + 97)), $v.Combo.H)
        } else { throw 'Settings has neither a rail nor a picker.' }
        Park
        Wait-Ms 700
        $why = Test-SettingsPage $h $name
        if (-not $why) { return }
    }
    throw "Could not open Settings '$name': $why"
}
# Where the page title (full layout) or the picker (compact) sits in a still of the whole dialog window.
function Get-TitleBox($h) {
    $win = New-Object NativeProbe+Rect
    [void][NativeProbe]::GetWindowRect($h, [ref]$win)
    $c = [Win]::Client($h) -split ','
    $dx = [int]$c[0] - $win.Left; $dy = [int]$c[1] - $win.Top
    $cw = [int]$c[2]
    if ($cw -lt 720 -or [int]$c[3] -lt 600) { return @{ X = $dx + 8; Y = $dy + 8; W = ($cw - 16); H = 36; Layout = 'compact' } }
    # The title and the caption under it: a short word alone (Dock) is not always read, the caption makes it reliable.
    @{ X = $dx + 208; Y = $dy + 22; W = 340; H = 58; Layout = 'full' }
}
function Test-Title($path, $h, $name) {
    $t = Get-TitleBox $h
    $text = Read-Ocr $path $t.X $t.Y $t.W $t.H
    $squash = { param($v) ($v.ToLowerInvariant() -replace '[^a-z0-9]', '') }
    $heard = & $squash $text
    $caption = $routeCaptions[[array]::IndexOf($routeNames, $name)]
    $wanted = @(& $squash $name)
    if ($t.Layout -eq 'full') { $wanted += & $squash $caption }
    # Full layout: the title or its caption; compact: the picker holds only the name.
    if (-not ($wanted | Where-Object { $_ -and $heard.Contains($_) })) { return "$($t.Layout) title/picker reads '$text', not '$name'" }
    return $null
}
function Get-PageScroll($h) {
    $v = Get-SettingsView $h
    if ($v.Page.Count -ne 1 -or -not $v.View) { return $null }
    [pscustomobject]@{ Top = $v.Page[0].T - $v.View.T; Fits = (($v.Page[0].B - $v.Page[0].T) -le ($v.View.B - $v.View.T)); View = $v.View }
}
# Null when the page is where $state says ('top' or 'scrolled'), else why not.
function Test-ScrollState($h, $state) {
    $s = Get-PageScroll $h
    if (-not $s) { return 'no page window to measure' }
    if ($state -eq 'top' -and $s.Top -lt -2) { return "page is scrolled ($($s.Top) px), expected the top" }
    if ($state -eq 'scrolled' -and $s.Top -gt -20) { return "page is at $($s.Top) px, expected it scrolled" }
    return $null
}
# Light themes are bright and the dark ones dark: a correct page in the wrong theme fails here.
function Test-ThemeLuma($path, $theme) {
    $luma = [Cap]::MeanLuma($path, 220, 120, 420, 300)
    if ($theme -eq 'light' -and $luma -lt 170) { return "theme 'light' expected but the page is dark (luma $([int]$luma))" }
    if ($theme -in 'classic','midnight','ember','moss' -and $luma -gt 90) { return "theme '$theme' expected but the page is bright (luma $([int]$luma))" }
    return $null
}
# A page keeps the scroll it was left at: bring a top shot back to the top with real wheel turns.
function Scroll-Top {
    $h = Settings-RectHandle
    for ($try = 0; $try -lt 4; $try++) {
        $s = Get-PageScroll $h
        if (-not $s -or $s.Top -ge -2) { return }
        [Mouse07]::Wheel([int](($s.View.L + $s.View.R) / 2 - $screen.Bounds.X), [int](($s.View.T + $s.View.B) / 2 - $screen.Bounds.Y), 20)
        Wait-Ms 700
        Park
        Wait-Ms 300
    }
}
function Settings-Shot($name) {
    Raise-Backdrop
    $handle = Settings-RectHandle
    [void][NativeProbe]::SetWindowPos($handle, [IntPtr](-1), 0, 0, 0, 0, 67)
    Wait-Ms 400
    $rect = Settings-Rect
    Shot $name $rect.Left $rect.Top ($rect.Right - $rect.Left) ($rect.Bottom - $rect.Top) -Settle -NoRecord
}
# Opens $name (if $open), captures the window and keeps the still only when title, page, scroll state and theme all agree
# with the manifest entry. $expectPage / $expectState / $expectTheme exist so the self-check can lie on purpose.
function Page-Shot($file, $name, $state = 'top', $open = $true, $expectPage = $null, $expectState = $null, $expectTheme = $null) {
    $expectPage = if ($expectPage) { $expectPage } else { $name }
    $expectState = if ($expectState) { $expectState } else { $state }
    $expectTheme = if ($expectTheme) { $expectTheme } else { $script:Theme }
    $why = ''
    for ($try = 0; $try -lt 3; $try++) {
        if ($open -or $try -gt 0) { Open-Page $name }
        $h = Settings-RectHandle
        if ($expectState -eq 'top') { Scroll-Top }
        try { Settings-Shot $file } catch { $why = $_.Exception.Message; continue }
        $path = "$out\$file.png"
        $why = Test-SettingsPage $h $expectPage
        if (-not $why) { $why = Test-ScrollState $h $expectState }
        if (-not $why) { $why = Test-Title $path $h $expectPage }
        if (-not $why) { $why = Test-ThemeLuma $path $expectTheme }
        if (-not $why) {
            $t = Get-TitleBox $h
            $hash = [Cap]::RegionHash($path, $t.X, $t.Y, $t.W, $t.H)
            Add-Record $file $name $state $t.Layout 'selection+control+title' @{ titleHash = $hash }
            return
        }
        Remove-Item -LiteralPath $path -ErrorAction SilentlyContinue
    }
    throw "Still '$file' is not Settings '$expectPage' ($expectState, $expectTheme): $why"
}
# Scrolls the open page with a real wheel turn over the viewport; returns $false (nothing to scroll) when the page fits.
function Scroll-Page {
    $h = Settings-RectHandle
    $s = Get-PageScroll $h
    if (-not $s) { throw 'no page window to scroll' }
    if ($s.Fits) { return $false }
    $c = [Win]::Client($h) -split ','
    $x = [int](($s.View.L + $s.View.R) / 2) - $screen.Bounds.X
    $y = [int](($s.View.T + $s.View.B) / 2) - $screen.Bounds.Y
    for ($try = 0; $try -lt 3; $try++) {
        [Mouse07]::Wheel($x, $y, -(5 * ($try + 1)))
        Wait-Ms 700
        Park
        Wait-Ms 400
        if (-not (Test-ScrollState $h 'scrolled')) { return $true }
    }
    throw "The wheel did not scroll the page ($((Test-ScrollState $h 'scrolled')))"
}

# Two stills of one theme with the same pixels and different names, unless the allow list says so.
function Get-DuplicateProblems($records) {
    $found = @()
    foreach ($g in @($records | Group-Object theme, sha256 | Where-Object { $_.Count -gt 1 })) {
        $names = @($g.Group | ForEach-Object { $_.name })
        for ($i = 0; $i -lt $names.Count; $i++) { for ($j = $i + 1; $j -lt $names.Count; $j++) {
            if (-not (Test-AllowedDuplicate $names[$i] $names[$j])) { $found += "identical pictures: $($names[$i]) and $($names[$j]) ($($g.Group[0].theme))" }
        } }
    }
    $found
}
# Settings pages of one theme must not share a title crop.
function Get-TitleProblems($tops) {
    foreach ($g in @($tops | Group-Object titleHash | Where-Object { $_.Count -gt 1 })) { "same title crop on pages: $(($g.Group | ForEach-Object { $_.page }) -join ', ')" }
}

# ---- End of a phase ----------------------------------------------------------------------------------------------
# Every expected still exists and was verified; no two stills of one theme are the same picture unless allowed; the
# Settings title crops differ page to page. Writes manifest-<phase>.json; the run only counts with that file.
function Complete-Phase($which) {
    $expected = @(Get-Expected $which)
    $problems = @()
    foreach ($n in $expected) {
        if ($script:Skipped | Where-Object { $_.name -eq $n }) { continue }
        if (-not (Test-Path -LiteralPath "$out\$n.png")) { $problems += "missing: $n"; continue }
        if (-not ($script:Records | Where-Object { $_.name -eq $n })) { $problems += "not verified: $n" }
    }
    $problems += @(Get-DuplicateProblems $script:Records)
    if ($which -eq 'extra') {
        $tops = @($script:Records | Where-Object { $_.state -eq 'top' -and $_.layout -eq 'full' -and $_.theme -eq 'classic' -and $_.PSObject.Properties['titleHash'] })
        $problems += @(Get-TitleProblems $tops)
        if ($tops.Count -ne $routeNames.Count) { $problems += "$($tops.Count) title crops for $($routeNames.Count) pages" }
    }
    if ($problems) { throw "Phase '$which' failed its manifest:`n  $($problems -join "`n  ")" }
    $doc = [ordered]@{ phase = $which; passed = $true; expected = $expected.Count; skipped = @($script:Skipped); records = @($script:Records) }
    $doc | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$out\manifest-$which.json" -Encoding UTF8
}

function Build-WakeContactSheet($eyesDir, $targetFile) {
    $files = Get-ChildItem -Path $eyesDir -File -Filter "wake-*.png" | Sort-Object Name
    if (-not $files -or $files.Count -eq 0) { return }
    $sel = @()
    for ($i = 0; $i -lt 12; $i++) {
        $idx = [int][Math]::Round(($files.Count - 1) * $i / 11.0)
        $sel += $files[$idx]
    }
    $first = [Drawing.Image]::FromFile($sel[0].FullName)
    $w = $first.Width
    $h = $first.Height
    $first.Dispose()

    $sheetW = $w * 3
    $sheetH = ($h + 24) * 4
    $bmp = New-Object Drawing.Bitmap($sheetW, $sheetH)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $bgBrush = New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(105, 105, 105))
    $textBrush = [Drawing.Brushes]::White
    $font = New-Object Drawing.Font("Segoe UI", 9)
    $g.FillRectangle($bgBrush, 0, 0, $sheetW, $sheetH)

    for ($i = 0; $i -lt $sel.Count; $i++) {
        $col = $i % 3
        $row = [Math]::Floor($i / 3)
        $x = $col * $w
        $y = $row * ($h + 24)
        $stem = [IO.Path]::GetFileNameWithoutExtension($sel[$i].Name)
        $g.DrawString($stem, $font, $textBrush, [float]($x + 4), [float]($y + 4))
        $frame = [Drawing.Image]::FromFile($sel[$i].FullName)
        $g.DrawImage($frame, $x, ($y + 24), $w, $h)
        $frame.Dispose()
    }
    $g.Dispose()
    $font.Dispose()
    $bgBrush.Dispose()
    $bmp.Save($targetFile, [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
