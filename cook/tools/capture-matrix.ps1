param(
    [switch]$SkipThemes,
    [switch]$OnlyThemes
)
. "$PSScriptRoot\capture-lib.ps1"

# The theme combo is a child of the page window, not of the dialog: find it by id in the whole tree.
function Get-ThemeCombo($h) { Get-Kids $h | Where-Object { $_.Class -eq 'ComboBox' -and $_.Id -eq 110 } | Select-Object -First 1 }
# Picks a theme by its label in the live combo and checks the combo took it.
function Set-ThemeLive($label) {
    $h = Settings-RectHandle
    $combo = Get-ThemeCombo $h
    $at = -1
    for ($i = 0; $i -lt [Win]::ComboCount($combo.H); $i++) { if ([Win]::ComboText($combo.H, $i) -eq $label) { $at = $i } }
    if ($at -lt 0) { throw "The theme combo has no entry '$label'." }
    [void][NativeProbe]::SendMessage($combo.H, 0x14E, [UIntPtr]::new([uint32]$at), [IntPtr]::Zero)
    [void][NativeProbe]::SendMessage($h, 0x111, [UIntPtr]::new([uint32](65536 + 110)), $combo.H)
    Wait-Ms 1000
    if ([Win]::ComboText($combo.H, [Win]::ComboSel($combo.H)) -ne $label) { throw "The theme combo did not keep '$label'." }
}

if (-not $OnlyThemes) {
    foreach ($tab in $captureTabs) {
        $process = Start-Roqa $tab @() "tab-$tab"
        try {
            Shot "01-$tab-collapsed" 800 0 320 75 -Settle
            Open-Notch
            Notch-Shot "10-$tab-rest" $tab
            if ($tab -eq 'timer') {
                [Mouse07]::Click(825, 60); Wait-Ms 900
                Shot '11-timer-running' -Settle -NoRecord; Text-Cue '11-timer-running' 'timer' 'running' '\d:\d\d'
                Park; Wait-Ms 1300
                Shot '11-timer-collapsed' 800 0 320 75 -Settle
            }
            if ($tab -eq 'shelf') {
                [Mouse07]::Click(868, 20); Wait-Ms 700
                Shot '12-shelf-copied' -Settle -NoRecord; Text-Cue '12-shelf-copied' 'shelf' 'copied tab' 'copied'
            }
            if ($tab -eq 'media') {
                # The hovered rail cell grows to show its name: the shelf's cell, by name.
                [Mouse07]::Move((Tab-X 'shelf'), 135); Wait-Ms 600
                Shot '13-rail-hover' -Settle -Mask @(500, 0, 100, 32) -NoRecord; Text-Cue '13-rail-hover' 'media' 'hover shelf' 'shelf' @(220, 118, 360, 34)
            }
        } finally {
            Stop-Roqa $process
        }
    }

    # Dhikr switched on and the rail reordered: tabs are found by name, not by slot.
    $process = Start-Roqa 'dhikr' @('tabdhikr=1', 'pageorder=dhikr,shelf,weather,media,prayer,timer,widgets') 'rail-reordered'
    try {
        Open-Notch
        Notch-Shot '14-rail-reordered-dhikr' 'dhikr'
        Notch-Shot '14-rail-reordered-weather' 'weather'
    } finally {
        Stop-Roqa $process
    }

    $process = Start-Roqa 'media' @() 'settings'
    try {
        Control 'show-settings'; Wait-Ms 1500
        Page-Shot '20-settings-general' 'General'
        Open-Page 'Appearance'
        $h = Settings-RectHandle
        $combo = Get-ThemeCombo $h
        [Mouse07]::Click([int](($combo.L + $combo.R) / 2 - $screen.Bounds.X), [int](($combo.T + $combo.B) / 2 - $screen.Bounds.Y)); Wait-Ms 500
        if (-not [Win]::ComboDropped($combo.H)) { throw 'The theme combo did not open.' }
        $r = Settings-Rect
        Shot '21-settings-combo-open' $r.Left $r.Top ($r.Right - $r.Left) ($r.Bottom - $r.Top) -Settle -NoRecord
        if (-not [Win]::ComboDropped($combo.H)) { throw 'The theme combo closed during the capture.' }
        Add-Record '21-settings-combo-open' 'Appearance' 'combo-open' 'full' 'combo dropped'
        [Win]::ComboShow($combo.H, $false); Wait-Ms 300
        if ([Win]::ComboDropped($combo.H)) { throw 'The theme combo did not close.' }
        Open-Page 'General'
        [void](Scroll-Page)
        Page-Shot '22-settings-scrolled' 'General' 'scrolled' $false
        Set-ThemeLive 'Light'; $script:Theme = 'light'
        Page-Shot '23-settings-live-light-appearance' 'Appearance'
        Page-Shot '24-settings-live-light-general' 'General'
        Set-ThemeLive 'Classic (black)'; $script:Theme = 'classic'
        Page-Shot '25-settings-live-classic-general' 'General'
    } finally {
        Stop-Roqa $process
    }
}

if (-not $SkipThemes) {
    foreach ($theme in $captureThemes) {
        $process = Start-Roqa 'prayer' @("theme=$theme") "theme-$theme"
        try {
            Shot "30-$theme-collapsed" 800 0 320 75 -Settle
            Shot "31-$theme-dock" 0 900 1920 180 -Settle
            Open-Notch
            Notch-Shot "32-$theme-prayer" 'prayer'
            Control 'show-settings'; Wait-Ms 1000
            Page-Shot "33-$theme-settings" 'General'
        } finally {
            Stop-Roqa $process
        }
    }
}
if (-not $SkipThemes) {
    foreach ($theme in $tabThemes) {
        $process = Start-Roqa 'media' @("theme=$theme", 'tabdhikr=1') "tabs-$theme"
        try {
            Open-Notch
            foreach ($tab in $captureTabs + 'dhikr') { Notch-Shot "34-$theme-$tab" $tab }
        } finally {
            Stop-Roqa $process
        }
    }
}
Complete-Phase 'matrix'
