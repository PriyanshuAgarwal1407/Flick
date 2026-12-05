# Build a runnable Windows x64 folder + Setup.exe (Inno) + install/uninstall helpers.
# Usage: powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
# Optional: -SkipFetch to reuse vendor/libmpv; -SkipBuild to only assemble dist/;
#           -SkipInstaller to skip Flick-Setup-*-x64.exe

param(
    [switch]$SkipFetch,
    [switch]$SkipBuild,
    [switch]$SkipInstaller,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

function Read-WorkspaceVersion {
    $toml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
    if ($toml -match '(?m)^\s*version\s*=\s*"([^"]+)"') {
        return $Matches[1]
    }
    throw "Could not read workspace version from Cargo.toml"
}

function Find-ISCC {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        (Join-Path $env:LOCALAPPDATA "Temp\inno-setup-6.7.3\ISCC.exe")
    )
    foreach ($path in $candidates) {
        if ($path -and (Test-Path $path)) {
            return $path
        }
    }
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }
    return $null
}

$VendorDll = Join-Path $Root "vendor\libmpv\libmpv-2.dll"
$OutDir = if ($OutputDir) { $OutputDir } else { Join-Path $Root "dist\flick-win-x64" }
# Honor CARGO_TARGET_DIR (e.g. Cursor sandbox cache); else workspace target/.
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root "target" }
$ReleaseExe = Join-Path $TargetDir "release\flick.exe"
$Version = Read-WorkspaceVersion
$DistRoot = Split-Path -Parent $OutDir
if (-not $DistRoot) { $DistRoot = Join-Path $Root "dist" }

if (-not $SkipFetch) {
    if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
        throw "Node.js is required to fetch libmpv (node scripts/fetch-libmpv.mjs)."
    }
    Write-Host "Fetching libmpv…"
    node (Join-Path $Root "scripts\fetch-libmpv.mjs")
}

if (-not (Test-Path $VendorDll)) {
    throw "Missing $VendorDll — run without -SkipFetch, or place libmpv-2.dll there."
}

$Ico = Join-Path $Root "packages\brand\flick.ico"
if (-not (Test-Path $Ico)) {
    Write-Host "Building Windows icon from brand PNG…"
    node (Join-Path $Root "scripts\make-ico.mjs")
}

if (-not $SkipBuild) {
    Write-Host "Building release flick.exe…"
    cargo build --package flick --release
}

