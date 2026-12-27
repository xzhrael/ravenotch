$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    cargo build --release --locked --target-dir $target
    if ($LASTEXITCODE) { throw 'Build failed. The running Ravenotch was left open.' }

    $binary = Join-Path $target 'release\ravenotch.exe'
    $preview = New-Item -ItemType Directory -Force -Path "$PSScriptRoot\dist\preview"
    $exe = Join-Path $preview.FullName 'Ravenotch.exe'
    Copy-Item -LiteralPath $binary -Destination "$exe.new"
    Copy-Item -LiteralPath "$PSScriptRoot\assets\fonts\OFL.txt" -Destination "$($preview.FullName)\Inter-OFL.txt"
    Copy-Item -Path "$PSScriptRoot\assets\*-MIT.txt" -Destination $preview.FullName

    $session = (Get-Process -Id $PID).SessionId
    $running = Get-Process -Name Ravenotch -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session -and $_.MainWindowTitle -eq 'Ravenotch' }
    foreach ($app in $running) {
        if (!$app.HasExited -and (!$app.CloseMainWindow() -or !$app.WaitForExit(8000))) {
            throw "Ravenotch (PID $($app.Id)) did not close normally."
        }
    }
    Move-Item -LiteralPath "$exe.new" -Destination $exe -Force
    $new = Start-Process -FilePath $exe -WorkingDirectory $preview.FullName -PassThru
    if ($new.WaitForExit(1500)) { throw "Ravenotch exited during startup: $($new.ExitCode)" }
    $new | Select-Object Id, Path
} finally {
    Pop-Location
}
