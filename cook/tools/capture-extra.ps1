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
    Complete-Phase 'extra'
} finally {
    Stop-Roqa $process
}
