[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^r\d+$')][string]$Round,
    [string[]]$Only = @(),
    [switch]$SkipEyes,
    [switch]$DryRun,
    # Runs the checks against deliberate lies (swapped page, wrong state); the round holds only selfcheck.txt.
    [switch]$SelfCheck
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
$exe = Join-Path $root 'target\release\roqa.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "target\release\roqa.exe missing. Build it first." }
$head = (& git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or -not $head) { throw 'Unable to read git HEAD.' }
$hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
$bytes = (Get-Item -LiteralPath $exe).Length
$phases = @('matrix', 'dock', 'eyes', 'extra')
$selected = @()
if ($Only.Count -eq 0) { $selected = $phases }
else {
    $requested = @($Only | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ })
    $unknown = @($requested | Where-Object { $_ -notin $phases } | Select-Object -Unique)
    if ($unknown.Count) { throw "Unknown phase(s): $($unknown -join ', '). Choose matrix,dock,eyes,extra." }
    $selected = @($phases | Where-Object { $_ -in $requested })
}
if ($SkipEyes) { $selected = @($selected | Where-Object { $_ -ne 'eyes' }) }
if ($SelfCheck) { $selected = @('extra') }
$outDir = Join-Path $root "cook\stills\$Round"

# What a round was captured on: the tools, the screen and the fixture. A round satisfies a request only on the same key.
$toolFiles = @(Get-ChildItem -LiteralPath $PSScriptRoot -File | Where-Object { $_.Extension -in '.ps1', '.cs' } | Sort-Object Name) + @(Get-Item -LiteralPath (Join-Path $root 'tests\NativeProbe.cs'), (Join-Path $root 'scripts\monitor.ps1'))
$toolHash = (Get-FileHash -InputStream ([IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes((($toolFiles | ForEach-Object { "$($_.Name):$((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash)" }) -join ';')))) -Algorithm SHA256).Hash
$capHash = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'Cap.cs') -Algorithm SHA256).Hash
$probeHash = (Get-FileHash -LiteralPath (Join-Path $root 'tests\NativeProbe.cs') -Algorithm SHA256).Hash
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
if (-not ('NativeProbe' -as [type])) { Add-Type -Path (Join-Path $root 'tests\NativeProbe.cs') -ReferencedAssemblies System.Drawing }
if (-not ('Cap' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'Cap.cs') -ReferencedAssemblies System.Drawing }
[NativeProbe]::EnablePhysicalPixels()
. (Join-Path $root 'scripts\monitor.ps1')
$testScreen = Get-TestScreen
$monitor = "$($testScreen.DeviceName) $($testScreen.Bounds.X),$($testScreen.Bounds.Y) $($testScreen.Bounds.Width)x$($testScreen.Bounds.Height)"
$dpi = [int][Win]::MonitorDpi(($testScreen.Bounds.X + 10), ($testScreen.Bounds.Y + 10))
$highContrast = [Windows.Forms.SystemInformation]::HighContrast
$fixtureLine = (Select-String -LiteralPath (Join-Path $PSScriptRoot 'capture-lib.ps1') -Pattern '^\s*\$lines = @\(' | Select-Object -First 1).Line
$fixture = (Get-FileHash -InputStream ([IO.MemoryStream]::new([Text.Encoding]::UTF8.GetBytes($fixtureLine))) -Algorithm SHA256).Hash.Substring(0, 16)
$key = [ordered]@{ gitHead = $head; exeSha256 = $hash; toolHash = $toolHash; capSha256 = $capHash; probeSha256 = $probeHash; dpi = $dpi; monitor = $monitor; highContrast = [bool]$highContrast; fixture = $fixture }

if ($DryRun) {
    Write-Host "Dry run: would capture $Round using existing exe ($bytes B, SHA256 $hash) at HEAD $head."
    Write-Host "Phases: $($selected -join ', ')"
    Write-Host "Reuse key: dpi $dpi, monitor $monitor, high contrast $([bool]$highContrast), fixture $fixture, tools $($toolHash.Substring(0, 12)), Cap.cs $($capHash.Substring(0, 12)), NativeProbe.cs $($probeHash.Substring(0, 12))."
    Write-Host 'No processes will be stopped or started.'
    exit 0
}

if (-not $SelfCheck) {
    $existing = Get-ChildItem -LiteralPath (Join-Path $root 'cook\stills') -Directory -ErrorAction Stop | ForEach-Object {
        $file = Join-Path $_.FullName 'provenance.json'
        if (Test-Path -LiteralPath $file) {
            # A record without manifestPassed (an older format) never matches; every field of the key must match,
            # and the files must still hold the digests recorded when the manifest passed.
            try {
                $record = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
                $same = $record.manifestPassed -eq $true -and @($selected | Where-Object { $_ -notin $record.phases }).Count -eq 0
                foreach ($k in $key.Keys) { if ($same -and $record.$k -ne $key[$k]) { $same = $false } }
                if ($same) { foreach ($f in $record.files) { if ($same -and (Get-FileHash -LiteralPath (Join-Path $_.FullName $f.name) -Algorithm SHA256 -ErrorAction SilentlyContinue).Hash -ne $f.sha256) { $same = $false } } }
                if ($same) { $_ }
            } catch { return }
        }
    }
    if ($existing) {
        Write-Host "Existing round $($existing[0].Name) has this git HEAD, exe SHA256, tools, screen, fixture and all requested phases, and its manifest passed; skipping capture."
        exit 0
    }
}
if (Test-Path -LiteralPath $outDir) { throw "Round $Round already exists without matching evidence for this request. Choose a new round number." }

