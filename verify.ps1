param(
    [ValidateSet('Auto', 'Code', 'Docs', 'All')]
    [string]$Scope = 'Auto',
    [string]$BaseRef = 'HEAD',
    [switch]$PlanOnly,
    [switch]$SkipPublish
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$timer = [Diagnostics.Stopwatch]::StartNew()
$logDir = Join-Path $PSScriptRoot ("artifacts\verification\" + [DateTime]::Now.ToString('yyyyMMdd-HHmmss-fff'))
$steps = [Collections.Generic.List[object]]::new()
$stepIndex = 0
$totalSteps = 2

. "$PSScriptRoot\scripts\toolchain.ps1"

function Get-GitExe {
    if (Test-Path 'C:\Program Files\Git\cmd\git.exe') {
        return 'C:\Program Files\Git\cmd\git.exe'
    }
    $cmd = Get-Command git -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    throw 'git not found in C:\Program Files\Git\cmd\git.exe or PATH'
}

function Get-VerificationScope([string[]]$ChangedPaths) {
    if (-not $ChangedPaths -or $ChangedPaths.Count -eq 0) {
        return 'Docs'
    }
    $hasCodeOrBuild = @($ChangedPaths | Where-Object {
        $_ -match '\.(rs|toml|rc|manifest)$' -or
        $_ -match '^Cargo\.lock$' -or
        $_ -match '^(build-release\.ps1|scripts/)' -or
        $_ -match '^\.github/workflows/'
    }).Count -gt 0
    if ($hasCodeOrBuild) { return 'Code' }
    return 'Docs'
}

function Test-CargoReady {
    $null = Use-VnlToolchain
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    return $null -ne $cargo
}

function Invoke-Check([string]$Name, [string]$Executable, [string[]]$Arguments) {
    $script:stepIndex++
    $log = Join-Path $logDir "$Name.log"
    $stepTimer = [Diagnostics.Stopwatch]::StartNew()
    Write-Host "[$script:stepIndex/$totalSteps] $Name ..."
    $preference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & $Executable @Arguments *> $log
    $code = $LASTEXITCODE
    $ErrorActionPreference = $preference
    $elapsed = [math]::Round($stepTimer.Elapsed.TotalSeconds, 2)
    $steps.Add(@{ name = $Name; exitCode = $code; seconds = $elapsed; log = $log })
    if ($code -ne 0) {
        Write-Host "[$script:stepIndex/$totalSteps] $Name failed (${elapsed}s)"
        if (Test-Path -LiteralPath $log) {
            Get-Content -LiteralPath $log -Tail 35 | Write-Output
        }
        throw "$Name failed (exit $code)"
    }
    Write-Host "[$script:stepIndex/$totalSteps] $Name ok (${elapsed}s)"
}

function Test-PowerShellSyntax {
    $script:stepIndex++
    $stepTimer = [Diagnostics.Stopwatch]::StartNew()
    Write-Host "[$script:stepIndex/$totalSteps] ps-syntax ..."
    $psFiles = @(
        Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.ps1' -File
        if (Test-Path (Join-Path $PSScriptRoot 'scripts')) {
            Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'scripts') -Filter '*.ps1' -File
        }
        if (Test-Path (Join-Path $PSScriptRoot '.agents\hooks')) {
            Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot '.agents\hooks') -Filter '*.ps1' -File
        }
    )
    $errors = @()
    foreach ($file in $psFiles) {
        $tokens = $null
        $parseErrors = $null
        [void][System.Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$tokens, [ref]$parseErrors)
        if ($parseErrors -and $parseErrors.Count -gt 0) {
            foreach ($err in $parseErrors) {
                $errors += "$($file.Name):$($err.Extent.StartLineNumber): $($err.Message)"
            }
        }
    }
    $elapsed = [math]::Round($stepTimer.Elapsed.TotalSeconds, 2)
    if ($errors.Count -gt 0) {
        Write-Host "[$script:stepIndex/$totalSteps] ps-syntax failed (${elapsed}s)"
        $errors | Write-Output
        throw 'PowerShell syntax check failed'
    }
    Write-Host "[$script:stepIndex/$totalSteps] ps-syntax ok (${elapsed}s, $($psFiles.Count) files)"
}

Push-Location $PSScriptRoot
try {
    New-Item -ItemType Directory -Force $logDir | Out-Null
    $gitExe = Get-GitExe
    $paths = @(& $gitExe -c core.safecrlf=false diff --name-only --no-renames $BaseRef -- 2> "$logDir\discovery.log")
    if ($LASTEXITCODE -ne 0) { throw "Cannot compare with $BaseRef" }
    $paths += @(& $gitExe ls-files --others --exclude-standard 2>> "$logDir\discovery.log")
    if ($LASTEXITCODE -ne 0) { throw 'Cannot list untracked files' }

    if ($Scope -eq 'Auto') {
        $Scope = Get-VerificationScope $paths
    }
    $willBuild = $Scope -in @('Code', 'All')
    $willPublish = $Scope -eq 'All' -and -not $SkipPublish
    $hasCargo = if ($willBuild) { Test-CargoReady } else { $false }
    $totalSteps = 2 + $(if ($willBuild) { 3 } else { 0 }) + $(if ($willPublish) { 1 } else { 0 })

    if ($PlanOnly) {
        Write-Output "Scope: $Scope; build: $willBuild; publish: $willPublish; cargo: $hasCargo"
        Write-Output 'Real GUI: required only for changed visuals/Win32 behavior; see docs/TESTING.md.'
        exit 0
    }

    Invoke-Check 'diff' $gitExe @('diff', '--check', $BaseRef, '--')
    Test-PowerShellSyntax

    if ($willBuild) {
        if (-not $hasCargo) {
            throw 'Rust ツールチェーンが見つかりません。先に .\scripts\setup-toolchain.ps1 を実行してください。'
        }
        $cargo = (Get-Command cargo).Source
        Invoke-Check 'cargo-fmt' $cargo @('fmt', '--all', '--', '--check')
        Invoke-Check 'cargo-clippy' $cargo @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
        Invoke-Check 'cargo-test' $cargo @('test', '--workspace', '--locked')
        if ($willPublish) {
            $publishOut = Join-Path $logDir 'publish'
            $shell = (Get-Process -Id $PID).Path
            Invoke-Check 'publish' $shell @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$PSScriptRoot\build-release.ps1", '-OutputDirectory', $publishOut)
        }
    }

    $totalSec = [math]::Round($timer.Elapsed.TotalSeconds, 2)
    Write-Host "Verification passed (Scope=$Scope, ${totalSec}s)"
} finally {
    Pop-Location
}
