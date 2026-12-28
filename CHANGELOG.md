# Changelog

All notable changes to ACS (Auto Connect Screen - Mini Device Monitor) are documented in this file.

## [2.2.0] - 2026-12-29

### Added
- **Unlimited Multi-Device Extended Monitors (2nd, 3rd, 4th+ Displays):** Replaced single-session host locking with concurrent per-device sessions (`active_keys` + shared `claimed_vdds`), allowing multiple Android devices over USB-C and Wi-Fi to stream simultaneously, each claiming its own independent Virtual Display Driver monitor (up to your GPU and `vdd_settings.xml` `<count>` limit).
- **Non-Overlapping Multi-Monitor Edge Tiling:** Upgraded `position_vdd_by_gdi()` to compute the outer bounding box of all other active monitors so 2nd, 3rd, and 4th+ virtual displays tile cleanly on the requested edge (`Left`, `Right`, `Top`, or `Bottom`) without overlapping.
- **Targeted Per-Monitor Window Rescue:** Disconnecting one extended device now rescues windows strictly from that device's detaching virtual display (`gather_windows_from_rects`) without disturbing secondary physical monitors or other connected Android displays. Zero changes required to `ACS.apk` (`v2.1.0`).

## [2.1.2] - 2026-12-27

### Added
- **Idle Display Watchdog (`auto_collapse_vdd_on_idle`):** When ACS is idle (no phone connected) and a physical monitor (such as HDMI) is active alongside an unused Virtual Display Driver monitor, ACS automatically rescues all windows back to the Primary monitor and detaches VDD within ~3 seconds. In headless mode (no physical monitor active), VDD stays safely attached so open apps keep running uninterrupted until you reconnect your phone or plug in a physical monitor.
- **Upgraded Window Rescue (`gather_windows_to_primary`):** Now rescues minimized windows (updating saved `WINDOWPLACEMENT` coordinates without un-minimizing them), preserves maximized (`IsZoomed`) window state, cascades normal rescued windows inside the taskbar-safe work area (`rcWork`), skips tool windows, and performs a post-detach verification pass. Zero changes required to `ACS.apk` (`v2.1.0`).

## [2.1.1] - 2026-12-25

### Added
- **Windows First-Time Preconfigurer (`ACS-Setup.bat` + upgraded `scripts/setup-windows.ps1`):** Self-elevating double-click setup that scans the PC first (skipping already-installed `adb` and Virtual Display Driver, and preserving existing `settings.json` and `host.json` pairings), installs ACS permanently to `%LOCALAPPDATA%\AutoConnectScreen\`, configures elevated Task Scheduler autostart and Private/Public Firewall rules, and registers ACS in Windows **Installed Apps**.
- **One-Click Uninstaller (`ACS-Uninstall.bat`, Windows Installed Apps, and in-app Uninstall & Cleanup section):** Supports two clean removal scopes — **Additional Setups Only** (`-UninstallExtras`: removes AutoStart task, Firewall rules, and optional VDD/ADB with a physical-monitor safety guard while keeping ACS intact) and **Full Application Uninstall** (`-UninstallAll`: stops ACS, cleans all system setups, removes the Installed Apps entry, self-deletes `%LOCALAPPDATA%\AutoConnectScreen\`, and optionally purges `%APPDATA%\AutoConnectScreen\`). Zero changes required to `ACS.apk` (`v2.1.0`).

## [2.1.0] - 2026-12-22

### Added
- Customizable **2nd Monitor Position** (`Left`, `Right`, `Top`, or `Bottom` relative to the Primary monitor) on both the Android app and Windows desktop GUI, synced live via `CONFIG_REQ` stream flags and applied via Windows `SetDisplayConfig`.

## [2.0.0] - 2026-12-22

### Added
- Revamped Android phone UI with a live **Display Mode Switcher** (**Mirror Main** vs **2nd Monitor**) on the main screen and inside the in-stream floating menu.
- Dynamic Windows Virtual Display Driver attachment (`SetDisplayConfig`) synchronized with the phone's selected mode:
  - **Mirror Main** (or **Disconnect**) automatically gathers off-screen windows back onto the Primary display and detaches the unused virtual monitor whenever a physical display (such as HDMI) is active, preventing wasted GPU rendering and trapped apps.
  - **2nd Monitor (Extend)** dynamically attaches `VDD by MTT` at `1920x1080` alongside the primary monitor so the phone acts as a true second screen.
- Added **Gather Lost Windows** and **Detach 2nd VDD** quick buttons to the Windows desktop GUI.

## [1.0.1] - 2026-12-22

### Fixed
- Fixed Windows tray window rendering glitches when restoring from `--tray` by keeping `winit`/`eframe` viewport visibility state synchronized with Win32 and skipping UI layout while hidden.
- Made background USB/Wi-Fi auto-connect probing silent while the Android app is idle, eliminating flashing `CONNECTING` cards and false `connection closed during handshake` error banners.
- Automatically upgraded Virtual Display Driver out of default `800x600` to `1920x1080` (or exact phone resolution) in headless primary-mirror mode, and added automatic display topology/resolution change detection so aspect ratio, mouse/touch accuracy, and primary monitor mirroring stay in sync when plugging/unplugging HDMI.
- Added single-instance guard in `acs-gui.exe` so launching a second instance focuses the existing tray window instead of conflicting on port `47820` or ADB.
- Added automatic GDI `BitBlt` capture fallback in `capture.rs` when DXGI `DuplicateOutput` returns `Access is denied` on hybrid-GPU laptops.
- Fixed Android **Disconnect** action so it cleanly stops `ConnectionService`, clears the waiting spinner, and restores the **Mirror Laptop** button immediately.

### Added
- Added `-InstallVDD` option to `scripts/setup-windows.ps1` to install `VirtualDrivers.Virtual-Display-Driver` via `winget` for lid-closed headless operation without an HDMI monitor.

## [1.0.0] - 2026-12-22

### Added
- Rebranded project to **ACS (Auto Connect Screen - Mini Device Monitor)** with Windows binaries `acs-gui.exe` / `acs-cli.exe` and Android package `com.autoconnectscreen.client`.
- Persistent Windows host settings stored in `%APPDATA%\AutoConnectScreen\settings.json`.
- Silent tray startup flag (`--tray` / `--minimized`) with optional audible ready chime on login.
- Automatic Wi-Fi reconnection for paired Android devices discovered over mDNS, alongside an always-on incoming TCP `47820` listener.
- Automatic USB-to-Wi-Fi pairing handoff over physical USB loopback (`LINK_LOOPBACK`), silently exchanging and persisting encrypted pairing secrets for future wireless use.
- Primary display mirroring enabled by default on both Windows host (`force_mirror_primary`) and Android client (`mirror`).
- Manual **Mirror Laptop** and **Stop Waiting** controls on Android so devices stay idle until activated by the user.
- Windows setup script (`scripts/setup-windows.ps1`) for elevated Task Scheduler logon startup and Private/Public Windows Firewall rules.
- Repository hygiene audit script (`scripts/check-repo-hygiene.ps1`) to check for secrets, personal paths, AI artifacts, and emojis before publishing.

### Removed
- Stripped upstream `macos/`, `ipad/`, Android TV Leanback metadata/banners, and marketing documentation to debloat both the repository and Android APK.
- Enabled English-only resource filtering (`localeFilters += "en"`), R8 minification, and resource shrinking for lean release APKs.

### Upstream Base
- Forked from [efekurucay/usethatscreen](https://github.com/efekurucay/usethatscreen) `v0.2.10` (MIT License).
