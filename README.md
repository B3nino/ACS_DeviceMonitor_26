# ACS (Auto Connect Screen - Mini Device Monitor)

Auto Connect Screen (ACS) - Mini Device Monitor. Turn any Android phone or tablet into an automatic USB-C or Wi-Fi mini-monitor or extended second display for Windows PCs and laptops, with silent tray startup, one-tap mirroring, and automatic USB-to-Wi-Fi pairing.

## Repository Description

> Auto Connect Screen (ACS) - Mini Device Monitor. Turn any Android phone or tablet into an automatic USB-C or Wi-Fi mini-monitor or extended second display for Windows PCs and laptops, with silent tray startup, one-tap mirroring, and automatic USB-to-Wi-Fi pairing. Forked from Use That Screen.

## Overview

ACS turns any Android phone or tablet into a portable primary mini-monitor or extended second screen for Windows PCs, mini-PCs, and headless setups without needing to carry a full external monitor:

1. Start Windows and sign in as usual.
2. `acs-gui.exe` launches silently in the system tray on login and optionally plays a short ready chime once listening.
3. Plug in an Android phone or tablet over USB-C (or connect both devices to the same Wi-Fi network or mobile hotspot), open **ACS**, and tap **Mirror Laptop** or **Connect as 2nd Monitor**.
4. The Windows host detects the device, streams your display onto the Android screen, and persists encrypted Wi-Fi pairing automatically on the first USB-C connection.

## Key Features

- **Manual Android Activation, Mode & Position Switcher:** The Android app stays idle until activated, lets you switch live between **Mirror Main** (mini-monitor) and **2nd Monitor** (extended screen), and lets you choose where each extended monitor is positioned (**Left**, **Right**, **Top**, or **Bottom**) from either the phone or desktop GUI.
- **Multi-Device Simultaneous Displays (2nd, 3rd, 4th+ Monitors):** Connect multiple Android phones or tablets simultaneously over USB-C and Wi-Fi; each device automatically claims its own independent Virtual Display Driver monitor and tiles cleanly without overlapping (increase `<count>` in `C:\VirtualDisplayDriver\vdd_settings.xml` to expose more virtual monitors).
- **Automatic Phantom-Display Cleanup & Targeted Window Rescue:** When an extended device disconnects (or when a physical monitor is active alongside an unused virtual display while idle), ACS rescues normal, maximized, and minimized windows strictly from that detaching virtual monitor back to Primary and detaches the unused virtual display without disturbing other physical or active device monitors.
- **USB-C and Wi-Fi Auto-Connect:** The Windows host continuously monitors USB (`adb`) and paired Wi-Fi (`mDNS` + incoming TCP port `47820`) devices in the system tray.
- **Automatic USB-to-Wi-Fi Pairing:** Connecting any new Android device over USB-C silently exchanges and saves the encrypted pairing secret on both ends. Unplugging the cable lets that device reconnect over encrypted Wi-Fi with zero prompts.
- **Primary Mirror Default:** Mirrors the Windows primary display by default so windows and dialogs are immediately visible on the mini-monitor.
- **Persistent Host Settings:** Auto-connect toggles, mirror mode, audio/clipboard preferences, and startup chime settings are saved in `%APPDATA%\AutoConnectScreen\settings.json`.
- **One-Click First-Time Preconfigurer & Uninstaller:** Double-click `ACS-Setup.bat` to automatically scan your system, install ACS permanently to `%LOCALAPPDATA%\AutoConnectScreen\`, install missing `adb` Platform-Tools, configure elevated Task Scheduler logon startup (`--tray`), Private/Public Windows Firewall rules, Windows Installed Apps registration, and optional Virtual Display Driver without overwriting existing settings or pairings. Cleanly remove either extra system setups or the entire application via `ACS-Uninstall.bat`, Windows Installed Apps, or the in-app **Uninstall & Cleanup** controls.

## Requirements

- **Windows Host:** Windows 10 (1809+) or Windows 11 (x64), Android SDK Platform-Tools (`adb.exe`) for USB-C connections.
- **Android Client:** Android 7.1 (API 25) or newer. USB Debugging enabled in Developer Options for USB-C connections.

## How to Set Up and Use

### 1. Install on Android

1. Install the built ACS APK (`acs-release.apk` or `app-debug.apk`) on your Android phone or tablet.
2. For USB-C use, enable **Developer Options** and turn on **USB Debugging** on the Android device.
3. Plug the device into your laptop with a data-capable USB-C cable and tap **Allow USB debugging** (check *Always allow from this computer*) on the phone.

### 2. Configure Automatic Silent Startup (One-Click Preconfigurer)

For a brand-new Windows 10/11 laptop (or to update an existing installation), double-click **`ACS-Setup.bat`** inside the Windows release folder (or `scripts\ACS-Setup.bat` after building from source).

What `ACS-Setup.bat` automates after a single UAC prompt:
- **Scans your system first:** Skips `adb` and Virtual Display Driver if they are already installed, and keeps any existing `settings.json` and `host.json` phone pairings untouched.
- **Permanent local install:** Copies `acs-gui.exe`, `acs-cli.exe`, and setup/uninstall scripts into `%LOCALAPPDATA%\AutoConnectScreen\` so you can safely remove the downloaded ZIP or USB folder afterward.
- **Automatic `adb` check:** Installs `Google.PlatformTools` via `winget` only if `adb.exe` is not already present.
- **Elevated silent startup:** Registers the **`ACS AutoStart`** Task Scheduler job to run `acs-gui.exe --tray` automatically at every Windows logon with **Highest Privileges** (no UAC prompt on startup, and touch/mouse input works inside elevated windows).
- **Zero firewall popups:** Adds Windows Firewall rules allowing `acs-gui.exe` on TCP `47820` and UDP `5353` (mDNS) for both **Private and Public** networks (including mobile hotspots).
- **Optional Virtual Display Driver (VDD):** On PCs without VDD, asks once whether to install `VirtualDrivers.Virtual-Display-Driver` (recommended for lid-closed and 2nd Monitor mode). If VDD is already installed, it skips this prompt automatically.
- **Windows Installed Apps entry:** Registers ACS under **Settings -> Apps -> Installed Apps** for standard Windows removal.

You can also run the underlying PowerShell script directly from an **Administrator PowerShell** prompt with flags:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1 -InstallVDD
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1 -SkipVDD
```

