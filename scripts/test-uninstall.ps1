# Tests only the two functions that delete or copy files, in a scratch folder. Running uninstall.ps1 itself would
# stop this user's ROQA and remove its shortcut and startup entry.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ast = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/uninstall.ps1", [ref]$null, [ref]$null)
$functions = $ast.FindAll({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)
foreach ($function in $functions) { . ([scriptblock]::Create($function.Extent.Text)) }
$root = Join-Path ([IO.Path]::GetTempPath()) ('roqa-uninstall-test-' + [Guid]::NewGuid().ToString('N'))
function Assert([bool]$Condition, [string]$Message) { if (!$Condition) { throw "Uninstall self-check: $Message" } }
function Write-Test([string]$Path, [string]$Text = 'x') {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Path) | Out-Null
    [IO.File]::WriteAllText($Path, $Text)
}
try {
    $part = 'roqa.' + ('a' * 32) + '.part'
    foreach ($name in 'roqa.exe', 'roqa.old.exe', $part, 'thesis.docx', 'photos\one.jpg', 'movie.part') { Write-Test "$root\downloads\$name" }
    $result = Remove-RoqaBinaries "$root\downloads"
    $left = @(Get-ChildItem -LiteralPath "$root\downloads" -Recurse -File | ForEach-Object Name | Sort-Object)
    Assert ($result -like 'REMOVED (folder kept*' -and "$left" -eq 'movie.part one.jpg thesis.docx') "a shared folder lost files: $left"
    Write-Test "$root\own\roqa.exe"
    Assert ((Remove-RoqaBinaries "$root\own") -eq 'REMOVED' -and !(Test-Path "$root\own")) 'its own folder stayed'
    Write-Test "$root\other\readme.txt"
    Assert ((Remove-RoqaBinaries "$root\other") -eq 'NOT_PRESENT' -and (Test-Path "$root\other\readme.txt")) 'a folder without ROQA changed'

    New-Item -ItemType Directory -Path "$root\documents" | Out-Null
    foreach ($name in 'store.roqa', 'prayers.roqa', 'prayers.roqa.bad', 'kept 1.roqa-prayers', 'old\prayers.roqa') { Write-Test "$root\data\$name" $name }
    $folder = Save-PrayerHistory "$root\data" "$root\documents"
    $copied = @(Get-ChildItem -LiteralPath $folder -File | ForEach-Object { [IO.File]::ReadAllText($_.FullName) } | Sort-Object)
    Assert (($copied -join '|') -eq 'kept 1.roqa-prayers|old\prayers.roqa|prayers.roqa|prayers.roqa.bad') "copied: $($copied -join '|')"
    Write-Test "$root\empty\store.roqa"
    Assert ($null -eq (Save-PrayerHistory "$root\empty" "$root\documents")) 'a copy was made of nothing'
    $refused = $false
    try { Save-PrayerHistory "$root\data" "$root\data\store.roqa" | Out-Null } catch { $refused = $true }
    Assert $refused 'a failed copy did not stop the purge'
    Write-Host 'Uninstall self-check: PASS (shared folder, own folder, unrelated folder, prayer copies, failed copy).'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
