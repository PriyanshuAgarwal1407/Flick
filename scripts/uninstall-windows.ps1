# Remove a Flick install created by install-windows.ps1.
# Usage:
#   powershell -ExecutionPolicy Bypass -File Uninstall.ps1
#   powershell -ExecutionPolicy Bypass -File Uninstall.ps1 -Quiet
# Optional: -InstallRoot path  -AllUsers

param(
    [string]$InstallRoot = "",
    [switch]$AllUsers,
    [switch]$Quiet
)

$ErrorActionPreference = "Stop"

$AppName = "Flick"
$UninstallId = "Flick"

function Read-InstallLocation([string]$KeyPath) {
    if (Test-Path $KeyPath) {
        try {
            return (Get-ItemProperty -Path $KeyPath -ErrorAction Stop).InstallLocation
        } catch {
            return $null
        }
    }
    return $null
}

function Remove-ShortcutSafe([string]$Path) {
    if ($Path -and (Test-Path $Path)) {
        Remove-Item -Force $Path -ErrorAction SilentlyContinue
    }
}

if (-not $InstallRoot) {
    $hkcu = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
    $hklm = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
    $fromCu = Read-InstallLocation $hkcu
    $fromLm = Read-InstallLocation $hklm
    if ($AllUsers -and $fromLm) {
        $InstallRoot = $fromLm
    } elseif ($fromCu) {
        $InstallRoot = $fromCu
    } elseif ($fromLm) {
        $InstallRoot = $fromLm
        $AllUsers = $true
    } elseif ($PSScriptRoot -and (Test-Path (Join-Path $PSScriptRoot "flick.exe"))) {
        $InstallRoot = $PSScriptRoot
    }
}

if (-not $InstallRoot -or -not (Test-Path $InstallRoot)) {
    throw "Flick install folder not found. Pass -InstallRoot if it was moved."
}

$InstallRoot = (Resolve-Path $InstallRoot).Path
$defaultUserRoot = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$defaultMachineRoot = Join-Path $env:ProgramFiles $AppName
if (-not $AllUsers -and ($InstallRoot -ieq $defaultMachineRoot)) {
    $AllUsers = $true
}

if ($AllUsers) {
    $principal = New-Object Security.Principal.WindowsPrincipal(
        [Security.Principal.WindowsIdentity]::GetCurrent()
    )
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw "All-users uninstall needs an elevated PowerShell (Run as administrator)."
    }
    $StartMenu = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\$AppName"
    $DesktopLink = Join-Path ([Environment]::GetFolderPath("CommonDesktopDirectory")) "$AppName.lnk"
    $UninstallKey = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
} else {
    $StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$AppName"
    $DesktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "$AppName.lnk"
    $UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
}

if (-not $Quiet) {
    $answer = Read-Host "Uninstall $AppName from `"$InstallRoot`"? [Y/n]"
    if ($answer -and $answer -notmatch '^[Yy]') {
        Write-Host "Cancelled."
        exit 0
    }
}

Write-Host "Uninstalling $AppName…"

Get-Process -Name "flick" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "Closing running Flick (PID $($_.Id))…"
    $_ | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
}

Remove-ShortcutSafe $DesktopLink
Remove-ShortcutSafe (Join-Path $StartMenu "$AppName.lnk")
if (Test-Path $StartMenu) {
    Remove-Item -Recurse -Force $StartMenu -ErrorAction SilentlyContinue
}

if (Test-Path $UninstallKey) {
    Remove-Item -Recurse -Force $UninstallKey -ErrorAction SilentlyContinue
}

# Also clear the other hive if a leftover key points at this folder.
foreach ($key in @(
        "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId",
        "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$UninstallId"
    )) {
    $loc = Read-InstallLocation $key
    if ($loc -and ($loc.TrimEnd('\') -ieq $InstallRoot.TrimEnd('\'))) {
        Remove-Item -Recurse -Force $key -ErrorAction SilentlyContinue
    }
}

# Delete app files last. This script may live inside InstallRoot — schedule
# a short delayed cleanup when needed so Windows can finish after exit.
$remaining = Get-ChildItem -Force $InstallRoot -ErrorAction SilentlyContinue
$self = $MyInvocation.MyCommand.Path
$deletingSelf = $self -and ($self.StartsWith($InstallRoot, [StringComparison]::OrdinalIgnoreCase))

if ($deletingSelf) {
    $cmd = @"
Start-Sleep -Seconds 1
Remove-Item -LiteralPath '$($InstallRoot.Replace("'", "''"))' -Recurse -Force -ErrorAction SilentlyContinue
"@
    Start-Process -FilePath "powershell.exe" -WindowStyle Hidden -ArgumentList @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", $cmd
    ) | Out-Null
} else {
    Remove-Item -LiteralPath $InstallRoot -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "Flick was uninstalled."
if (-not $Quiet) {
    Write-Host "Library/settings under your user profile were left in place."
}
