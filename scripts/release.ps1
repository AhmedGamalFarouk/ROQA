# Prepares a version for people: builds, signs, and puts roqa.exe on GitHub as a draft only the owner can see.
# The owner publishes it with the Publish button on GitHub; this script never does.
# First raise `version` in Cargo.toml (and Cargo.lock), run verify.ps1, commit and push main. Then:
#         ./scripts/release.ps1 -Notes <a text file with what is new>
param(
    [Parameter(Mandatory = $true)][string]$Notes,
    [string]$KeyFile = "$env:LOCALAPPDATA\ROQA\keys\update-p256.key"
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\release\roqa.exe'
$notesPath = (Resolve-Path -LiteralPath $Notes).Path

git -C $root fetch --quiet origin
if ($LASTEXITCODE -ne 0) { throw 'Could not reach GitHub.' }
$commit = git -C $root rev-parse HEAD
if ($commit -ne (git -C $root rev-parse origin/main)) { throw 'Release only what is pushed to main.' }
if (git -C $root status --porcelain --untracked-files=no) { throw 'Commit or undo the changed files first.' }

& "$PSScriptRoot\cargo.ps1" build --locked --release
$version = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
$tag = "v$version"
$releases = gh release list --repo AhmedGamalFarouk/ROQA --limit 1000 --json tagName | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Could not read the releases on GitHub.' }
if (@($releases | ForEach-Object { $_.tagName }) -contains $tag) { throw "$tag is already on GitHub. Raise the version in Cargo.toml." }

# Signed with any other key, every installed ROQA would silently refuse the update.
$key = [Security.Cryptography.CngKey]::Import([IO.File]::ReadAllBytes($KeyFile), [Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob)
try { $public = $key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob) } finally { $key.Dispose() }
$bytes = ($public[8..71] | ForEach-Object { '0x{0:x2}' -f $_ }) -join ','
if (!([IO.File]::ReadAllText("$root\src\update.rs") -replace '\s', '').Contains($bytes)) { throw 'This key does not match PUBLIC_KEY in src/update.rs.' }
& "$PSScriptRoot\sign-update.ps1" -KeyFile $KeyFile -Exe $exe -Version $version

gh release create $tag $exe (Join-Path $root 'target\release\roqa-update.txt') --repo AhmedGamalFarouk/ROQA --draft --target $commit --title "ROQA $version" --notes-file $notesPath
if ($LASTEXITCODE -ne 0) { throw 'GitHub did not take the draft.' }
