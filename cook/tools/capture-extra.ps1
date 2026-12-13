param([switch]$SelfCheck)
. "$PSScriptRoot\capture-lib.ps1"

# The checks must be able to fail: each of these lies about a still and the lie has to be caught.
function Invoke-SelfCheck {
    $script:log = @()
    function Must-Fail($label, [scriptblock]$check) {
        $why = $null
        try { $why = & $check } catch { $why = $_.Exception.Message }
        if (-not $why) { throw "SELF-CHECK FAILED: '$label' passed but must fail" }
        $script:log += "caught  $label -> $why"
    }
    function Must-Pass($label, [scriptblock]$check) {
        $why = & $check
        if ($why) { throw "SELF-CHECK FAILED: positive control '$label' failed: $why" }
        $script:log += "passed  $label (positive control)"
    }
    $process = Start-Roqa 'media' @() 'selfcheck-settings'
    try {
        Control 'show-settings'; Wait-Ms 2500
        # A swapped label: the rail is on Dock, the manifest says Weather.
        Open-Page 'Dock'
        $h = Settings-RectHandle
        Must-Pass 'Dock page is Dock' { Test-SettingsPage $h 'Dock' }
        Must-Fail 'Dock page labelled Weather' { Test-SettingsPage $h 'Weather' }
        Open-Page 'Weather'
        Settings-Shot 'selfcheck-weather'
        $path = "$out\selfcheck-weather.png"
        Must-Pass 'Weather title reads Weather' { Test-Title $path $h 'Weather' }
        Must-Fail 'Weather still labelled Dock (title)' { Test-Title $path $h 'Dock' }
        Must-Fail 'Weather still labelled Dock (whole shot)' { Page-Shot 'selfcheck-swap' 'Weather' 'top' $false 'Dock'; $null }
        # A correct page in the wrong state: top shot claimed as scrolled, classic claimed as light.
        Must-Fail 'Weather at the top claimed scrolled' { Page-Shot 'selfcheck-state' 'Weather' 'top' $false $null 'scrolled'; $null }
        Must-Fail 'Classic Weather claimed light' { Page-Shot 'selfcheck-theme' 'Weather' 'top' $false $null $null 'light'; $null }
        # Mismatched page content: the page is Weather, the manifest page is About (its control is not there).
        Must-Fail 'Weather page claimed About (control)' { Test-SettingsPage $h 'About' }
        # Two pages must not share a title crop.
        Open-Page 'Dock'; Settings-Shot 'selfcheck-dock'
        $t = Get-TitleBox $h
        $a = [Cap]::RegionHash($path, $t.X, $t.Y, $t.W, $t.H); $b = [Cap]::RegionHash("$out\selfcheck-dock.png", $t.X, $t.Y, $t.W, $t.H)
        Must-Pass 'Weather and Dock title crops differ' { if ($a -ne $b) { $null } else { 'identical' } }
        # The detectors themselves: two pages with one title crop, and two stills of one theme with the same pixels.
        Must-Fail 'two pages with one title crop' { (Get-TitleProblems @([pscustomobject]@{ page = 'Weather'; titleHash = $a }, [pscustomobject]@{ page = 'Dock'; titleHash = $a })) -join '; ' }
        Copy-Item -LiteralPath $path -Destination "$out\selfcheck-twin.png"
        $twin = @((Get-Item $path), (Get-Item "$out\selfcheck-twin.png")) | ForEach-Object { [pscustomobject]@{ name = $_.BaseName; theme = 'classic'; sha256 = (Get-FileHash $_.FullName -Algorithm SHA256).Hash } }
        Must-Fail 'two differently named stills with identical pixels' { (Get-DuplicateProblems $twin) -join '; ' }
        # Settings that shows nothing: no ListBox page when the window is gone is covered by Settings-RectHandle throwing.
    } finally { Stop-Roqa $process }
    $process = Start-Roqa 'weather' @() 'selfcheck-notch'
    try {
        Open-Notch; Select-Tab 'weather'
        Shot 'selfcheck-notch' -Settle -NoRecord
        $p = "$out\selfcheck-notch.png"
        Must-Pass 'weather tab is weather' { Test-NotchTab $p 'weather' }
        Must-Fail 'weather tab labelled prayer' { Test-NotchTab $p 'prayer' }
        Must-Fail 'weather tab labelled shelf' { Test-NotchTab $p 'shelf' }
        # The old bug: a click at the old 40 px pitch lands on the wrong tab or none.
        [Mouse07]::Click(([int]($screen.Bounds.Width / 2) + 40 * 5 - 20 * 5), 135); Wait-Ms 350; Park; Wait-Ms 1000
        $old = try { Shot 'selfcheck-oldclick' -Settle -NoRecord; Test-NotchTab "$out\selfcheck-oldclick.png" 'shelf' } catch { $_.Exception.Message }
        $script:log += "info    old 40 px pitch click meant for 'shelf': $(if ($old) { "rejected ($old)" } else { 'happened to land' })"
    } finally { Stop-Roqa $process }
    Get-ChildItem "$out\selfcheck-*.png" | Remove-Item -Force
    $script:log | Set-Content -LiteralPath "$out\selfcheck.txt" -Encoding UTF8
    $script:log | ForEach-Object { Write-Host $_ }
}

