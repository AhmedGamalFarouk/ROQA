# Every page, menu and card ROQA's tests draw, against the set kept last. "keep" once a look is right; "check" after a
# change names each picture that is no longer the same and puts it beside the kept one in artifacts/pictures/changed.
param([Parameter(Mandatory = $true)][ValidateSet('keep', 'check')][string]$Action)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$folder = Join-Path (Split-Path -Parent $PSScriptRoot) 'artifacts/pictures'
$kept, $now, $changed = 'kept', 'now', 'changed' | ForEach-Object { Join-Path $folder $_ }
if ($Action -eq 'check' -and !(Test-Path -LiteralPath $kept)) { throw 'No pictures are kept yet: run scripts/pictures.ps1 keep first.' }
foreach ($old in $now, $changed) { if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force } }
New-Item -ItemType Directory -Force -Path $now | Out-Null
$prior = $env:ROQA_STILLS
try {
    $env:ROQA_STILLS = $now
    & "$PSScriptRoot/cargo.ps1" -CargoArguments @('test', '--locked', '--quiet')
} finally { $env:ROQA_STILLS = $prior }
if ($Action -eq 'keep') {
    if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force }
    Move-Item -LiteralPath $now -Destination $kept
    Write-Host "$(@(Get-ChildItem -LiteralPath $kept).Count) pictures kept."
    return
}
$before, $after = foreach ($set in $kept, $now) {
    $hashes = @{}
    foreach ($file in Get-ChildItem -LiteralPath $set -Filter *.bmp) { $hashes[$file.BaseName] = (Get-FileHash -LiteralPath $file.FullName).Hash }
    $hashes
}
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force -Path $changed | Out-Null
$same = 0
foreach ($name in @($before.Keys) + @($after.Keys) | Sort-Object -Unique) {
    if (!$after.ContainsKey($name)) { Write-Host "gone     $name" }
    elseif (!$before.ContainsKey($name)) { Write-Host "new      $name" }
    elseif ($before[$name] -eq $after[$name]) { $same++ }
    else {
        Write-Host "changed  $name"
        $left, $right = foreach ($set in $kept, $now) { New-Object System.Drawing.Bitmap (Join-Path $set "$name.bmp") }
        $pair = New-Object System.Drawing.Bitmap ($left.Width + 16 + $right.Width), ([Math]::Max($left.Height, $right.Height))
        $canvas = [System.Drawing.Graphics]::FromImage($pair)
        $canvas.DrawImage($left, 0, 0, $left.Width, $left.Height)
        $canvas.DrawImage($right, $left.Width + 16, 0, $right.Width, $right.Height)
        $pair.Save((Join-Path $changed "$name.png"))
        foreach ($used in $canvas, $pair, $left, $right) { $used.Dispose() }
    }
}
Write-Host "$same of $($after.Count) pictures are the same as the kept ones."
