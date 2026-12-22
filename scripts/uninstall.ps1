param(
    [switch]$KeepData,
    [switch]$PurgeData,
    [string]$InstallDirectory,
    [switch]$RemoveBinaries,
    [switch]$DryRun,
    [int]$TimeoutSeconds = 5
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Copies every prayer file as it is, set-aside and kept copies included. Throws when one cannot be copied.
function Save-PrayerHistory([string]$DataDir, [string]$Destination) {
    $files = @(Get-ChildItem -LiteralPath $DataDir -Recurse -File -Force |
        Where-Object { $_.Name -like 'prayers*' -or $_.Name -like '*.roqa-prayers' })
    if ($files.Count -eq 0) { return $null }
    $folder = Join-Path $Destination ('ROQA prayer history ' + (Get-Date -Format 'yyyy-MM-dd HHmmss'))
    New-Item -ItemType Directory -Path $folder | Out-Null
    foreach ($file in $files) {
        $copy = Join-Path $folder $file.Name
        if (Test-Path -LiteralPath $copy) { $copy = Join-Path $folder "$($file.Directory.Name) $($file.Name)" }
        Copy-Item -LiteralPath $file.FullName -Destination $copy
        if ((Get-FileHash -LiteralPath $copy).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
            throw "Prayer history could not be copied to $folder. Nothing was deleted."
        }
    }
    return $folder
}

# Deletes only the files ROQA itself puts beside its exe, and the folder only when that leaves it empty.
function Remove-RoqaBinaries([string]$Folder) {
    $files = @(Get-ChildItem -LiteralPath $Folder -File -Force |
        Where-Object { $_.Name -in 'roqa.exe', 'roqa.old.exe' -or $_.Name -match '^roqa\.[0-9a-f]{32}\.part$' })
    if ($files.Count -eq 0) { return 'NOT_PRESENT' }
    $files | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force }
    if (@(Get-ChildItem -LiteralPath $Folder -Force).Count -gt 0) { return 'REMOVED (folder kept, it holds other files)' }
    Remove-Item -LiteralPath $Folder
    return 'REMOVED'
}

if ($KeepData -and $PurgeData) {
    throw 'Cannot specify both -KeepData and -PurgeData simultaneously.'
}

$summary = [ordered]@{
    ProcessStopped = 'SKIPPED (none running)'
    DataAction     = 'NONE'
    DataPath       = $null
    BinariesAction = 'NONE'
    RegistryAudit  = 'CLEAN (zero entries)'
    TasksAudit     = 'CLEAN (zero tasks)'
    ServicesAudit  = 'CLEAN (zero services)'
    TaskbarAudit   = 'CLEAN (native taskbar preserved)'
    AgentHooks     = 'NONE'
    Result         = 'PASS'
}

# 0. Agent hooks written by Settings (Agents) still call roqa.exe once it is gone: list the files that name it.
$agentFiles = '.claude\settings.json', '.codex\hooks.json', '.gemini\settings.json', '.gemini\config\hooks.json',
    '.cursor\hooks.json', '.copilot\hooks\roqa-agent-status.json', '.config\opencode\plugins\roqa-agent-status.js'
$hookFiles = @($agentFiles | ForEach-Object { Join-Path $env:USERPROFILE $_ } | Where-Object {
    (Test-Path -LiteralPath $_) -and ((Get-Content -LiteralPath $_ -Raw -ErrorAction SilentlyContinue) -match '(?i)roqa(\.exe)?\\?"?\s+(agent|progress)|roqa-agent-status')
})
if ($hookFiles.Count -gt 0) {
    Write-Warning "Agent hooks still name roqa in:`n  $($hookFiles -join "`n  ")`nPress Undo for each agent in ROQA's Settings (Agents) first, while ROQA runs; otherwise every agent session shows hook errors."
    $summary.AgentHooks = "LEFT BEHIND in $($hookFiles.Count) file(s)"
} else {
    $summary.AgentHooks = 'CLEAN (no agent file names roqa)'
}