# The first-run hello replayed from About (cook/design/first-use.md): line 2 closed and open, line 3 once a file
# lands on the Shelf through its + picker, and line 4 on the closed notch.
function Hello-Shot($name, $state, $regex, [switch]$Open) {
    $text = ''
    for ($try = 0; $try -lt 3; $try++) {
        if ($Open) { Open-Notch } else { Park; Wait-Ms 1500 }
        Shot $name -Settle -NoRecord
        $text = Read-Ocr "$out\$name.png" 220 0 360 200
        if ($text -match $regex) { Add-Record $name 'hello' $state 'notch' "text /$regex/"; return }
    }
    Remove-Item -LiteralPath "$out\$name.png" -ErrorAction SilentlyContinue
    throw "Still '$name' does not show /$regex/ (read '$text')"
}
function Capture-Hello {
    $process = Start-Roqa 'shelf' @() 'hello'
    try {
        Control 'show-settings'; Wait-Ms 1500
        Open-Page 'About'
        $h = Settings-RectHandle
        $replay = Get-Kids $h | Where-Object { $_.Class -eq 'Button' -and $_.Text -eq 'Replay the hello' } | Select-Object -First 1
        if (-not $replay) { throw "About has no 'Replay the hello' button." }
        [void][NativeProbe]::SendMessage($replay.H, 0xF5, [UIntPtr]::Zero, [IntPtr]::Zero); Wait-Ms 500
        [void][NativeProbe]::PostMessage($h, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero); Wait-Ms 1500
        # Open-Page raised the backdrop over every topmost window; put it back under the notch.
        [void][NativeProbe]::SetWindowPos([Mouse07]::Backdrop(), [IntPtr](-2), 0, 0, 0, 0, 83)
        Park; Wait-Ms 1500
        # Line 1 on the closed notch: a click on its row, left of Skip, finishes it.
        [Mouse07]::Click(860, 48); Park; Wait-Ms 1500
        Hello-Shot '80-hello-drop-closed' 'line 2 closed' 'on the notch'
        # The store opens on Shelf; no rail click, which would land on the footer row.
        Hello-Shot '81-hello-drop-open' 'line 2 open' 'on the notch' -Open
        # The Shelf's + opens the file picker; a new accepted file moves the hello to line 3.
        $file = "$out\private\hello-sample.txt"
        Set-Content -LiteralPath $file -Value 'hello' -Encoding ASCII
        [Mouse07]::Click(1112, 19)
        $dialog = [IntPtr]::Zero
        for ($i = 0; $i -lt 25 -and $dialog -eq [IntPtr]::Zero; $i++) { Wait-Ms 200; $dialog = [NativeProbe]::FindWindow('#32770', 'Open') }
        if ($dialog -eq [IntPtr]::Zero) { throw "The Shelf's + did not open the file picker." }
        [void][NativeProbe]::SetForegroundWindow($dialog); Wait-Ms 400
        [Windows.Forms.SendKeys]::SendWait($file + '{ENTER}'); Wait-Ms 1500
        Hello-Shot '82-hello-drag' 'line 3 open' 'drag it' -Open
        Hello-Shot '83-hello-menu' 'line 4 closed' 'right-click'
    } finally {
        Stop-Roqa $process
    }
}

