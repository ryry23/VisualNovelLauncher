param(
    [string]$OutputDirectory = "$PSScriptRoot\publish"
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\scripts\toolchain.ps1"
$null = Use-VnlToolchain

$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    throw 'cargo が見つかりません。先に .\scripts\setup-toolchain.ps1 を実行してください。'
}

& $cargo.Source build --release --locked --package vnl-bin --manifest-path "$PSScriptRoot\Cargo.toml"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $PSScriptRoot 'target\release\VisualNovelLauncher.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    throw "ビルド成果物が見つかりません: $exe"
}

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
Copy-Item -LiteralPath $exe -Destination $OutputDirectory -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE') -Destination $OutputDirectory -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'README.md') -Destination $OutputDirectory -Force

Write-Host "Published to: $OutputDirectory"
