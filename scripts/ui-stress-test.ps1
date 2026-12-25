<#
.SYNOPSIS
    Builds Dabbler (Windows WinUI 3) and executes the automated live UI stress test suite
    across window sizes, aspect ratios, sidebar modes (closed/overlay/inline), disclosures,
    themes, and SettingsDialog.
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\ui-stress-test.ps1
    powershell -ExecutionPolicy Bypass -File scripts\ui-stress-test.ps1 -Configuration Release -OutputDir .\ui-stress-out
#>
[CmdletBinding()]
param(
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug",
    [string]$RuntimeIdentifier = "win-x64",
    [string]$OutputDir = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$csproj = Join-Path $repoRoot "apps\windows\src\UniversalDownloader\UniversalDownloader.csproj"

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $env:TEMP "dabbler-ui-stress"
}

if (-not $SkipBuild) {
    Write-Host "==> Building Dabbler ($Configuration / $RuntimeIdentifier)..." -ForegroundColor Cyan
    & dotnet build $csproj -c $Configuration -r $RuntimeIdentifier --self-contained true
    if ($LASTEXITCODE -ne 0) {
        throw "dotnet build failed with exit code $LASTEXITCODE"
    }
}

$exePath = Join-Path $repoRoot "apps\windows\src\UniversalDownloader\bin\$Configuration\net8.0-windows10.0.19041.0\$RuntimeIdentifier\Dabbler.exe"
if (-not (Test-Path $exePath)) {
    $exePath = Join-Path $repoRoot "apps\windows\src\UniversalDownloader\bin\x64\$Configuration\net8.0-windows10.0.19041.0\$RuntimeIdentifier\Dabbler.exe"
}
if (-not (Test-Path $exePath)) {
    throw "Could not locate built Dabbler.exe at expected path: $exePath"
}

New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
# Remove only the reports of an earlier run: the folder may hold other files. Screenshots are overwritten.
foreach ($name in "report.json", "report.md", "crash.txt") {
    $oldReport = Join-Path $OutputDir $name
    if (Test-Path -LiteralPath $oldReport) {
        Remove-Item -LiteralPath $oldReport -Force
    }
}

Write-Host "==> Launching live UI stress test suite..." -ForegroundColor Cyan
Write-Host "    Binary : $exePath"
Write-Host "    Output : $OutputDir"

# Start-Process doesn't quote arguments, and a trailing backslash would escape the closing quote.
$quotedOutputDir = '"' + ($OutputDir -replace '\\+$', '$0$0') + '"'
$proc = Start-Process -FilePath $exePath -ArgumentList @("--ui-stress-test", $quotedOutputDir) -PassThru -Wait
$exitCode = $proc.ExitCode

$crashFile = Join-Path $OutputDir "crash.txt"
if (Test-Path $crashFile) {
    Write-Host "==> CRASH DETECTED:" -ForegroundColor Red
    Get-Content $crashFile
    exit 1
}

$reportMd = Join-Path $OutputDir "report.md"
if (Test-Path $reportMd) {
    Write-Host ""
    Get-Content -Encoding UTF8 $reportMd
    Write-Host ""
    Write-Host "Screenshots saved to: $(Join-Path $OutputDir 'screenshots')" -ForegroundColor Cyan
} else {
    Write-Host "==> No report.md was generated (exit code: $exitCode)." -ForegroundColor Red
    exit 1
}

exit $exitCode