### 3. One-Click Uninstall (Additional Setups Only or Full App)

ACS provides three ways to uninstall cleanly:

1. **Double-click `ACS-Uninstall.bat`** (located in the release folder and in `%LOCALAPPDATA%\AutoConnectScreen\`) and choose:
   - `[1]` **Remove additional setups only** — removes `ACS AutoStart` Task Scheduler, Windows Firewall rules, and optionally VDD / `adb`, while keeping `acs-gui.exe` and paired phones intact.
   - `[2]` **Uninstall ACS completely** — stops `acs-gui.exe`, removes all system setups, removes the Windows Installed Apps entry, deletes `%LOCALAPPDATA%\AutoConnectScreen\`, and optionally purges `%APPDATA%\AutoConnectScreen\`.
2. **In-App Uninstall:** Open the ACS tray window, expand **Uninstall & Cleanup** at the bottom, and choose **Remove Extra Setups** or **Uninstall ACS** (both require a confirmation click).
3. **Windows Settings:** Open **Settings -> Apps -> Installed Apps**, find **ACS - Auto Connect Screen**, and click **Uninstall**.

Command-line flags are also supported:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1 -UninstallExtras
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1 -UninstallAll
```

### 4. What to Expect (Background Behavior)

- **Always running silently in the system tray:** On every Windows logon, `acs-gui.exe --tray` starts hidden in the system tray (bottom-right arrow next to the clock) rather than opening a window on your desktop.
- **Startup ready chime:** Plays a short Windows notification chime once initialized so you know ACS is running and ready in the tray.
- **Low idle overhead:** While no phone is connected, ACS does not capture or encode video — it only listens for USB-C (`adb`) and paired Wi-Fi devices.
- **Zero laptop interaction needed:** Plug in USB-C or join the same Wi-Fi/hotspot, open **ACS** on Android, and tap **Mirror Laptop**. Tap **Disconnect** or **Stop Waiting** when finished; the Windows tray host stays running for the next connection.
- **Settings window:** Click the **ACS** tray icon anytime to view status or adjust settings. Closing the window (`X`) hides it back to the tray; only clicking **Quit** exits the background host.

### 5. Daily Workflow

1. Power on the laptop, wait for Windows to reach the sign-in screen, and enter your PIN or password.
2. Wait for the short Windows startup chime confirming `acs-gui.exe` is running in the tray.
3. Connect over **USB-C** (recommended for first-time pairing and lowest latency) or join the same **Wi-Fi / phone hotspot**.
4. Open **ACS** on Android and tap **Mirror Laptop**.
5. Tap **Stop Waiting** or **Disconnect** when finished.

## Build from Source

### Windows Host (Rust 1.82+)

```powershell
cd windows
cargo test
cargo build --release
```

Output binaries:
- `windows\target\release\acs-gui.exe` (system tray and settings GUI)
- `windows\target\release\acs-cli.exe` (command-line host)

### Android Client (JDK 17 + Android SDK)

```powershell
cd android
.\gradlew.bat testDebugUnitTest
.\gradlew.bat assembleRelease
```

To produce a signed release APK, configure signing properties outside the repository in `~/.gradle/gradle.properties`:

```properties
usethatscreen.storeFile=/path/to/your-release.jks
usethatscreen.storePassword=YOUR_STORE_PASSWORD
usethatscreen.keyAlias=YOUR_KEY_ALIAS
usethatscreen.keyPassword=YOUR_KEY_PASSWORD
```

For quick local USB testing without a release keystore, build and install the debug APK:

```powershell
.\gradlew.bat assembleDebug
adb install -r app\build\outputs\apk\debug\app-debug.apk
```

## Limitations

- **No Pre-Boot or Login Screen Video:** Because ACS runs as a user-session Windows desktop application, it cannot display BIOS/UEFI menus, BitLocker pre-boot PIN prompts, Safe Mode, BSODs, or the Windows Sign-In / Lock Screen. Use a hardware HDMI-to-USB-C UVC capture card if you need pre-login visibility on headless systems.
- **USB Debugging Required for USB-C:** Each new Android device requires USB Debugging enabled and a one-time "Allow USB debugging" tap on the phone screen.
- **mDNS on Restricted Networks:** Some public or enterprise Wi-Fi networks block mDNS multicast traffic. Use a phone mobile hotspot, USB-C, or the manual **Connect to PC** IP option in the Android menu on restricted networks.
- **Display Output Required:** Windows requires at least one active display output for DXGI Desktop Duplication. For headless PCs or lid-closed setups without a connected monitor, install the open-source Virtual Display Driver or attach an HDMI dummy plug.
- **Windows and Android Only:** macOS and iPad targets from upstream have been removed to keep this repository lean and focused.

## Credits and License

ACS is a modified derivative of **Use That Screen** (`v0.2.10`) created by [efekurucay](https://github.com/efekurucay/usethatscreen). All core streaming, protocol, capture, encoding, and input injection foundations come from the upstream Use That Screen project.

Licensed under the **MIT License**. See [LICENSE](LICENSE) for details.
