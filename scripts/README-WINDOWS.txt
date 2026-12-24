====================================================================
  ACS (Auto Connect Screen - Mini Device Monitor)
  Windows First-Time Setup & Quick-Start Guide
====================================================================

What is in this folder:
  - ACS-Setup.bat       : Double-click once to install and configure ACS
  - ACS-Uninstall.bat   : Double-click to remove setups or uninstall ACS
  - acs-gui.exe         : Main ACS desktop host (runs silently in tray)
  - acs-cli.exe         : Optional command-line host
  - setup-windows.ps1   : PowerShell backend used by the .bat launchers


--------------------------------------------------------------------
1. FIRST-TIME WINDOWS SETUP (DO THIS ONCE)
--------------------------------------------------------------------
1. Keep all files in this folder together (if downloaded as a ZIP,
   extract the ZIP first).
2. Double-click "ACS-Setup.bat" and click "Yes" on the Administrator
   (UAC) prompt.
3. Wait for the setup checklist to finish:
   - Installs ACS permanently into:
       %LOCALAPPDATA%\AutoConnectScreen\
     (You can safely delete or move this download folder afterward.)
   - Scans your PC for ADB (Android Platform-Tools) and installs it
     automatically if missing (required for USB-C connections).
   - Registers "ACS AutoStart" in Windows Task Scheduler so ACS
     starts automatically and silently in the system tray every time
     you log into Windows (no popups, no manual launch needed).
   - Configures Windows Firewall rules (TCP 47820 and UDP 5353) for
     both Private and Public networks (including phone hotspots).
   - Registers ACS in Windows Settings -> Apps -> Installed Apps.
   - Checks if Virtual Display Driver (VDD) is installed:
       * If already installed: skips automatically.
       * If not installed: asks once if you want to install it.
         Choose "Y" if you plan to use ACS with your laptop lid
         closed (no HDMI monitor) or as a 2nd extended monitor.
         When VDD Control opens, click "Install" once.
   - Starts ACS immediately in the system tray.

Note: Re-running ACS-Setup.bat later on an already configured PC is
completely safe. It scans your system first, skips drivers that are
already installed, and keeps your saved settings and paired phones.


--------------------------------------------------------------------
2. FIRST-TIME ANDROID PHONE SETUP
--------------------------------------------------------------------
1. Install "ACS.apk" on your Android phone or tablet (Android 7.1+).
2. For USB-C use (recommended for first-time pairing and lowest lag):
   - On your phone, open Settings -> About phone -> tap "Build
     number" 7 times to enable Developer Options.
   - Open Settings -> System -> Developer Options -> turn ON
     "USB Debugging".
   - Plug your phone into the laptop with a data-capable USB-C cable.
   - Set USB mode to "File Transfer (MTP)" (not Charging Only or
     USB Tethering).
   - Tap "Allow" on the "Allow USB debugging?" prompt on your phone
     and check "Always allow from this computer".
3. Open the ACS app on your phone and tap "Mirror Laptop".
   - Your first USB-C connection automatically exchanges and saves
     encrypted Wi-Fi pairing keys on both devices.
   - After that, you can unplug USB and reconnect wirelessly over
     the same Wi-Fi network or your phone's mobile hotspot.


--------------------------------------------------------------------
3. DAILY USE & DISPLAY MODES
--------------------------------------------------------------------
- Silent Startup:
    After you boot your laptop and sign into Windows, ACS launches
    automatically in the system tray (bottom-right arrow near the
    clock) and plays a short ready chime so you know it is running.
- Mirror Main vs. 2nd Monitor:
    In the Android app (before or during a session), switch between:
      * Mirror Main  : Mirrors your primary laptop screen onto your
                       phone as a portable mini-monitor.
      * 2nd Monitor  : Turns your phone into an extended 2nd display
                       (requires Virtual Display Driver).
- 2nd Monitor Position:
    Choose Left, Right, Top, or Bottom placement in either the phone
    app or the ACS desktop window.
- Lost Windows / Unused Virtual Display:
    When you switch back to Mirror Main or disconnect while an HDMI
    monitor is plugged in, ACS automatically moves off-screen windows
    back to your main display and detaches the virtual monitor. You
    can also click "Gather Lost Windows" or "Detach 2nd VDD" anytime
    inside the ACS desktop window.
- Closing the Window:
    Clicking "X" hides ACS back to the system tray. Only clicking
    "Quit" stops the background host.


--------------------------------------------------------------------
4. ONE-CLICK UNINSTALL
--------------------------------------------------------------------
You can uninstall cleanly in any of three ways:

  A) Double-click "ACS-Uninstall.bat" (here or in
     %LOCALAPPDATA%\AutoConnectScreen\) and choose:
       [1] Remove additional setups only (AutoStart task, Firewall
           rules, and optional VDD/ADB) - keeps ACS and pairings.
       [2] Uninstall ACS completely (stops app, removes setups,
           Installed Apps entry, app folder, and optional pairings).

  B) Inside the ACS desktop window:
     Expand "Uninstall & Cleanup" at the bottom and click either
     "Remove Extra Setups" or "Uninstall ACS" (confirmation required).

  C) Windows Settings:
     Open Settings -> Apps -> Installed Apps -> find
     "ACS - Auto Connect Screen" -> click "Uninstall".


--------------------------------------------------------------------
5. QUICK TROUBLESHOOTING
--------------------------------------------------------------------
- Phone stuck on "Waiting for laptop" over USB:
    Make sure you are using a data-capable USB cable, USB Debugging
    is ON, and USB mode is "File Transfer (MTP)".
- Phone cannot find PC over public/school/office Wi-Fi:
    Many restricted Wi-Fi networks block local discovery (mDNS).
    Use USB-C, your phone's mobile hotspot, or enter your PC's IP
    manually in the ACS Android app menu.
- Pre-boot / Windows Login Screen:
    ACS runs after Windows sign-in. It cannot show BIOS menus or the
    Windows lock screen. Enter your PIN/password, wait for the ready
    chime, then tap "Mirror Laptop" on your phone.


--------------------------------------------------------------------
6. CREDITS & LICENSE
--------------------------------------------------------------------
ACS (Auto Connect Screen - Mini Device Monitor) is a modified
derivative of "Use That Screen" (v0.2.10), originally created by
efekurucay:
  https://github.com/efekurucay/usethatscreen

All core streaming, protocol, screen capture, hardware encoding,
and input injection foundations come from the upstream Use That
Screen project.

Licensed under the MIT License.
====================================================================
