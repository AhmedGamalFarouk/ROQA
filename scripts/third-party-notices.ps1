# Writes assets/THIRD-PARTY-NOTICES.txt from the licence files of every crate in the Windows build, the Rust standard
# library, the bundled fonts, the adhkar database and the city list. With -Check it writes nothing and fails when the file is out of date.
param([switch]$Check)
. "$PSScriptRoot/toolchain.ps1"
$out = Join-Path $script:RoqaRoot 'assets/THIRD-PARTY-NOTICES.txt'

function Read-Text([string]$Path) { return ([IO.File]::ReadAllText($Path) -replace "`r`n?", "`n").Trim() }

$tree = @(Invoke-RoqaToolchain {
    $ErrorActionPreference = 'Continue'
    & "$env:CARGO_HOME/bin/cargo.exe" tree --locked --target x86_64-pc-windows-msvc --edges normal --prefix none --format '{p}|{l}'
    if ($LASTEXITCODE -ne 0) { throw "cargo tree failed with exit code $LASTEXITCODE." }
})
$packages = @($tree | ForEach-Object { ($_ -replace ' \(\*\)$', '') } | Where-Object { $_ -and $_ -notmatch '^roqa v' } | Sort-Object -Unique)
$registry = @(Get-ChildItem -LiteralPath (Join-Path $script:RoqaRoot '.tools/cargo/registry/src') -Directory)[0].FullName
$licences = @(Get-ChildItem -Path (Join-Path $script:RoqaRoot '.tools/rustup/toolchains/*/share/doc/rust/licenses/*.txt'))
function Get-Standard([string]$Id) { return Read-Text (@($licences | Where-Object Name -eq "$Id.txt")[0].FullName) }

# Licence text -> the works it covers, in the order first met.
$texts = [ordered]@{}
function Add-Notice([string]$Work, [string]$Text) {
    if (!$texts.Contains($Text)) { $texts[$Text] = New-Object Collections.Generic.List[string] }
    $texts[$Text].Add($Work)
}

foreach ($line in $packages) {
    $package, $licence = $line -split '\|', 2
    if ($package -notmatch '^(\S+) v(\S+)') { throw "Unexpected package line: $line" }
    $name, $version = $Matches[1], $Matches[2]
    $folder = Join-Path $registry "$name-$version"
    if (!(Test-Path -LiteralPath $folder)) { throw "No source for $name $version. Run a build first." }
    $files = @(Get-ChildItem -LiteralPath $folder -File | Where-Object { $_.Name -match '(?i)^(licen[sc]e|copying|copyright|notice|unlicense)' -and $_.Name -notmatch 'GPL' })
    # A choice of licences needs only one: MIT, the shortest, where the crate offers it.
    if ($licence -match ' OR |/' -and @($files | Where-Object Name -match 'MIT').Count -gt 0) { $files = @($files | Where-Object Name -notmatch '(?i)apache|zlib|bsd') }
    if ($files.Count -gt 0) {
        foreach ($file in $files) { Add-Notice "$name $version ($licence)" (Read-Text $file.FullName) }
        continue
    }
    # The crate ships no licence file: the standard text of the licence it names, with its authors.
    $toml = Read-Text (Join-Path $folder 'Cargo.toml')
    $authors = if ($toml -match '(?s)\nauthors = \[(.*?)\]') { ($Matches[1] -replace '["\n]|<[^>]*>', '' -replace '\s+', ' ' -replace ' ,', ',').Trim(' ', ',') } else { "The $name authors" }
    $text = switch -Regex ($licence) {
        'Apache-2\.0' { Get-Standard 'Apache-2.0'; break }
        '^MIT$' { (Get-Standard 'MIT') -replace '<year> <copyright holders>', $authors; break }
        '^BSL-1\.0$' { Read-Text (@(Get-ChildItem -Path "$registry/error-code-*/LICENSE")[0].FullName); break }
        default { throw "$name $version ships no licence file, and '$licence' has no standard text here." }
    }
    Add-Notice "$name $version ($licence), by $authors" $text
}
Add-Notice 'The Rust standard library (MIT OR Apache-2.0)' ((Get-Standard 'MIT') -replace '<year> <copyright holders>', 'The Rust Project contributors')
foreach ($font in @(@('Amiri', 'OFL-Amiri.txt'), @('Amiri Quran', 'OFL-AmiriQuran.txt'), @('Aref Ruqaa', 'OFL-ArefRuqaa.txt'), @('Noto Naskh Arabic', 'OFL-NotoNaskhArabic.txt'))) {
    Add-Notice "The $($font[0]) font (OFL-1.1)" (Read-Text (Join-Path $script:RoqaRoot "assets/fonts/$($font[1])"))
}
Add-Notice 'The Seen Arabic adhkar database (MIT)' (Read-Text (Join-Path $script:RoqaRoot 'assets/adhkar/seen-arabic/LICENSE'))
Add-Notice 'The GeoNames city list (CC BY 4.0)' 'Cities, countries and time zones: GeoNames, https://www.geonames.org. Licence: https://creativecommons.org/licenses/by/4.0/. ROQA shortened and repacked them.'

$rule = '=' * 78
$body = New-Object Text.StringBuilder
[void]$body.Append("ROQA uses the open-source work below. Each notice names what it covers.`n")
foreach ($entry in $texts.GetEnumerator()) {
    [void]$body.Append("`n$rule`n$(@($entry.Value | Sort-Object -Unique) -join "`n")`n$rule`n`n$($entry.Key)`n")
}
$text = $body.ToString()
if ($Check) {
    if (!(Test-Path -LiteralPath $out) -or ([IO.File]::ReadAllText($out) -replace "`r`n", "`n") -cne $text) {
        throw 'assets/THIRD-PARTY-NOTICES.txt is out of date. Run scripts/third-party-notices.ps1.'
    }
    Write-Host "Third-party notices: PASS ($($packages.Count) crates, $($texts.Count) texts)."
} else {
    [IO.File]::WriteAllText($out, $text, (New-Object Text.UTF8Encoding $false))
    Write-Host "Wrote $out ($($packages.Count) crates, $($texts.Count) texts, $($text.Length) characters)."
}
