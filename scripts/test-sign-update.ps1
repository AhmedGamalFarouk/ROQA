# Uses only an ephemeral test key outside the repo. Never reads an owner's release key.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('roqa-sign-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$keyPath = Join-Path $testRoot 'test.key'
$exePath = Join-Path $testRoot 'roqa.exe'
try {
    & "$PSScriptRoot/sign-update.ps1" -NewKey -KeyFile $keyPath 6>$null
    $original = (Get-FileHash -LiteralPath $keyPath).Hash
    $refused = $false
    try { & "$PSScriptRoot/sign-update.ps1" -NewKey -KeyFile $keyPath 6>$null } catch { $refused = $true }
    if (!$refused -or (Get-FileHash -LiteralPath $keyPath).Hash -ne $original) { throw 'Existing key was not protected.' }
    [IO.File]::WriteAllBytes($exePath, [Text.Encoding]::ASCII.GetBytes('test executable bytes'))
    & "$PSScriptRoot/sign-update.ps1" -KeyFile $keyPath -Exe $exePath -Version 9.9.9 6>$null
    $manifestPath = Join-Path $testRoot 'roqa-update.txt'
    $manifest = [IO.File]::ReadAllText($manifestPath)
    $at = $manifest.IndexOf('sig ')
    $body = [Text.Encoding]::UTF8.GetBytes($manifest.Substring(0, $at))
    $signature = [Convert]::FromBase64String($manifest.Substring($at + 4).Trim())
    $key = [Security.Cryptography.CngKey]::Import([IO.File]::ReadAllBytes($keyPath), [Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
    try {
        $verifier = New-Object Security.Cryptography.ECDsaCng $key
        try {
            $verifier.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
            if ($signature.Length -ne 64 -or !$verifier.VerifyData($body, $signature)) { throw 'Manifest signature failed.' }
            $body[0] = $body[0] -bxor 1
            if ($verifier.VerifyData($body, $signature)) { throw 'Changed manifest passed.' }
        } finally { $verifier.Dispose() }
    } finally { $key.Dispose() }
    $sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $exePath).Hash.ToLowerInvariant()
    if (!$manifest.Contains("sha256 $sha`n") -or !$manifest.Contains("size $((Get-Item -LiteralPath $exePath).Length)`n")) { throw 'Manifest size or hash is wrong.' }
    [IO.File]::WriteAllBytes($exePath, [byte[]]@())
    $refused = $false
    try { & "$PSScriptRoot/sign-update.ps1" -KeyFile $keyPath -Exe $exePath -Version 9.9.9 6>$null } catch { $refused = $true }
    if (!$refused) { throw 'Empty executable was signed.' }
    Write-Host 'Signing self-check: PASS (test key, exact bytes, changed byte, size/hash, existing key, empty executable).'
} finally {
    # Only these known files in the unique scratch folder are removed, never recursively.
    foreach ($name in 'test.key', 'roqa.exe', 'roqa-update.txt') {
        Remove-Item -LiteralPath (Join-Path $testRoot $name) -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $testRoot
}
