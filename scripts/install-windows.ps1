# Install Flick for the current user (or all users with -AllUsers).
# Usage (from a packaged dist folder or the repo):
#   powershell -ExecutionPolicy Bypass -File scripts/install-windows.ps1
#   powershell -ExecutionPolicy Bypass -File Install.ps1   # when run from dist/flick-win-x64
# Optional: -SourceDir path\to\flick-win-x64  -AllUsers  -NoDesktopShortcut

param(
    [string]$SourceDir = "",
    [switch]$AllUsers,
    [switch]$NoDesktopShortcut
)

$ErrorActionPreference = "Stop"

$AppName = "Flick"
$Publisher = "Priyanshu Agarwal"
$Version = "1.0.0"
$UninstallId = "Flick"

function Resolve-SourceDir([string]$Hint) {
    if ($Hint -and (Test-Path (Join-Path $Hint "flick.exe"))) {
        return (Resolve-Path $Hint).Path
    }
    $here = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
    $candidates = @(
        $here,
        (Join-Path $here "dist\flick-win-x64"),
        (Join-Path (Split-Path -Parent $here) "dist\flick-win-x64")
    )
    foreach ($path in $candidates) {
        if ($path -and (Test-Path (Join-Path $path "flick.exe"))) {
            return (Resolve-Path $path).Path
        }
    }
    throw "Could not find flick.exe. Pass -SourceDir to the packaged folder (dist\flick-win-x64)."
}

function Ensure-Dir([string]$Path) {
    New-Item -ItemType Directory -Force -Path $Path | Out-Null
}

function New-Shortcut([string]$LinkPath, [string]$Target, [string]$WorkDir, [string]$Icon) {
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($LinkPath)
    $shortcut.TargetPath = $Target
    $shortcut.WorkingDirectory = $WorkDir
    $shortcut.IconLocation = "$Icon,0"
    $shortcut.Description = $AppName
    $shortcut.Save()
}

$Source = Resolve-SourceDir $SourceDir
$ExeName = "flick.exe"
$Required = @($ExeName, "libmpv-2.dll")
foreach ($file in $Required) {
    if (-not (Test-Path (Join-Path $Source $file))) {
        throw "Missing $file in $Source — run scripts\package-windows.ps1 first."
    }
}

if ($AllUsers) {
    $principal = New-Object Security.Principal.WindowsPrincipal(
        [Security.Principal.WindowsIdentity]::GetCurrent()
    )
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw "All-users install needs an elevated PowerShell (Run as administrator)."
    }
    $InstallRoot = Join-Path $env:ProgramFiles $AppName
    $StartMenu = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\$AppName"
    $Desktop = [Environment]::GetFolderPath("CommonDesktopDirectory")
    $UninstallKey = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
} else {
    $InstallRoot = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
    $StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$AppName"
    $Desktop = [Environment]::GetFolderPath("Desktop")
    $UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
}

Write-Host "Installing $AppName $Version…"
Write-Host "  From: $Source"
Write-Host "  To:   $InstallRoot"

# Close a running instance so files can be replaced.
Get-Process -Name "flick" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "Closing running Flick (PID $($_.Id))…"
    $_ | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
}

Ensure-Dir $InstallRoot
Ensure-Dir $StartMenu

$copyNames = @(
    "flick.exe",
    "libmpv-2.dll",
    "LICENSE",
    "LICENSE.LGPL",
    "README.md",
    "Install.ps1",
    "Uninstall.ps1",
    "Install.bat",
    "Uninstall.bat"
)
foreach ($name in $copyNames) {
    $src = Join-Path $Source $name
    if (Test-Path $src) {
        Copy-Item -Force $src (Join-Path $InstallRoot $name)
    }
}

# Always ship uninstall helpers next to the app.
$UninstallPs1 = Join-Path $InstallRoot "Uninstall.ps1"
if (-not (Test-Path $UninstallPs1)) {
    $repoUninstall = Join-Path $PSScriptRoot "uninstall-windows.ps1"
    if (Test-Path $repoUninstall) {
        Copy-Item -Force $repoUninstall $UninstallPs1
    } else {
        throw "Uninstall.ps1 missing from package — re-run package-windows.ps1."
    }
}

$ExePath = Join-Path $InstallRoot $ExeName
New-Shortcut (Join-Path $StartMenu "$AppName.lnk") $ExePath $InstallRoot $ExePath
if (-not $NoDesktopShortcut) {
    New-Shortcut (Join-Path $Desktop "$AppName.lnk") $ExePath $InstallRoot $ExePath
}

$estimatedKb = [int]((Get-ChildItem $InstallRoot -File | Measure-Object Length -Sum).Sum / 1KB)
New-Item -Path $UninstallKey -Force | Out-Null
Set-ItemProperty -Path $UninstallKey -Name "DisplayName" -Value $AppName
Set-ItemProperty -Path $UninstallKey -Name "DisplayVersion" -Value $Version
Set-ItemProperty -Path $UninstallKey -Name "Publisher" -Value $Publisher
Set-ItemProperty -Path $UninstallKey -Name "InstallLocation" -Value $InstallRoot
Set-ItemProperty -Path $UninstallKey -Name "DisplayIcon" -Value $ExePath
Set-ItemProperty -Path $UninstallKey -Name "EstimatedSize" -Value $estimatedKb -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoRepair" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "UninstallString" -Value (
    "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$UninstallPs1`""
)
Set-ItemProperty -Path $UninstallKey -Name "QuietUninstallString" -Value (
    "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$UninstallPs1`" -Quiet"
)

Write-Host ""
Write-Host "Installed. Start Menu → $AppName"
Write-Host "Uninstall from Settings → Apps, or run Uninstall.bat in:"
Write-Host "  $InstallRoot"