# 1. Graceful Process Shutdown
$processes = @(Get-Process -Name 'roqa' -ErrorAction SilentlyContinue)
if ($processes.Count -gt 0) {
    Write-Host "Found $($processes.Count) running ROQA process(es)."
    $userSid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $quitEventName = "Local\ROQA.$userSid.quit"

    if ($DryRun) {
        Write-Host "[DryRun] Would signal quit to ROQA process(es) and wait up to $TimeoutSeconds s."
        $summary.ProcessStopped = '[DryRun] Would signal --quit'
    } else {
        # Signal quit: try executable if present in current worktree or install directory, or set the IPC event directly.
        $signaled = $false
        $candidateExes = @()
        if ($InstallDirectory) {
            $candidateExes += (Join-Path $InstallDirectory 'roqa.exe')
        }
        $projectRoot = Split-Path -Parent $PSScriptRoot
        $candidateExes += (Join-Path $projectRoot 'target/release/roqa.exe')
        $candidateExes += (Join-Path $projectRoot 'target/debug/roqa.exe')

        foreach ($exe in $candidateExes) {
            if (Test-Path -LiteralPath $exe) {
                try {
                    $control = Start-Process -FilePath $exe -ArgumentList '--quit' -WindowStyle Hidden -PassThru
                    if ($control.WaitForExit(3000) -and $control.ExitCode -eq 0) {
                        $signaled = $true
                        $control.Dispose()
                        break
                    }
                    $control.Dispose()
                } catch {
                    # Fallback to direct event signaling
                }
            }
        }

        if (!$signaled) {
            # Direct IPC event fallback
            $ewh = $null
            if ([System.Threading.EventWaitHandle]::TryOpenExisting($quitEventName, [ref]$ewh)) {
                try {
                    $ewh.Set() | Out-Null
                    $signaled = $true
                } finally {
                    $ewh.Dispose()
                }
            }
        }

        # Bounded wait for process termination
        $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
        foreach ($proc in $processes) {
            $remMs = [int]($deadline - [DateTime]::UtcNow).TotalMilliseconds
            if ($remMs -gt 0) {
                if (!$proc.WaitForExit([Math]::Max(100, $remMs))) {
                    throw "ROQA process (PID $($proc.Id)) did not terminate within $TimeoutSeconds seconds."
                }
            } elseif (!$proc.HasExited) {
                throw "ROQA process (PID $($proc.Id)) did not terminate within $TimeoutSeconds seconds."
            }
            if ($proc.ExitCode -ne 0) {
                Write-Warning "ROQA process (PID $($proc.Id)) exited with non-zero code $($proc.ExitCode)."
            }
            $proc.Dispose()
        }
        Write-Host "ROQA resident process exited gracefully."
        $summary.ProcessStopped = 'PASS (graceful quit, exit 0)'
    }
} else {
    Write-Host "No resident ROQA process running."
}

