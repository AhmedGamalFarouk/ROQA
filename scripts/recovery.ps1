# Recovery matrix: hides the Windows taskbar with ROQA, ends ROQA in each way, and checks that Windows gives the
# taskbar back as it was. The taskbar is hidden on every monitor for a few seconds per case; ROQA itself runs on the
# test monitor only, from a private copy of the store. No click or key is sent.
#   quit, kill, tree        ROQA quits, is killed, is killed with its process tree
#   stranded                ROQA and its watcher both die (as in a power cut), then ROQA starts with the switch off
#   explorer-quit/-kill     Explorer restarts while the taskbar is hidden, then ROQA quits or is killed
#   explorer-down           ROQA is killed while Explorer is not running
#   sleep, monitor          a person does the step when asked (needs a console), then ROQA quits
# The explorer-* cases close every open folder window, so they run only when named in -Case.
# The 15 second trial needs clicks in Settings: it is not covered here (unit tests: src/host/taskbar_trial.rs).
param([ValidateSet('quit', 'kill', 'tree', 'stranded', 'explorer-quit', 'explorer-kill', 'explorer-down', 'sleep', 'monitor')][string[]]$Case = @('quit', 'kill', 'tree', 'stranded'),
    [string]$EvidenceDirectory = 'artifacts/recovery')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$executable = (Resolve-Path -LiteralPath (Join-Path $projectRoot 'target/release/roqa.exe')).Path
if (Get-Process roqa -ErrorAction SilentlyContinue) { throw 'ROQA is already running. Quit it first: ./scripts/run.ps1 quit' }
. "$PSScriptRoot/monitor.ps1"
Add-Type -Namespace RoqaRecovery -Name Native -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] struct AppBar { public uint Size; public System.IntPtr Window; public uint Message, Edge; public Box Area; public System.IntPtr Param; }
[DllImport("shell32.dll")] static extern System.UIntPtr SHAppBarMessage(uint message, ref AppBar data);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern System.IntPtr FindWindowEx(System.IntPtr parent, System.IntPtr after, string name, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr window);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr window, out Box box);
[DllImport("user32.dll")] static extern System.IntPtr WindowFromPoint(Spot point);
[DllImport("user32.dll")] static extern System.IntPtr GetAncestor(System.IntPtr window, uint flags);
[DllImport("user32.dll")] static extern System.IntPtr SetThreadDpiAwarenessContext(System.IntPtr context);
public static void PhysicalPixels() { SetThreadDpiAwarenessContext(new System.IntPtr(-4)); }
public static uint State() { AppBar data = new AppBar(); data.Size = (uint)Marshal.SizeOf(data); return (uint)SHAppBarMessage(4, ref data); }
public static System.IntPtr[] Bars() {
    var found = new System.Collections.Generic.List<System.IntPtr>();
    foreach (string name in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" })
        for (var bar = FindWindowEx(System.IntPtr.Zero, System.IntPtr.Zero, name, null); bar != System.IntPtr.Zero; bar = FindWindowEx(System.IntPtr.Zero, bar, name, null)) found.Add(bar);
    return found.ToArray();
}
[DllImport("user32.dll")] static extern System.IntPtr GetShellWindow();
// Watches the bars for `milliseconds`: { longest time one showed, how long one has been showing at the end, 1 if one showed before Explorer had a shell window }.
public static int[] Watch(int milliseconds) {
    var clock = System.Diagnostics.Stopwatch.StartNew();
    long since = -1; int longest = 0, early = 0;
    while (clock.ElapsedMilliseconds < milliseconds) {
        bool visible = false;
        foreach (var bar in Bars()) visible |= IsWindowVisible(bar);
        if (!visible) since = -1;
        else {
            if (since < 0) since = clock.ElapsedMilliseconds;
            longest = System.Math.Max(longest, (int)(clock.ElapsedMilliseconds - since));
            if (GetShellWindow() == System.IntPtr.Zero) early = 1;
        }
        System.Threading.Thread.Sleep(5);
    }
    return new[] { longest, since < 0 ? 0 : (int)(clock.ElapsedMilliseconds - since), early };
}
// The top-level window a click in the middle of `window` would reach.
public static bool Clickable(System.IntPtr window) {
    Box box; Spot spot;
    if (!GetWindowRect(window, out box)) return false;
    spot.X = (box.Left + box.Right) / 2; spot.Y = (box.Top + box.Bottom) / 2;
    return GetAncestor(WindowFromPoint(spot), 2) == window;
}
'@
[RoqaRecovery.Native]::PhysicalPixels()

function Read-Bars {
    $bars = @([RoqaRecovery.Native]::Bars())
    [ordered]@{ State = [RoqaRecovery.Native]::State(); Bars = $bars.Count
        Visible = @($bars | Where-Object { [RoqaRecovery.Native]::IsWindowVisible($_) }).Count
        Clickable = @($bars | Where-Object { [RoqaRecovery.Native]::Clickable($_) }).Count }
}
# Polls until $Test holds; returns the seconds it took, or throws with the last taskbar reading.
function Wait-For([string]$What, [scriptblock]$Test, [int]$Seconds = 15) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while (!(& $Test)) {
        if ($clock.Elapsed.TotalSeconds -gt $Seconds) { throw "$What did not happen in $Seconds s: $(Read-Bars | ConvertTo-Json -Compress)" }
        Start-Sleep -Milliseconds 50
    }
    [Math]::Round($clock.Elapsed.TotalSeconds, 2)
}
function Test-Hidden { $now = Read-Bars; $now.Bars -gt 0 -and $now.Visible -eq 0 }
function Test-Back { $now = Read-Bars; $now.Bars -eq $before.Bars -and $now.Visible -eq $before.Visible -and $now.State -eq $before.State -and $now.Clickable -ge $before.Clickable }
function Stop-Explorer { Get-Process explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session | Stop-Process -Force }
function Start-Explorer {
    # Winlogon usually starts it again by itself; a second start would only open a folder window.
    try { [void](Wait-For 'Explorer coming back by itself' { [RoqaRecovery.Native]::Bars().Count -gt 0 } 8) }
    catch { Start-Process explorer.exe; [void](Wait-For 'Explorer starting' { [RoqaRecovery.Native]::Bars().Count -gt 0 } 30) }
}

