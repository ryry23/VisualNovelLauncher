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
        $_ -match '\.(cs|csproj|sln)$' -or
        $_ -match '^build-release\.ps1$' -or
        $_ -match '^\.github/workflows/'
    }).Count -gt 0
    if ($hasCodeOrBuild) { return 'Code' }
    return 'Docs'
}

function Test-DotNet8Sdk {
    $dotnet = Get-Command dotnet -ErrorAction SilentlyContinue
    if (-not $dotnet) { return $false }
    $preference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $sdks = @(& $dotnet.Source --list-sdks 2>$null)
    $code = $LASTEXITCODE
    $ErrorActionPreference = $preference
    if ($code -ne 0) { return $false }
    return (@($sdks | Where-Object { $_ -match '^8\.' }).Count -gt 0)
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
            Get-Content -LiteralPath $log -Tail 25 | Write-Output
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
    $hasSdk = if ($willBuild) { Test-DotNet8Sdk } else { $false }
    $totalSteps = 2 + $(if ($willBuild) { 1 } else { 0 }) + $(if ($willPublish) { 1 } else { 0 })

    if ($PlanOnly) {
        Write-Output "Scope: $Scope; build: $willBuild; publish: $willPublish; dotnet8-sdk: $hasSdk"
        Write-Output 'Real GUI: required only for changed visuals/Win32 behavior; see docs/TESTING.md.'
        exit 0
    }

    Invoke-Check 'diff' $gitExe @('diff', '--check', $BaseRef, '--')
    Test-PowerShellSyntax

    if ($willBuild) {
        if (-not $hasSdk) {
            throw '.NET 8 SDK が見つかりません。ローカルでビルド検証できないため、GitHub Actions (build.yml) で検証してください。'
        }
        $dotnet = (Get-Command dotnet).Source
        Invoke-Check 'dotnet-build' $dotnet @('build', 'VisualNovelLauncher.csproj', '-c', 'Release')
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
