param([string]$Compiler)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $root
try {
    $paths = @($env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME, $root) | Where-Object { $_ }
    $flags = foreach ($path in $paths) {
        "--remap-path-prefix=$path=/build"
        "--remap-path-prefix=$($path.Replace('\','/'))=/build"
    }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked --target-dir target/package
    if ($LASTEXITCODE) { throw 'Release build failed.' }

    $bytes = [IO.File]::ReadAllBytes("$root\target\package\release\ravenotch.exe")
    $text = [Text.Encoding]::ASCII.GetString($bytes).Replace([string][char]0, '').Replace('\','/')
    foreach ($path in $paths) {
        if ($text.IndexOf($path.Replace('\','/'), [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw 'A local build path remains in the executable.'
        }
    }
    if (!$Compiler) {
        $Compiler = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
                      "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
            Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
    if (!$Compiler) { throw 'Specify the path to ISCC.exe with -Compiler.' }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([0-9.]+)"$').Matches[0].Groups[1].Value
    & $Compiler "/DAppVersion=$version" packaging\Ravenotch.iss
    if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
    Get-FileHash "dist\Ravenotch-$version-Setup-x64.exe" -Algorithm SHA256
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
