. "$PSScriptRoot\capture-lib.ps1"
# The dock's context menus come from the fixture's own items, never from a hard-coded x: a menu's "Close all windows" acts
# on every window recorded for that dock item, so the one-window and two-window items are tiny test exes started here, each
# with a solid-colour icon that tells where its slot is. Nothing here clicks a menu row (the pointer only rests on one), and
# only the processes started below are stopped.
$hostSource = @'
using System;
using System.Drawing;
using System.Windows.Forms;
public class CaptureHost : Form {
    static int open;
    protected override bool ShowWithoutActivation { get { return true; } }
    public static void Main(string[] a) {
        int n = int.Parse(a[0]), x = int.Parse(a[1]), y = int.Parse(a[2]);
        for (int i = 0; i < n; i++) {
            CaptureHost f = new CaptureHost();
            f.Text = "ROQA capture window " + (i + 1);
            f.StartPosition = FormStartPosition.Manual;
            f.Location = new Point(x + 40 * i, y + 40 * i);
            f.Size = new Size(320, 200);
            f.FormClosed += delegate { if (--open == 0) Application.ExitThread(); };
            open++;
            f.Show();
        }
        Application.Run();
    }
}
'@
$workDir = "$out\private\window-hosts"
New-Item -ItemType Directory -Force $workDir | Out-Null
$icons = [ordered]@{ stopped = @(255, 0, 255); one = @(0, 255, 0); two = @(0, 255, 255) }
$hosts = @{}
foreach ($name in $icons.Keys) {
    $c = $icons[$name]
    $bmp = New-Object Drawing.Bitmap 48, 48
    $g = [Drawing.Graphics]::FromImage($bmp); $g.Clear([Drawing.Color]::FromArgb($c[0], $c[1], $c[2])); $g.Dispose()
    $ico = "$workDir\$name.ico"
    $fs = [IO.File]::Create($ico); ([Drawing.Icon]::FromHandle($bmp.GetHicon())).Save($fs); $fs.Close(); $bmp.Dispose()
    $exePath = "$workDir\capture-$name.exe"
    $cp = New-Object System.CodeDom.Compiler.CompilerParameters
    $cp.GenerateExecutable = $true; $cp.OutputAssembly = $exePath; $cp.CompilerOptions = "/target:winexe /win32icon:`"$ico`""
    [void]$cp.ReferencedAssemblies.AddRange(@('System.dll', 'System.Windows.Forms.dll', 'System.Drawing.dll'))
    $built = (New-Object Microsoft.CSharp.CSharpCodeProvider).CompileAssemblyFromSource($cp, $hostSource)
    if ($built.Errors.HasErrors) { throw "The test window exe did not compile: $($built.Errors[0].ErrorText)" }
    $hosts[$name] = $exePath
}

$apps = @('app:Microsoft.WindowsCalculator_8wekyb3d8bbwe!App','app:Microsoft.WindowsNotepad_8wekyb3d8bbwe!App','app:Microsoft.Paint_8wekyb3d8bbwe!App')
# Pin order is slot order: the folder (at its first member), then the stopped, one-window and two-window test apps.
$pins = @($apps | ForEach-Object { "pin=$_" }) + @($icons.Keys | ForEach-Object { 'pin=exe:' + $hosts[$_].ToLowerInvariant() }) + @('folder=' + ((@('Daily tools') + $apps) -join [char]9))
$started = New-Object System.Collections.ArrayList

# Where the three test apps' slots are on the test monitor (the folder is one slot to the left); the pitch must be the dock's 56.
function Find-Slots($style) {
    $name = "private\strip-$style"
    Shot $name 0 960 1920 120 -NoRecord
    $found = @()
    foreach ($key in $icons.Keys) {
        $c = $icons[$key]
        $hit = [Cap]::ColorCentre("$out\$name.png", 0, 120, $c[0], $c[1], $c[2], 14)
        if ($hit[1] -lt 300) { throw "The '$key' test icon was not found on the $style dock ($($hit[1]) matching pixels)." }
        $found += [pscustomobject]@{ X = $hit[0]; Y = 960 + $hit[2] }
    }
    if ([Math]::Abs($found[1].X - $found[0].X - 56) -gt 3 -or [Math]::Abs($found[2].X - $found[1].X - 56) -gt 3) { throw "The test icons are not on the dock's 56 px pitch: $(($found | ForEach-Object { $_.X }) -join ', ')" }
    @([pscustomobject]@{ X = $found[0].X - 56; Y = $found[0].Y }) + $found
}

# Null when the menu text in a still holds every expected row and none that is forbidden, else why not.
function Test-DockMenu($path, $v, $w, $h) {
    $text = Read-Ocr $path 0 0 $w $h
    foreach ($e in $v.Expect) { if ($text -notmatch [regex]::Escape($e)) { return "expected '$e' in the $($v.Name) menu, read '$text'" } }
    if ($v.Forbid -and $text -match $v.Forbid) { return "the $($v.Name) menu must not hold /$($v.Forbid)/, read '$text'" }
    return $null
}

# A click outside would raise the backdrop over the dock, so the next right-click replaces an open menu (a try that finds
# the old one still open fails its check and retries). Opens one slot's menu, captures it at rest, rests the pointer on the named row (never clicks it) and captures it again.
function Menu-Shots($style, $v, $slot) {
    $w = 600; $h = 520; $textH = 440
    $x0 = [Math]::Min([Math]::Max(0, $slot.X - 300), 1920 - $w); $y0 = 560
    $rest = "$($v.No)-$style-menu-$($v.Name)-rest"; $hover = "$($v.No)-$style-menu-$($v.Name)-hover"
    $why = ''
    for ($try = 0; $try -lt 3; $try++) {
        Park; Wait-Ms 700
        [Mouse07]::Right($slot.X, $slot.Y); Wait-Ms 800
        try { Shot $rest $x0 $y0 $w $h -Settle -NoRecord } catch { $why = $_.Exception.Message; continue }
        $why = Test-DockMenu "$out\$rest.png" $v $w $textH
        $row = if (-not $why) { Find-OcrLine "$out\$rest.png" 0 0 $w $textH ([regex]::Escape($v.Hover)) }
        if (-not $why -and -not $row) { $why = "no '$($v.Hover)' row to rest on" }
        if (-not $why) {
            [Mouse07]::Move(($x0 + $row.X), ($y0 + $row.Y)); Wait-Ms 500
            try { Shot $hover $x0 $y0 $w $h -Settle -NoRecord } catch { $why = $_.Exception.Message }
        }
        if (-not $why) { $why = Test-DockMenu "$out\$hover.png" $v $w $textH }
        if (-not $why) {
            $again = Find-OcrLine "$out\$hover.png" 0 0 $w $textH ([regex]::Escape($v.Hover))
            if (-not $again -or [Math]::Abs($again.Y - $row.Y) -gt 3) { $why = 'the menu moved between the rest and the hover still' }
        }
        if (-not $why) {
            # What the pointer's row painted: how many pixels changed and where (recorded, not judged here).
            $d = [Cap]::DiffBox("$out\$rest.png", "$out\$hover.png", 0, 0, $w, $textH, 12)
            $box = @{ hoverRow = $row.Text; hoverRowY = $row.Y; changedPixels = $d[0]; changedBox = @($d[1], $d[2], $d[3], $d[4]) }
            Add-Record $rest 'dock-menu' 'rest' $style "menu text ok: $($v.Expect -join ', ')"
            Add-Record $hover 'dock-menu' "hover: $($v.Hover)" $style 'menu text ok, pointer on row' $box
            Park; Wait-Ms 600
            return
        }
        Remove-Item -LiteralPath "$out\$rest.png", "$out\$hover.png" -ErrorAction SilentlyContinue
    }
    throw "Still '$rest' is not the $($v.Name) menu after 3 tries: $why"
}

try {
    # The test windows go on the test monitor, under the backdrop, without taking the keyboard focus.
    $at = "$($screen.Bounds.X + 300) $($screen.Bounds.Y + 200)"
    [void]$started.Add((Start-Process $hosts['one'] -ArgumentList "1 $at" -PassThru))
    [void]$started.Add((Start-Process $hosts['two'] -ArgumentList "2 $at" -PassThru))
    Wait-Ms 1500
    foreach ($p in $started) { if ($p.HasExited) { throw "A test window process exited ($($p.ExitCode))." } }
    foreach ($style in 'floating','attached') {
        $process = Start-Roqa 'timer' ($pins + @("dockstyle=$style")) "dock-$style"
        try {
            Control 'show-dock'; Park; Wait-Ms 1200
            $slots = @(Find-Slots $style)
            $folder = $slots[0]
            Shot "40-$style-folder-closed" 0 850 1920 230
            [Mouse07]::Move($folder.X, $folder.Y); Wait-Ms 200; Shot "41-$style-folder-hover" 0 760 1920 320
            Wait-Ms 1000; Shot "42-$style-folder-popover" 0 720 1920 360
            # The hover label is the window preview of the one-window test app, never an app of the owner's.
            Park; Wait-Ms 800; [Mouse07]::Move($slots[2].X, $slots[2].Y); Wait-Ms 750; Shot "43-$style-hover-label" 0 700 1920 380
            foreach ($v in $dockMenus) { Menu-Shots $style $v $slots[$v.Slot] }
        } finally {
            Stop-Roqa $process
        }
    }
} finally {
    # Only the processes started above: never a window or process of the owner's.
    foreach ($p in $started) { if (-not $p.HasExited) { $p.Kill() } }
}

Complete-Phase 'dock'
