# Local verification: the same steps as CI, to run before every push.
#   .\scripts\check.ps1            format, clippy, tests
#   .\scripts\check.ps1 -Release   also the release build
param([switch]$Release)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$steps = @(
    @{ Name = 'Format'; Cmd = { cargo fmt --check } },
    @{ Name = 'Clippy'; Cmd = { cargo clippy --all-targets --locked -- -D warnings } },
    @{ Name = 'Tests';  Cmd = { cargo test --locked } }
)
if ($Release) {
    $steps += @{ Name = 'Release build'; Cmd = { cargo build --release --locked } }
}

foreach ($step in $steps) {
    Write-Host "==> $($step.Name)" -ForegroundColor Cyan
    & $step.Cmd
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $($step.Name)" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}
Write-Host 'check: OK' -ForegroundColor Green
