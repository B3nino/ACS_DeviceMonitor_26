<#
.SYNOPSIS
    ACS (Auto Connect Screen) Windows First-Time Preconfigurer and One-Click Uninstaller.
.DESCRIPTION
    Scans the system and automatically installs/configures ACS into %LOCALAPPDATA%\AutoConnectScreen\,
    checks/installs ADB Platform-Tools, preserves existing settings/pairings, registers elevated
    logon autostart (ACS AutoStart --tray), configures Private + Public Windows Firewall rules,
    registers ACS in Windows Installed Apps, and optionally installs Virtual Display Driver (VDD).

    Supports two clean uninstall modes:
      -UninstallExtras : Removes Task Scheduler autostart, Firewall rules, and optionally VDD/ADB
                         while keeping acs-gui.exe and pairings intact.
      -UninstallAll    : Stops ACS, runs full extra cleanup, removes Installed Apps entry,
                         deletes %LOCALAPPDATA%\AutoConnectScreen\, and optionally purges %APPDATA% data.
#>
[CmdletBinding()]
param(
    [string]$ExePath = "",
    [switch]$InstallVDD,
    [switch]$SkipVDD,
    [switch]$NoLaunch,
    [switch]$NoPause,
    [switch]$Uninstall,
    [switch]$UninstallExtras,
    [switch]$UninstallAll,
    [switch]$RemoveVDD,
    [switch]$RemoveADB,
    [switch]$PurgeData
)

$ErrorActionPreference = "Stop"

$AppVersion = "2.1.0"
$TaskName = "ACS AutoStart"
$FwTcpIn = "ACS - Incoming Android (TCP 47820)"
$FwMdnsIn = "ACS - mDNS Discovery (UDP 5353)"
$InstallDir = Join-Path $env:LOCALAPPDATA "AutoConnectScreen"
$DataDir = Join-Path $env:APPDATA "AutoConnectScreen"
$RegUninstallPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AutoConnectScreen"

function Write-Ok([string]$msg)   { Write-Host "[OK]   $msg" -ForegroundColor Green }
function Write-Info([string]$msg) { Write-Host "[INFO] $msg" -ForegroundColor Cyan }
function Write-Warn([string]$msg) { Write-Host "[WARN] $msg" -ForegroundColor Yellow }
function Write-Err([string]$msg)  { Write-Host "[ERR]  $msg" -ForegroundColor Red }

function Test-IsAdmin {
    $principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Find-AdbPath {
    $cmd = Get-Command adb -ErrorAction SilentlyContinue
    if ($cmd -and (Test-Path $cmd.Source -PathType Leaf)) {
        return $cmd.Source
    }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe"),
        (Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Links\adb.exe"),
        "C:\platform-tools\adb.exe",
        (Join-Path $env:ProgramData "chocolatey\bin\adb.exe"),
        (Join-Path $env:USERPROFILE "scoop\shims\adb.exe")
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c -PathType Leaf)) {
            return $c
        }
    }
    return $null
}

function Test-VddInstalled {
    try {
        $pnp = Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | Where-Object {
            $_.FriendlyName -match 'Virtual Display Driver|MttVDD|IddSampleDriver|VDD by MTT'
        }
        if ($pnp) { return $true }
    } catch {}
    if (Test-Path "C:\VirtualDisplayDriver") { return $true }
    return $false
}

function Get-PhysicalDisplayCount {
    try {
        $devs = Get-PnpDevice -Class Display -Status OK -ErrorAction SilentlyContinue | Where-Object {
            $_.FriendlyName -notmatch 'Virtual Display Driver|MttVDD|IddSampleDriver|VDD by MTT|Microsoft Basic'
        }
        return @($devs).Count
    } catch {
        return 1
    }
}

function Stop-AcsProcesses {
    $procs = Get-Process -Name "acs-gui", "acs-cli" -ErrorAction SilentlyContinue
    if ($procs) {
        Write-Info "Stopping running ACS process(es)..."
        $procs | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
    }
}

