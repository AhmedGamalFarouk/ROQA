# Release side of the update notice (src/update.rs). The owner runs this; ROQA never publishes releases.
#
# Once:   ./scripts/sign-update.ps1 -NewKey -KeyFile D:\keys\roqa-update.key
#         Makes one ECDSA P-256 key pair, writes the private key to -KeyFile and prints the public key as the
#         `PUBLIC_KEY` bytes to paste into src/update.rs. Keep the key file off this repo and off synced folders.
# Each release:
#         ./scripts/sign-update.ps1 -KeyFile D:\keys\roqa-update.key -Exe target\release\roqa.exe -Version 0.2.0
#         Writes roqa-update.txt (version, size, SHA-256, download URL, signature) next to -Exe. Upload it and the
#         exe, named roqa.exe, as assets of the release tagged v<Version>.
param(
    [Parameter(Mandatory = $true)][string]$KeyFile,
    [switch]$NewKey,
    [string]$Exe = '',
    [ValidatePattern('^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$')][string]$Version = '',
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')][string]$Repo = 'AhmedGamalFarouk/ROQA'
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$projectRoot = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$keyPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($KeyFile)
if ($keyPath.StartsWith($projectRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw "Keep the key outside the repo ($projectRoot)."
}
if ($NewKey) {
    if (Test-Path -LiteralPath $keyPath) { throw "$keyPath already exists; a new key would orphan every release signed with it." }
    # ECDsaCng creates an ephemeral exportable key; no named CNG key is left on the machine.
    $generator = New-Object Security.Cryptography.ECDsaCng 256
    $key = $generator.Key
    try {
        $file = [IO.File]::Open($keyPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            $private = $key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
            $file.Write($private, 0, $private.Length)
        } finally { $file.Dispose() }
        $public = $key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
    } finally { $key.Dispose(); $generator.Dispose() }
    # The blob is an 8-byte header, then X and Y.
    $bytes = ($public[8..71] | ForEach-Object { '0x{0:x2}' -f $_ }) -join ', '
    Write-Host "Private key written to $keyPath. Paste this into src/update.rs as PUBLIC_KEY:"
    Write-Host "const PUBLIC_KEY: [u8; 64] = [$bytes];"
    return
}
if (!$Exe -or !$Version) { throw 'Signing needs -Exe and -Version.' }
$exePath = (Resolve-Path -LiteralPath $Exe).Path
$size = (Get-Item -LiteralPath $exePath).Length
if ($size -lt 1 -or $size -gt 16MB) { throw 'ROQA requires an update between 1 byte and 16 MB.' }
$sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $exePath).Hash.ToLowerInvariant()
$url = "https://github.com/$Repo/releases/download/v$Version/roqa.exe"
$body = "roqa-update 1`nversion $Version`nsize $size`nsha256 $sha`nurl $url`n"
$key = [Security.Cryptography.CngKey]::Import([IO.File]::ReadAllBytes($keyPath), [Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
try {
    if ($key.Algorithm -ne [Security.Cryptography.CngAlgorithm]::ECDsaP256) { throw 'The update key must be ECDSA P-256.' }
    $signer = New-Object Security.Cryptography.ECDsaCng $key
    try {
        $signer.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
        # IEEE P1363 (r then s, 64 bytes) over the exact bytes of the lines above, as src/update.rs checks it.
        $signature = [Convert]::ToBase64String($signer.SignData([Text.Encoding]::UTF8.GetBytes($body)))
    } finally { $signer.Dispose() }
} finally { $key.Dispose() }
$out = Join-Path (Split-Path -Parent $exePath) 'roqa-update.txt'
[IO.File]::WriteAllText($out, "${body}sig $signature`n", (New-Object Text.UTF8Encoding $false))
Write-Host "Wrote $out for ROQA $Version ($size bytes)."
