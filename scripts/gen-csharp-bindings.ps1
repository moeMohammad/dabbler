<#
.SYNOPSIS
    Builds `downloader_ffi.dll` and generates C# UniFFI bindings for Windows (WinUI 3).

.DESCRIPTION
    Strictly enforces the pinned `uniffi` (=0.32.2) <-> `uniffi-bindgen-cs` (v0.12.1+v0.32.2)
    pair documented in `docs/specs/FFI_CONTRACT.md`, compiles `crates/downloader-ffi` as a
    Windows cdylib, generates `DownloaderCore.cs`, and copies `downloader_ffi.dll` into
    `apps/windows/src/UniversalDownloader/Native/`.

.PARAMETER Profile
    Cargo build profile: `Release` (default) or `Debug`.

.PARAMETER Target
    Rust target triple (default: `x86_64-pc-windows-msvc`). Pass `aarch64-pc-windows-msvc`
    for Windows ARM64, or an empty string to use the host default target.

.PARAMETER SkipBindgenInstall
    Do not run `cargo install` if `uniffi-bindgen-cs` is missing; fail with instructions instead.
#>
[CmdletBinding()]
param(
    [ValidateSet("Release", "Debug")]
    [string]$Profile = "Release",

    [string]$Target = "x86_64-pc-windows-msvc",

    [switch]$SkipBindgenInstall
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

# Strict UniFFI <-> uniffi-bindgen-cs version pin (see docs/specs/FFI_CONTRACT.md).
$PinnedUniffiVersion = "0.32.2"
$BindgenCsVersion = "0.12.1"
$BindgenCsTag = "v$BindgenCsVersion+v$PinnedUniffiVersion"
$BindgenCsRepo = "https://github.com/NordSecurity/uniffi-bindgen-cs"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$RootCargoToml = Join-Path $RepoRoot "Cargo.toml"
$UniffiConfig = Join-Path $RepoRoot "crates/downloader-ffi/uniffi.toml"
$NativeOutDir = Join-Path $RepoRoot "apps/windows/src/UniversalDownloader/Native"

# Guardrail: verify Cargo.toml still matches the pinned UniFFI version.
$CargoTomlText = Get-Content -Raw -Path $RootCargoToml
if ($CargoTomlText -notmatch "uniffi\s*=\s*`"=$PinnedUniffiVersion`"") {
    throw "Root Cargo.toml uniffi pin does not match expected '=$PinnedUniffiVersion'. Update docs/specs/FFI_CONTRACT.md and scripts/gen-csharp-bindings.ps1 together."
}

function Ensure-BindgenCs {
    $cmd = Get-Command "uniffi-bindgen-cs" -ErrorAction SilentlyContinue
    $needsInstall = $null -eq $cmd

    if (-not $needsInstall) {
        $verOutput = (& uniffi-bindgen-cs --version 2>&1) | Out-String
        if ($verOutput -notmatch [regex]::Escape($BindgenCsVersion)) {
            Write-Warning "Found uniffi-bindgen-cs ($($verOutput.Trim())), expected $BindgenCsVersion (tag $BindgenCsTag)."
            $needsInstall = $true
        }
    }

    if ($needsInstall) {
        if ($SkipBindgenInstall) {
            throw "uniffi-bindgen-cs ($BindgenCsTag) is not installed. Run: cargo install --locked --git $BindgenCsRepo --tag $BindgenCsTag uniffi-bindgen-cs"
        }

        Write-Host "==> Installing uniffi-bindgen-cs pinned to $BindgenCsTag..."
        & cargo install --locked --force --git $BindgenCsRepo --tag $BindgenCsTag uniffi-bindgen-cs
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to install uniffi-bindgen-cs from $BindgenCsRepo ($BindgenCsTag)."
        }
    }
}

Ensure-BindgenCs

$ProfileDir = if ($Profile -eq "Release") { "release" } else { "debug" }
$CargoArgs = @("build", "-p", "downloader-ffi", "--lib")
if ($Profile -eq "Release") {
    $CargoArgs += "--release"
}
if (-not [string]::IsNullOrWhiteSpace($Target)) {
    $CargoArgs += @("--target", $Target)
}

Push-Location $RepoRoot
try {
    Write-Host "==> Building downloader_ffi.dll (Profile: $Profile, Target: $(if ($Target) { $Target } else { 'host' }))..."
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $TargetDir = if ([string]::IsNullOrWhiteSpace($Target)) {
        Join-Path $RepoRoot "target/$ProfileDir"
    } else {
        Join-Path $RepoRoot "target/$Target/$ProfileDir"
    }

    $DllPath = Join-Path $TargetDir "downloader_ffi.dll"
    if (-not (Test-Path $DllPath)) {
        throw "Expected DLL not found at $DllPath"
    }

    New-Item -ItemType Directory -Force -Path $NativeOutDir | Out-Null

    $TempBindgenDir = Join-Path ([System.IO.Path]::GetTempPath()) ("ud-cs-bindgen-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $TempBindgenDir | Out-Null
    try {
        Write-Host "==> Generating C# UniFFI bindings via uniffi-bindgen-cs ($BindgenCsTag)..."
        & uniffi-bindgen-cs --library $DllPath --config $UniffiConfig --out-dir $TempBindgenDir
        if ($LASTEXITCODE -ne 0) {
            throw "uniffi-bindgen-cs failed with exit code $LASTEXITCODE"
        }

        $GeneratedCsFiles = @(Get-ChildItem -Path $TempBindgenDir -Filter "*.cs" -File)
        if ($GeneratedCsFiles.Count -eq 0) {
            throw "uniffi-bindgen-cs produced no .cs files in $TempBindgenDir"
        }

        $PrimaryCs = $GeneratedCsFiles | Where-Object { $_.BaseName -match "downloader" } | Select-Object -First 1
        if ($null -eq $PrimaryCs) {
            $PrimaryCs = $GeneratedCsFiles[0]
        }

        $DestCs = Join-Path $NativeOutDir "DownloaderCore.cs"
        $GeneratedHeader = "// <auto-generated />`r`n#pragma warning disable`r`n#nullable enable`r`n"
        $GeneratedBody = Get-Content -Raw -Path $PrimaryCs.FullName
        [System.IO.File]::WriteAllText(
            $DestCs,
            $GeneratedHeader + $GeneratedBody,
            (New-Object System.Text.UTF8Encoding($false)))

        $DestDll = Join-Path $NativeOutDir "downloader_ffi.dll"
        Copy-Item -Force -Path $DllPath -Destination $DestDll

        $PdbPath = Join-Path $TargetDir "downloader_ffi.pdb"
        if (Test-Path $PdbPath) {
            Copy-Item -Force -Path $PdbPath -Destination (Join-Path $NativeOutDir "downloader_ffi.pdb")
        }

        Write-Host "==> Done!"
        Write-Host "    C# bindings: $DestCs"
        Write-Host "    Native DLL:  $DestDll"
    } finally {
        if (Test-Path $TempBindgenDir) {
            Remove-Item -Recurse -Force $TempBindgenDir
        }
    }
} finally {
    Pop-Location
}