function Remove-SystemSetups {
    param(
        [switch]$AskOptionalDrivers,
        [switch]$ForceRemoveVDD,
        [switch]$ForceRemoveADB
    )

    if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
        Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
        Write-Ok "Removed scheduled task: $TaskName"
    } else {
        Write-Info "Scheduled task '$TaskName' was not registered."
    }

    $fwRemoved = $false
    if (Get-NetFirewallRule -DisplayName $FwTcpIn -ErrorAction SilentlyContinue) {
        Remove-NetFirewallRule -DisplayName $FwTcpIn -ErrorAction SilentlyContinue
        $fwRemoved = $true
    }
    if (Get-NetFirewallRule -DisplayName $FwMdnsIn -ErrorAction SilentlyContinue) {
        Remove-NetFirewallRule -DisplayName $FwMdnsIn -ErrorAction SilentlyContinue
        $fwRemoved = $true
    }
    if ($fwRemoved) {
        Write-Ok "Removed ACS Windows Firewall rules."
    } else {
        Write-Info "No ACS Windows Firewall rules found."
    }

    $winget = Get-Command winget -ErrorAction SilentlyContinue

    # Optional: Virtual Display Driver removal
    if (Test-VddInstalled) {
        $doVdd = $ForceRemoveVDD.IsPresent
        if (-not $doVdd -and $AskOptionalDrivers) {
            $ans = Read-Host "Also uninstall Virtual Display Driver (VDD)? [y/N]"
            if ($ans -match '^(y|yes)$') { $doVdd = $true }
        }
        if ($doVdd) {
            $physCount = Get-PhysicalDisplayCount
            if ($physCount -le 0) {
                Write-Warn "No other active physical display detected. Removing VDD now could leave you with no screen."
                $confirmBlind = Read-Host "Type REMOVE to confirm uninstalling VDD anyway, or press Enter to skip"
                if ($confirmBlind -ne "REMOVE") {
                    Write-Info "Skipped Virtual Display Driver removal for safety."
                    $doVdd = $false
                }
            }
            if ($doVdd) {
                if ($winget) {
                    Write-Info "Uninstalling Virtual Display Driver via winget..."
                    & $winget.Source uninstall --id=VirtualDrivers.Virtual-Display-Driver -e --silent --accept-source-agreements 2>$null
                    Write-Ok "Virtual Display Driver uninstall requested (reboot if the virtual monitor remains listed)."
                } else {
                    Write-Warn "winget not found. Uninstall Virtual Display Driver via Windows Settings -> Installed Apps."
                }
            }
        }
    }

    # Optional: ADB Platform-Tools removal
    $adbFound = Find-AdbPath
    if ($adbFound) {
        $doAdb = $ForceRemoveADB.IsPresent
        if (-not $doAdb -and $AskOptionalDrivers) {
            $ans = Read-Host "Also uninstall Android Platform-Tools (adb) installed via winget? [y/N]"
            if ($ans -match '^(y|yes)$') { $doAdb = $true }
        }
        if ($doAdb) {
            if ($winget) {
                Write-Info "Uninstalling Google.PlatformTools via winget..."
                & $winget.Source uninstall --id=Google.PlatformTools -e --silent --accept-source-agreements 2>$null
                Write-Ok "Google.PlatformTools uninstall requested."
            } else {
                Write-Warn "winget not found. Remove adb manually if desired."
            }
        }
    }
}