New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$prov = [ordered]@{ gitHead = $head; exeSha256 = $hash; bytes = $bytes; capturedUtc = [DateTime]::UtcNow.ToString('o'); phases = $selected }
$backdrop = $null
$oldPhase = $env:ROQA_CAPTURE_PHASE
$oldDir = $env:ROQA_CAPTURE_DIR
$oldErrorAction = $ErrorActionPreference
try {
    if (Get-Process roqa -ErrorAction SilentlyContinue) {
        $quit = Start-Process -FilePath $exe -ArgumentList '--quit' -WindowStyle Hidden -PassThru
        if (-not $quit.WaitForExit(6000)) { throw 'ROQA quit command timed out.' }
    }
    Get-Process roqa,nusa -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    $backdropErr = Join-Path $outDir 'backdrop.err'
    $backdrop = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-STA','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'backdrop.ps1')) -WindowStyle Hidden -PassThru -RedirectStandardError $backdropErr
    Start-Sleep -Milliseconds 1000
    $env:ROQA_CAPTURE_PHASE = $Round
    $env:ROQA_CAPTURE_DIR = $outDir
    foreach ($phase in $selected) {
        Write-Host "Starting phase: $phase"
        $script = Join-Path $PSScriptRoot "capture-$phase.ps1"
        if ($SelfCheck) { & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script -SelfCheck }
        else { & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script }
        if ($LASTEXITCODE -ne 0) { throw "Phase '$phase' failed with exit code $LASTEXITCODE" }
    }
    if ($SelfCheck) {
        Write-Host "Self-check complete: $(Join-Path $outDir 'selfcheck.txt')"
    } else {
        # Every phase must have written a passed manifest whose records still match their files.
        foreach ($phase in $selected) {
            $manifestPath = Join-Path $outDir "manifest-$phase.json"
            if (-not (Test-Path -LiteralPath $manifestPath)) { throw "Phase '$phase' wrote no manifest." }
            $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
            if ($manifest.passed -ne $true) { throw "Phase '$phase' manifest did not pass." }
            foreach ($record in $manifest.records) {
                $stillPath = Join-Path $outDir "$($record.name).png"
                if (-not (Test-Path -LiteralPath $stillPath)) { throw "Manifest still missing: $($record.name)" }
                if ((Get-FileHash -LiteralPath $stillPath -Algorithm SHA256).Hash -ne $record.sha256) { throw "Still changed after its check: $($record.name)" }
            }
        }
        $files = Get-ChildItem -LiteralPath $outDir -Recurse -File | Where-Object { $_.Name -notin @('INDEX.md','provenance.json','backdrop.err') -and $_.FullName -notmatch '\\private\\' } | Sort-Object FullName
        $rows = @("# $Round capture index", '', "Captured UTC: $($prov.capturedUtc). Git HEAD: ``$head``. Exe SHA256: ``$hash`` ($bytes B).", "Screen: $monitor, $dpi dpi, high contrast $([bool]$highContrast). Every phase manifest passed.", '', "## Captured stills ($($files.Count) files)", '', '| File | Size (bytes) | SHA-256 |', '|---|---:|---|')
        $digests = @()
        foreach ($file in $files) {
            $relative = $file.FullName.Substring($outDir.Length).TrimStart('\','/') -replace '\\','/'
            $sha = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
            $rows += "| $relative | $($file.Length) | $sha |"
            $digests += [pscustomobject]@{ name = $relative; sha256 = $sha }
        }
        [IO.File]::WriteAllLines((Join-Path $outDir 'INDEX.md'), $rows, (New-Object Text.UTF8Encoding $false))
        # The provenance is written last: its manifestPassed marker means every check above held.
        foreach ($k in $key.Keys) { $prov[$k] = $key[$k] }
        $prov['files'] = $digests
        $prov['manifestPassed'] = $true
        $prov | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $outDir 'provenance.json') -Encoding UTF8
    }
    if (-not $SelfCheck) { Write-Host "Capture complete: $outDir" }
} finally {
    $ErrorActionPreference = 'Continue'
    if (Get-Process roqa -ErrorAction SilentlyContinue) {
        $quit = Start-Process -FilePath $exe -ArgumentList '--quit' -WindowStyle Hidden -PassThru
        [void]$quit.WaitForExit(6000)
        Get-Process roqa -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    }
    if ($backdrop -and -not $backdrop.HasExited) {
        $backdrop.CloseMainWindow() | Out-Null
        if (-not $backdrop.WaitForExit(3000)) { $backdrop.Kill() }
    }
    Get-Process nusa -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    & (Join-Path $root 'scripts\run.ps1') start
    $nusaApp = Get-StartApps | Where-Object Name -eq 'Nusa' | Select-Object -First 1
    if ($nusaApp) { Start-Process explorer.exe -ArgumentList "shell:AppsFolder\$($nusaApp.AppID)" -WindowStyle Hidden }
    if ($null -eq $oldPhase) { Remove-Item Env:\ROQA_CAPTURE_PHASE -ErrorAction SilentlyContinue } else { $env:ROQA_CAPTURE_PHASE = $oldPhase }
    if ($null -eq $oldDir) { Remove-Item Env:\ROQA_CAPTURE_DIR -ErrorAction SilentlyContinue } else { $env:ROQA_CAPTURE_DIR = $oldDir }
    $ErrorActionPreference = $oldErrorAction
}