$evidence = [IO.Path]::GetFullPath((Join-Path $projectRoot $EvidenceDirectory))
New-Item -ItemType Directory -Force -Path $evidence | Out-Null
$session = [System.Diagnostics.Process]::GetCurrentProcess().SessionId
$windows = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$personal = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$before = Read-Bars
if ($before.Bars -eq 0 -or $before.Visible -ne $before.Bars) { throw "The Windows taskbar is not showing now, so nothing can be compared: $($before | ConvertTo-Json -Compress)" }
$realLocalAppData = $env:LOCALAPPDATA
$results = @()
try {
    $env:LOCALAPPDATA = New-TestProfile (Join-Path $evidence 'profile')
    $store = Join-Path $env:LOCALAPPDATA 'ROQA/store.roqa'
    $mark = Join-Path $env:LOCALAPPDATA 'ROQA/taskbar.roqa'
    Remove-Item -LiteralPath $mark -ErrorAction SilentlyContinue
    # ROQA rewrites the store, so each case starts from this copy with the taskbar hidden.
    $lines = @(Get-Content -LiteralPath $store | Where-Object { $_ -ne 'end' -and $_ -notmatch '^hidetaskbar=' }) + 'hidetaskbar=1' + 'end'
    $theme = "$($lines | Where-Object { $_ -match '^theme=' })"
    foreach ($name in $Case) {
        $result = [ordered]@{ Case = $name; Status = 'FAIL'; HideSeconds = $null; RestoreSeconds = $null; NewBarShownMs = $null; NewBarBeforeShell = $null; Error = $null }
        $roqa = $null
        try {
            [IO.File]::WriteAllLines($store, $lines, (New-Object Text.UTF8Encoding $false))
            $roqa = Start-Process -FilePath $executable -WindowStyle Hidden -PassThru
            [void]$roqa.Handle
            $result.HideSeconds = Wait-For 'Hiding the taskbar' { Test-Hidden }
            Start-Sleep -Seconds 2 # past the start, where Explorer can show a bar again
            if (!(Test-Hidden)) { throw 'The taskbar came back while ROQA was hiding it.' }
            if ($name -in 'explorer-quit', 'explorer-kill') {
                Stop-Explorer; Start-Explorer
                # A flash is expected: Explorer shows each new bar, then ROQA hides it. One still showing at the end is not.
                $seen = [RoqaRecovery.Native]::Watch(8000)
                $result.NewBarShownMs = $seen[0]; $result.NewBarBeforeShell = [bool]$seen[2]
                if ($seen[1] -gt 500) { throw "The new taskbar was left showing for $($seen[1]) ms while ROQA was hiding it." }
            }
            if ($name -eq 'sleep') { [void](Read-Host 'Put the PC to sleep, wake it, sign in, then press Enter') }
            if ($name -eq 'monitor') { [void](Read-Host 'Unplug a monitor, wait 5 seconds, plug it back in, wait 5 seconds, then press Enter') }
            if ($name -in 'sleep', 'monitor') { [void](Wait-For 'Hiding the taskbar again' { Test-Hidden }) }
            if ($name -eq 'explorer-down') { Stop-Explorer }
            if ($name -like '*kill' -or $name -eq 'explorer-down') { $roqa.Kill() }
            elseif ($name -eq 'stranded') {
                Get-Process roqa | Stop-Process -Force
                Start-Sleep -Seconds 1
                if (!(Test-Path -LiteralPath $mark)) { throw 'taskbar.roqa was not kept.' }
                [IO.File]::WriteAllLines($store, ($lines -replace '^hidetaskbar=1$', 'hidetaskbar=0'), (New-Object Text.UTF8Encoding $false))
                $roqa = Start-Process -FilePath $executable -WindowStyle Hidden -PassThru
                $result.RestoreSeconds = Wait-For 'The next start putting the taskbar back' { Test-Back }
                & $executable --quit | Out-Null
            }
            elseif ($name -eq 'tree') { & taskkill.exe /PID $roqa.Id /T /F | Out-Null }
            else { & $executable --quit | Out-Null }
            if ($name -eq 'explorer-down') { Start-Explorer }
            $back = Wait-For 'The taskbar coming back as it was' { Test-Back }
            if ($null -eq $result.RestoreSeconds) { $result.RestoreSeconds = $back }
            [void](Wait-For 'ROQA and its watcher ending' { !(Get-Process roqa -ErrorAction SilentlyContinue) })
            if (Test-Path -LiteralPath $mark) { throw 'taskbar.roqa was left behind.' }
            $result.Status = 'PASS'
        }
        catch { $result.Error = $_.Exception.Message }
        finally {
            if ($roqa -and !$roqa.HasExited) { $roqa.Kill() }
            Get-Process roqa -ErrorAction SilentlyContinue | Stop-Process -Force
            if (!([RoqaRecovery.Native]::Bars().Count)) { Start-Explorer }
            # The watcher's own command puts the first state back, so one failed case never spoils the next.
            if (!(Test-Back)) { Start-Process -FilePath $executable -ArgumentList '--taskbar', '0', $before.State -WindowStyle Hidden -Wait }
        }
        $results += $result
        Write-Host "$($name): $($result.Status) $($result.Error)"
    }
}
finally {
    $env:LOCALAPPDATA = $realLocalAppData
    $path = Join-Path $evidence ((Get-Date -Format 'yyyyMMdd-HHmmss') + '.json')
    [ordered]@{ Utc = [DateTime]::UtcNow.ToString('o'); WindowsBuild = "$($windows.CurrentBuild).$($windows.UBR)"
        RoqaCommit = "$(& git -C $projectRoot rev-parse --short HEAD)$(if (& git -C $projectRoot status --porcelain -- src Cargo.toml Cargo.lock) { '+changes' })"
        BinarySha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $executable).Hash
        RoqaTheme = $theme; WindowsLightTheme = [bool]$personal.SystemUsesLightTheme
        Displays = @([Windows.Forms.Screen]::AllScreens | ForEach-Object { "$($_.DeviceName) $($_.Bounds) primary=$($_.Primary)" })
        Before = $before; After = Read-Bars; Results = $results } | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 $path
    Write-Host "Saved to $path."
}
if (@($results | Where-Object { $_.Status -ne 'PASS' }).Count) { exit 1 }
