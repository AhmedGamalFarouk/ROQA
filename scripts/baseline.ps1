# The memory and CPU baseline: ROQA at idle on one and on every monitor, in Classic (no glass) and Liquid glass.
# Leave the mouse and keyboard alone while it runs (about 13 minutes): each run waits for 15 quiet seconds, and one
# that input stops is tried again. 160 s is the shortest sample whose CPU reading measure-idle.ps1 can judge.
# -Playback measures the same set with music playing instead: start a track first; only the sound source is yours to run.
param([string]$EvidenceDirectory = 'artifacts/baseline', [ValidateRange(30, 3600)][int]$SampleSeconds = 160, [switch]$Playback, [switch]$DryRun)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -Namespace RoqaBaseline -Name Native -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] struct LastInputInfo { public uint Size, Time; }
[DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInputInfo info);
public static uint QuietMilliseconds() {
    LastInputInfo info = new LastInputInfo(); info.Size = (uint)Marshal.SizeOf(info);
    if (!GetLastInputInfo(ref info)) throw new System.InvalidOperationException("GetLastInputInfo failed.");
    return unchecked((uint)System.Environment.TickCount - info.Time);
}
'@
$scenario = if ($Playback) { 'media' } else { 'idle' }
$rows = foreach ($theme in 'classic', 'liquid-glass') {
    foreach ($all in $false, $true) {
        $folder = "$EvidenceDirectory/$theme-$(if ($all) { 'all-screens' } else { 'one-screen' })"
        $run = @{ SkipBuild = $true; Scenario = $scenario; Theme = $theme; AllMonitors = $all; SampleSeconds = $SampleSeconds; EvidenceDirectory = $folder; DryRun = $DryRun }
        if ($Playback) { $run.Note = 'Music playing in another app, no input' }
        if ($DryRun) { & "$PSScriptRoot/measure-idle.ps1" @run | Out-Host; continue }
        for ($try = 1; ; $try++) {
            while ([RoqaBaseline.Native]::QuietMilliseconds() -lt 15000) { Start-Sleep -Seconds 1 }
            try { & "$PSScriptRoot/measure-idle.ps1" @run | Out-Host; break }
            catch { if ($try -ge 5 -or $_.Exception.Message -notmatch 'user input') { throw } }
        }
        $seen = Get-Content -Raw -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) "$folder/$scenario-roqa-r1.json") | ConvertFrom-Json
        [pscustomobject]@{ Theme = $theme; Screens = $seen.Profile.Screens; PrivateMB = [Math]::Round($seen.PrivateBytesEnd / 1MB, 1)
            CpuMsPerSecond = [Math]::Round($seen.CpuMillisecondsPerSecond, 2); WakesPerSecond = [Math]::Round($seen.WakeProxyContextSwitchesPerSecond, 1); Verdict = $seen.CpuVerdict }
    }
}
$rows | Format-Table -AutoSize