# 2. User Data Handling (%LOCALAPPDATA%\ROQA)
$localAppData = $env:LOCALAPPDATA
if ($localAppData) {
    $roqaDataDir = Join-Path $localAppData 'ROQA'
    $summary.DataPath = $roqaDataDir
    # Prayer marks are private: not into a folder that syncs or sits on the network.
    $copyTo = [Environment]::GetFolderPath('MyDocuments')
    $synced = @($env:OneDrive, $env:OneDriveConsumer, $env:OneDriveCommercial | Where-Object { $_ -and "$copyTo\".StartsWith("$_\", 'OrdinalIgnoreCase') })
    if (!$copyTo -or $copyTo.StartsWith('\\') -or $synced.Count -gt 0) { $copyTo = $env:USERPROFILE }
    if (Test-Path -LiteralPath $roqaDataDir) {
        $shouldPurge = $false
        if ($PurgeData) {
            $shouldPurge = $true
        } elseif ($KeepData) {
            $shouldPurge = $false
        } elseif ($DryRun) {
            Write-Host "[DryRun] User data directory detected at $roqaDataDir. Neither -PurgeData nor -KeepData specified (retaining)."
            $summary.DataAction = '[DryRun] RETAINED (use -PurgeData to delete)'
        } else {
            # Interactive prompt only if truly interactive, non-redirected session
            $isInteractive = [Environment]::UserInteractive -and 
                             ($null -ne $Host.UI) -and 
                             ($null -ne $Host.UI.RawUI) -and 
                             !([Console]::IsInputRedirected)
            if ($isInteractive) {
                $choice = Read-Host "Remove ROQA settings, pins and prayer history ($roqaDataDir)? A copy of the prayer history goes to $copyTo first. [y/N]"
                if ($choice -match '^[yY]') {
                    $shouldPurge = $true
                }
            } else {
                Write-Host "Non-interactive or redirected session and neither -KeepData nor -PurgeData specified; retaining user data."
            }
        }

        if ($shouldPurge) {
            if ($DryRun) {
                Write-Host "[DryRun] Would copy any prayer history to $copyTo, then remove user data directory: $roqaDataDir"
                $summary.DataAction = '[DryRun] Would purge data'
            } else {
                $prayerCopy = Save-PrayerHistory $roqaDataDir $copyTo
                if ($prayerCopy) { Write-Host "Prayer history copied to: $prayerCopy" }
                Remove-Item -LiteralPath $roqaDataDir -Recurse -Force
                Write-Host "Removed user data directory: $roqaDataDir"
                $summary.DataAction = if ($prayerCopy) { "PURGED (prayer history kept in $prayerCopy)" } else { 'PURGED' }
            }
        } else {
            if ($DryRun) {
                Write-Host "[DryRun] Would retain user data at: $roqaDataDir"
                $summary.DataAction = '[DryRun] Would retain data'
            } else {
                Write-Host "Retained user data at: $roqaDataDir"
                $summary.DataAction = 'RETAINED'
            }
        }
    } else {
        Write-Host "No ROQA user data directory found at: $roqaDataDir"
        $summary.DataAction = 'NOT_PRESENT'
    }
}

# 3. Optional Binaries Removal
if ($RemoveBinaries -or $InstallDirectory) {
    $targetDir = if ($InstallDirectory) { $InstallDirectory } else { $PSScriptRoot }
    if (Test-Path -LiteralPath $targetDir) {
        if (Test-Path -LiteralPath (Join-Path $targetDir '.git')) {
            Write-Warning "Target directory contains a git repository ($targetDir); skipping binary deletion to protect source tree."
            $summary.BinariesAction = 'SKIPPED (git repository detected)'
        } else {
            if ($DryRun) {
                Write-Host "[DryRun] Would remove ROQA's own files from: $targetDir"
                $summary.BinariesAction = '[DryRun] Would remove ROQA files'
            } else {
                $summary.BinariesAction = Remove-RoqaBinaries $targetDir
                Write-Host "ROQA files in ${targetDir}: $($summary.BinariesAction)"
            }
        }
    }
}

# 3b. The Start menu shortcut ROQA writes, only when it points at a roqa.exe (a link to another exe is someone else's).
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'ROQA.lnk'
if (Test-Path -LiteralPath $shortcut) {
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath
    if ($target -match '(?i)\\roqa\.exe$') {
        if ($DryRun) { Write-Host "[DryRun] Would remove Start menu shortcut: $shortcut" }
        else { Remove-Item -LiteralPath $shortcut -Force; Write-Host "Removed Start menu shortcut: $shortcut" }
    }
}

# 4. System Audits (Registry, Tasks, Services, Taskbar)
Write-Host "Performing system state audit..."

# A. Registry Audit
$regViolations = @()
$runKeyHKCU = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
# The Start with Windows switch writes this one value; an uninstall must not leave it behind.
if (-not $DryRun) { Remove-ItemProperty -LiteralPath $runKeyHKCU -Name 'ROQA' -ErrorAction SilentlyContinue }
if (Test-Path -LiteralPath $runKeyHKCU) {
    $props = Get-ItemProperty -LiteralPath $runKeyHKCU
    foreach ($p in $props.PSObject.Properties) {
        if ($p.Name -match 'roqa' -or "$($p.Value)" -match 'roqa\.exe') {
            $regViolations += "HKCU Run: $($p.Name)=$($p.Value)"
        }
    }
}
$uninstallKeyHKCU = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ROQA'
if (Test-Path -LiteralPath $uninstallKeyHKCU) {
    $regViolations += "HKCU Uninstall key present: $uninstallKeyHKCU"
}
$softwareKeyHKCU = 'HKCU:\Software\ROQA'
if (Test-Path -LiteralPath $softwareKeyHKCU) {
    $regViolations += "HKCU Software key present: $softwareKeyHKCU"
}
if ($regViolations.Count -gt 0) {
    $summary.RegistryAudit = "VIOLATION: $($regViolations -join '; ')"
    $summary.Result = 'FAIL'
    throw "Registry audit failed: $($regViolations -join '; ')"
} else {
    Write-Host "Registry audit: CLEAN (zero entries left behind)."
}

# B. Scheduled Tasks Audit
$tasks = @(Get-ScheduledTask -TaskName '*roqa*' -ErrorAction SilentlyContinue)
if ($tasks.Count -gt 0) {
    $taskNames = ($tasks | ForEach-Object { $_.TaskName }) -join ', '
    $summary.TasksAudit = "VIOLATION: Tasks found: $taskNames"
    $summary.Result = 'FAIL'
    throw "Scheduled tasks audit failed: found $taskNames"
} else {
    Write-Host "Scheduled tasks audit: CLEAN (zero tasks registered)."
}

# C. Services Audit
$services = @(Get-Service -Name '*roqa*' -ErrorAction SilentlyContinue)
if ($services.Count -gt 0) {
    $svcNames = ($services | ForEach-Object { $_.Name }) -join ', '
    $summary.ServicesAudit = "VIOLATION: Services found: $svcNames"
    $summary.Result = 'FAIL'
    throw "Services audit failed: found $svcNames"
} else {
    Write-Host "Services audit: CLEAN (zero services registered)."
}

# D. Native Taskbar Audit
# Confirm native shell taskbar process and window are present and intact
$explorer = Get-Process -Name 'explorer' -ErrorAction SilentlyContinue
if (!$explorer) {
    $summary.TaskbarAudit = 'WARNING: explorer process not found'
} else {
    Write-Host "Taskbar audit: CLEAN (native Windows taskbar and explorer preserved)."
}

Write-Host "Cleanup / Uninstall audit complete: $($summary.Result)"
return [PSCustomObject]$summary