function Invoke-UninstallAll {
    param(
        [switch]$Interactive
    )

    Write-Host ""
    Write-Host "=== ACS Full Application Uninstall ===" -ForegroundColor Cyan
    Stop-AcsProcesses
    Remove-SystemSetups -AskOptionalDrivers:$Interactive -ForceRemoveVDD:$RemoveVDD -ForceRemoveADB:$RemoveADB

    if (Test-Path $RegUninstallPath) {
        Remove-Item -Path $RegUninstallPath -Recurse -Force -ErrorAction SilentlyContinue
        Write-Ok "Removed Windows Installed Apps entry."
    }

    $doPurge = $PurgeData.IsPresent
    if (-not $doPurge -and $Interactive -and (Test-Path $DataDir)) {
        $ans = Read-Host "Also delete saved settings & paired phones in %APPDATA%\AutoConnectScreen? [y/N]"
        if ($ans -match '^(y|yes)$') { $doPurge = $true }
    }
    if ($doPurge -and (Test-Path $DataDir)) {
        Remove-Item -Path $DataDir -Recurse -Force -ErrorAction SilentlyContinue
        Write-Ok "Removed user settings and pairings: $DataDir"
    } elseif (Test-Path $DataDir) {
        Write-Info "Kept saved settings and pairings in: $DataDir"
    }

    if (Test-Path $InstallDir) {
        $scriptInInstall = $false
        if ($PSScriptRoot) {
            $normScript = [System.IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\')
            $normInstall = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
            if ($normScript.Equals($normInstall, [System.StringComparison]::OrdinalIgnoreCase)) {
                $scriptInInstall = $true
            }
        }

        if ($scriptInInstall) {
            Write-Ok "Scheduling cleanup of install folder: $InstallDir"
            $cmdArgs = "/c ping 127.0.0.1 -n 3 >nul & rmdir /s /q `"$InstallDir`""
            Start-Process -FilePath "cmd.exe" -ArgumentList $cmdArgs -WindowStyle Hidden
        } else {
            Remove-Item -Path $InstallDir -Recurse -Force -ErrorAction SilentlyContinue
            Write-Ok "Removed application folder: $InstallDir"
        }
    } else {
        Write-Info "Application folder not found (already removed)."
    }

    Write-Host ""
    Write-Ok "ACS has been completely uninstalled."
}

function Invoke-PauseIfNeeded {
    if (-not $NoPause) {
        Write-Host ""
        Read-Host "Press Enter to close" | Out-Null
    }
}

# --- Admin Gate ---
if (-not (Test-IsAdmin)) {
    Write-Err "Administrator privileges are required. Double-click ACS-Setup.bat / ACS-Uninstall.bat or run from an elevated PowerShell prompt."
    Invoke-PauseIfNeeded
    exit 1
}

# --- Uninstall Dispatch ---
if ($UninstallExtras) {
    Write-Host ""
    Write-Host "=== ACS Additional Setups Uninstall ===" -ForegroundColor Cyan
    $interactive = (-not $RemoveVDD -and -not $RemoveADB -and -not $NoPause)
    Remove-SystemSetups -AskOptionalDrivers:$interactive -ForceRemoveVDD:$RemoveVDD -ForceRemoveADB:$RemoveADB
    Write-Host ""
    Write-Ok "Additional setups removed. acs-gui.exe and pairings were kept intact."
    Invoke-PauseIfNeeded
    exit 0
}

if ($UninstallAll) {
    $interactive = (-not $PurgeData -and -not $RemoveVDD -and -not $RemoveADB -and -not $NoPause)
    Invoke-UninstallAll -Interactive:$interactive
    Invoke-PauseIfNeeded
    exit 0
}

if ($Uninstall) {
    Write-Host ""
    Write-Host "=== ACS Uninstaller ===" -ForegroundColor Cyan
    Write-Host "  [1] Remove additional setups only (AutoStart task, Firewall rules, optional VDD/ADB)"
    Write-Host "      -> Keeps acs-gui.exe and your paired phone settings intact."
    Write-Host "  [2] Uninstall ACS completely (app + setups + Installed Apps entry + optional pairings)"
    Write-Host "  [3] Cancel"
    Write-Host ""
    $choice = Read-Host "Select an option [1/2/3]"
    switch ($choice) {
        "1" {
            Remove-SystemSetups -AskOptionalDrivers
            Write-Host ""
            Write-Ok "Additional setups removed. acs-gui.exe and pairings were kept intact."
        }
        "2" {
            Invoke-UninstallAll -Interactive
        }
        default {
            Write-Info "Uninstall cancelled."
        }
    }
    Invoke-PauseIfNeeded
    exit 0
}

# --- First-Time Setup / Smart System Scan & Upgrade ---
Write-Host ""
Write-Host "==============================================" -ForegroundColor Cyan
Write-Host "  ACS (Auto Connect Screen) Windows Setup     " -ForegroundColor Cyan
Write-Host "==============================================" -ForegroundColor Cyan
Write-Host ""

# 1. Locate source acs-gui.exe
$sourceExe = $null
if ($ExePath) {
    if (Test-Path $ExePath -PathType Leaf) {
        $sourceExe = (Resolve-Path $ExePath).Path
    } else {
        Write-Err "Specified -ExePath not found: $ExePath"
        Invoke-PauseIfNeeded
        exit 1
    }
} else {
    $searchPaths = @(
        (Join-Path $PSScriptRoot "acs-gui.exe"),
        (Join-Path $PSScriptRoot "..\windows\target\release\acs-gui.exe"),
        (Join-Path $InstallDir "acs-gui.exe")
    )
    foreach ($p in $searchPaths) {
        if ($p -and (Test-Path $p -PathType Leaf)) {
            $sourceExe = (Resolve-Path $p).Path
            break
        }
    }
}

if (-not $sourceExe) {
    Write-Err "Could not find acs-gui.exe next to this script or in windows\target\release\."
    Write-Info "Place ACS-Setup.bat, setup-windows.ps1, and acs-gui.exe in the same folder and re-run."
    Invoke-PauseIfNeeded
    exit 1
}

$sourceDir = Split-Path $sourceExe -Parent
Write-Info "Source binary: $sourceExe"

# 2. Stop running ACS and install binaries/scripts to permanent %LOCALAPPDATA%\AutoConnectScreen\
Stop-AcsProcesses
if (-not (Test-Path $InstallDir)) {
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
}

function Copy-IfDifferent([string]$Src, [string]$DstDir) {
    if (-not (Test-Path $Src -PathType Leaf)) { return }
    $dst = Join-Path $DstDir (Split-Path $Src -Leaf)
    $normSrc = [System.IO.Path]::GetFullPath($Src)
    $normDst = [System.IO.Path]::GetFullPath($dst)
    if (-not $normSrc.Equals($normDst, [System.StringComparison]::OrdinalIgnoreCase)) {
        Copy-Item -Path $Src -Destination $dst -Force
    }
}

Copy-IfDifferent $sourceExe $InstallDir
Copy-IfDifferent (Join-Path $sourceDir "acs-cli.exe") $InstallDir
Copy-IfDifferent (Join-Path $PSScriptRoot "setup-windows.ps1") $InstallDir
Copy-IfDifferent (Join-Path $PSScriptRoot "ACS-Setup.bat") $InstallDir
Copy-IfDifferent (Join-Path $PSScriptRoot "ACS-Uninstall.bat") $InstallDir

$installedExe = Join-Path $InstallDir "acs-gui.exe"
$installedUninstallBat = Join-Path $InstallDir "ACS-Uninstall.bat"
Write-Ok "Installed ACS binaries to: $InstallDir"

# 3. Scan for ADB (install only if missing)
$adbPath = Find-AdbPath
if ($adbPath) {
    Write-Ok "ADB already installed: $adbPath"
} else {
    $winget = Get-Command winget -ErrorAction SilentlyContinue
    if ($winget) {
        Write-Info "ADB not found. Installing Android Platform-Tools (Google.PlatformTools) via winget..."
        & $winget.Source install --id=Google.PlatformTools -e --accept-source-agreements --accept-package-agreements
        $adbPath = Find-AdbPath
        if ($adbPath) {
            Write-Ok "ADB installed: $adbPath"
        } else {
            Write-Warn "ADB installation finished; restart your session if USB auto-connect does not detect adb immediately."
        }
    } else {
        Write-Warn "ADB not found and winget is unavailable. Install Android Platform-Tools manually for USB-C support."
    }
}

# 4. Initialize default settings.json (non-destructive)
if (-not (Test-Path $DataDir)) {
    New-Item -ItemType Directory -Path $DataDir -Force | Out-Null
}
$settingsPath = Join-Path $DataDir "settings.json"
if (Test-Path $settingsPath -PathType Leaf) {
    Write-Ok "Keeping existing settings: $settingsPath"
} else {
    $defaultSettings = @"
{
  "auto_connect_usb": true,
  "auto_connect_wifi": true,
  "allow_incoming_android": true,
  "force_mirror_primary": false,
  "auto_collapse_vdd_on_idle": true,
  "extend_position": "right",
  "startup_chime": true,
  "stream_audio": true,
  "sync_clipboard": true,
  "selected_monitor": null,
  "preferred_codec": null
}
"@
    Set-Content -Path $settingsPath -Value $defaultSettings -Encoding UTF8
    Write-Ok "Created default settings: $settingsPath"
}
$hostStorePath = Join-Path $DataDir "host.json"
if (Test-Path $hostStorePath -PathType Leaf) {
    Write-Ok "Keeping existing paired devices: $hostStorePath"
}

# 5. Register elevated Task Scheduler autostart (--tray, battery-safe)
$action = New-ScheduledTaskAction -Execute $installedExe -Argument "--tray" -WorkingDirectory $InstallDir
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
$taskSettings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)

Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Principal $principal -Settings $taskSettings -Force | Out-Null
Write-Ok "Registered elevated logon task '$TaskName' -> $installedExe --tray"

# 6. Configure Windows Firewall rules (Private + Public)
Remove-NetFirewallRule -DisplayName $FwTcpIn -ErrorAction SilentlyContinue
Remove-NetFirewallRule -DisplayName $FwMdnsIn -ErrorAction SilentlyContinue

New-NetFirewallRule -DisplayName $FwTcpIn -Direction Inbound -Action Allow -Program $installedExe -Protocol TCP -LocalPort 47820 -Profile Private,Public | Out-Null
New-NetFirewallRule -DisplayName $FwMdnsIn -Direction Inbound -Action Allow -Program $installedExe -Protocol UDP -LocalPort 5353 -Profile Private,Public | Out-Null
Write-Ok "Configured Windows Firewall rules (TCP 47820 + UDP 5353, Private + Public)"

# 7. Register ACS in Windows Settings -> Installed Apps
New-Item -Path $RegUninstallPath -Force | Out-Null
Set-ItemProperty -Path $RegUninstallPath -Name "DisplayName" -Value "ACS - Auto Connect Screen"
Set-ItemProperty -Path $RegUninstallPath -Name "DisplayVersion" -Value $AppVersion
Set-ItemProperty -Path $RegUninstallPath -Name "Publisher" -Value "Auto Connect Screen"
Set-ItemProperty -Path $RegUninstallPath -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $RegUninstallPath -Name "DisplayIcon" -Value "$installedExe,0"
if (Test-Path $installedUninstallBat -PathType Leaf) {
    Set-ItemProperty -Path $RegUninstallPath -Name "UninstallString" -Value "cmd.exe /c `"$installedUninstallBat`""
} else {
    $installedPs1 = Join-Path $InstallDir "setup-windows.ps1"
    Set-ItemProperty -Path $RegUninstallPath -Name "UninstallString" -Value "powershell.exe -ExecutionPolicy Bypass -File `"$installedPs1`" -Uninstall"
}
Set-ItemProperty -Path $RegUninstallPath -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $RegUninstallPath -Name "NoRepair" -Value 1 -Type DWord
Write-Ok "Registered ACS in Windows Settings -> Installed Apps"

# 8. Smart Virtual Display Driver (VDD) check
$vddReady = Test-VddInstalled
if ($vddReady) {
    Write-Ok "Virtual Display Driver already installed (skipping)."
} elseif ($SkipVDD) {
    Write-Info "Virtual Display Driver skipped (-SkipVDD)."
} else {
    $shouldInstallVdd = $InstallVDD.IsPresent
    if (-not $shouldInstallVdd -and -not $NoPause) {
        Write-Host ""
        $ans = Read-Host "Install Virtual Display Driver (recommended for lid-closed & 2nd Monitor mode)? [Y/n]"
        if (-not $ans -or $ans -match '^(y|yes)$') {
            $shouldInstallVdd = $true
        }
    }
    if ($shouldInstallVdd) {
        $winget = Get-Command winget -ErrorAction SilentlyContinue
        if ($winget) {
            Write-Info "Installing Virtual Display Driver (VirtualDrivers.Virtual-Display-Driver)..."
            & $winget.Source install --id=VirtualDrivers.Virtual-Display-Driver -e --accept-source-agreements --accept-package-agreements
            $vddCtrl = "C:\VirtualDisplayDriver\VDD Control.exe"
            if (Test-Path $vddCtrl -PathType Leaf) {
                Write-Info "Launching VDD Control.exe — click 'Install' once to activate the virtual monitor."
                Start-Process -FilePath $vddCtrl
            }
            $vddReady = Test-VddInstalled
        } else {
            Write-Warn "winget not found. Install Virtual Display Driver manually from https://github.com/VirtualDrivers/Virtual-Display-Driver/releases"
        }
    } else {
        Write-Info "Skipped Virtual Display Driver (mirroring works with any connected display)."
    }
}

# 9. Launch ACS AutoStart now & print health summary
$runningPid = $null
if (-not $NoLaunch) {
    Start-ScheduledTask -TaskName $TaskName
    Start-Sleep -Seconds 2
    $proc = Get-Process -Name "acs-gui" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($proc) { $runningPid = $proc.Id }
}

Write-Host ""
Write-Host "================ Health Summary ================" -ForegroundColor Cyan
Write-Host ("  Install Dir : {0}" -f $InstallDir)
Write-Host ("  ADB (USB)   : {0}" -f $(if ($adbPath) { "Ready ($adbPath)" } else { "Not found" }))
Write-Host ("  VDD Driver  : {0}" -f $(if ($vddReady) { "Installed" } else { "Not installed (mirroring only)" }))
Write-Host ("  AutoStart   : Registered ({0} --tray)" -f $TaskName)
Write-Host ("  Firewall    : TCP 47820 + UDP 5353 (Private + Public)")
Write-Host ("  Running PID : {0}" -f $(if ($runningPid) { "$runningPid (system tray)" } else { "Not started (-NoLaunch)" }))
Write-Host "================================================" -ForegroundColor Cyan
Write-Host ""
Write-Ok "Setup complete. Open ACS on your Android device and tap Mirror Laptop."

Invoke-PauseIfNeeded