# Desktop safety (cook/design/desktop-safety.md): the switch turned on asks "Keep this desktop?" in the footer, and a
# plain second launch opens Settings with "Show taskbar". Hiding is on in every capture store, so nothing new is hidden.
function Safety-Shot($name, $state, $regex) {
    Settings-Shot $name
    $rect = Settings-Rect
    $text = Read-Ocr "$out\$name.png" 0 ($rect.Bottom - $rect.Top - 140) ($rect.Right - $rect.Left) 140
    if ($text -notmatch $regex) { Remove-Item -LiteralPath "$out\$name.png" -ErrorAction SilentlyContinue; throw "Still '$name' does not show /$regex/ (read '$text')" }
    Add-Record $name 'Dock' $state 'full' "text /$regex/"
}
function Press($h, $match) {
    $button = Get-Kids $h | Where-Object { $_.Class -eq 'Button' -and $_.Vis -and $_.Text -eq $match } | Select-Object -First 1
    if (-not $button) { throw "Settings shows no '$match'." }
    [void][NativeProbe]::SendMessage($button.H, 0xF5, [UIntPtr]::Zero, [IntPtr]::Zero); Wait-Ms 900
}
function Capture-Safety {
    $process = Start-Roqa 'media' @('hidetaskbar=0') 'safety'
    try {
        Control 'show-settings'; Wait-Ms 1500
        Open-Page 'Dock'
        $h = Settings-RectHandle
        Press $h 'Hide Windows taskbar'
        Safety-Shot '84-safety-trial' 'trial' 'keep this desktop'
        Press $h 'Keep'
        $again = Start-Process $exe -WindowStyle Hidden -PassThru
        if (-not $again.WaitForExit(6000)) { throw 'The second launch did not return.' }
        Wait-Ms 1200
        Safety-Shot '85-safety-reopen' 'reopen' 'taskbar is hidden'
        Press $h 'Show taskbar'
    } finally {
        Stop-Roqa $process
    }
}

if ($SelfCheck) { Invoke-SelfCheck; return }

$process = Start-Roqa 'media' @() 'settings-pages'
try {
    Control 'show-settings'
    Wait-Ms 2500
    foreach ($name in $routeNames) {
        $file = Page-File $name
        Page-Shot "70-$file" $name
        if (Scroll-Page) { Page-Shot "71-$file-scrolled" $name 'scrolled' $false }
        else { [void]$script:Skipped.Add([pscustomobject]@{ name = "71-$file-scrolled"; reason = 'the page fits the window' }) }
    }
    # Compact Settings has a picker instead of the rail: shrink the window and pick by the picker's text.
    $h = Settings-RectHandle
    $b = $screen.Bounds
    [void][NativeProbe]::SetWindowPos($h, [IntPtr]::Zero, ($b.Left + [int](($b.Width - 640) / 2)), ($b.Top + [int](($b.Height - 520) / 2)), 640, 520, 0x14)
    Wait-Ms 900
    foreach ($name in 'General', 'Prayer') {
        Page-Shot ('72-settings-compact-' + $name.ToLowerInvariant()) $name
        $rec = $script:Records | Where-Object { $_.name -eq ('72-settings-compact-' + $name.ToLowerInvariant()) }
        if ($rec.layout -ne 'compact') { throw "72-settings-compact-$($name.ToLowerInvariant()) is the $($rec.layout) layout" }
    }
} finally {
    Stop-Roqa $process
}
Capture-Hello
Capture-Safety
Complete-Phase 'extra'