if (-not (Test-Path $ReleaseExe)) {
    throw "Missing $ReleaseExe — build failed or -SkipBuild without a prior release build."
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item -Force $ReleaseExe (Join-Path $OutDir "flick.exe")
Copy-Item -Force $VendorDll (Join-Path $OutDir "libmpv-2.dll")

$Lgpl = Join-Path $Root "vendor\libmpv\LICENSE.LGPL"
if (Test-Path $Lgpl) {
    Copy-Item -Force $Lgpl (Join-Path $OutDir "LICENSE.LGPL")
}
Copy-Item -Force (Join-Path $Root "LICENSE") (Join-Path $OutDir "LICENSE")
Copy-Item -Force (Join-Path $Root "README.md") (Join-Path $OutDir "README.md")

# Script-based install / uninstall (portable fallback + Settings → Apps).
Copy-Item -Force (Join-Path $Root "scripts\install-windows.ps1") (Join-Path $OutDir "Install.ps1")
Copy-Item -Force (Join-Path $Root "scripts\uninstall-windows.ps1") (Join-Path $OutDir "Uninstall.ps1")

# Keep version strings in the copied install script in sync with Cargo.toml.
$InstallPs1 = Join-Path $OutDir "Install.ps1"
$installText = Get-Content $InstallPs1 -Raw
$installText = [regex]::Replace(
    $installText,
    '(?m)^(\$Version\s*=\s*")[^"]*(")',
    { param($m) $m.Groups[1].Value + $Version + $m.Groups[2].Value }
)
Set-Content -Path $InstallPs1 -Value $installText -Encoding UTF8

$installBat = @"
@echo off
setlocal
cd /d "%~dp0"
echo Installing Flick for your user account...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Install.ps1" -SourceDir "%~dp0"
if errorlevel 1 (
  echo.
  echo Install failed.
  pause
  exit /b 1
)
echo.
pause
"@
Set-Content -Encoding ASCII -Path (Join-Path $OutDir "Install.bat") -Value $installBat

$uninstallBat = @"
@echo off
setlocal
cd /d "%~dp0"
echo Uninstall Flick...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Uninstall.ps1"
if errorlevel 1 (
  echo.
  echo Uninstall failed.
  pause
  exit /b 1
)
echo.
pause
"@
Set-Content -Encoding ASCII -Path (Join-Path $OutDir "Uninstall.bat") -Value $uninstallBat

$installTxt = @"
Flick for Windows (x64) — v$Version
===================================

Recommended: Setup wizard
  Run dist\Flick-Setup-$Version-x64.exe
  - Installs Flick with Start Menu entry
  - Uninstall from Settings → Apps (or Start Menu → Uninstall Flick)

Portable
  Run flick.exe from this folder (libmpv-2.dll must stay beside it).

Script install (no Setup.exe)
  Double-click Install.bat
  - Copies Flick to %LOCALAPPDATA%\Programs\Flick
  - Adds a Start Menu shortcut (and Desktop)
  - Registers Uninstall in Settings → Apps

Uninstall
  Settings → Apps → Flick → Uninstall
  or Start Menu → Uninstall Flick
  or double-click Uninstall.bat in this folder / the install folder

All users (admin)
  Run the Setup wizard elevated, or:
  powershell -ExecutionPolicy Bypass -File Install.ps1 -AllUsers
"@
Set-Content -Encoding UTF8 -Path (Join-Path $OutDir "INSTALL.txt") -Value $installTxt

$SetupExe = $null
if (-not $SkipInstaller) {
    $iscc = Find-ISCC
    if (-not $iscc) {
        Write-Warning "Inno Setup (ISCC.exe) not found — portable folder only. Install Inno Setup 6, or re-run after placing ISCC on PATH."
        Write-Warning "  winget install JRSoftware.InnoSetup"
    } else {
        Write-Host "Building Setup.exe with Inno Setup…"
        New-Item -ItemType Directory -Force -Path $DistRoot | Out-Null
        $iss = Join-Path $Root "scripts\flick-setup.iss"
        & $iscc `
            "/DMyAppVersion=$Version" `
            "/DSourceDir=$OutDir" `
            "/DOutputDir=$DistRoot" `
            $iss
        if ($LASTEXITCODE -ne 0) {
            throw "Inno Setup compile failed (exit $LASTEXITCODE)."
        }
        $SetupExe = Join-Path $DistRoot "Flick-Setup-$Version-x64.exe"
        if (-not (Test-Path $SetupExe)) {
            throw "Expected installer missing: $SetupExe"
        }
    }
}

$Exe = Get-Item (Join-Path $OutDir "flick.exe")
Write-Host ""
Write-Host "Ready: $($Exe.FullName) ($([math]::Round($Exe.Length / 1MB, 1)) MB) v$Version"
Write-Host "Folder: $OutDir"
if ($SetupExe) {
    $setupItem = Get-Item $SetupExe
    Write-Host "Setup:  $($setupItem.FullName) ($([math]::Round($setupItem.Length / 1MB, 1)) MB)"
    Write-Host "Install with the Setup wizard; uninstall from Settings → Apps."
} else {
    Write-Host "Install: double-click Install.bat  |  Uninstall: Uninstall.bat or Settings → Apps"
}
Get-ChildItem $OutDir | Format-Table Name, @{ N = "MB"; E = { [math]::Round($_.Length / 1MB, 2) } } -AutoSize
if ($SetupExe) {
    Get-Item $SetupExe | Format-Table Name, @{ N = "MB"; E = { [math]::Round($_.Length / 1MB, 2) } } -AutoSize
}
