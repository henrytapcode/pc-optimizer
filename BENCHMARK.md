# Real-Machine Benchmark & Verification Checklist

Run these checks on a real Windows 10/11 machine using the `pc-optimizer.exe` portable binary or NSIS installer from GitHub Actions (`pc-optimizer-windows-x64`) or GitHub Releases.

## 1. Idle Tray RAM & Lazy WebView2 Hygiene (Target: <10 MB Idle)

1. Launch `pc-optimizer.exe --minimized` (or open the app, then click outside the flyout to hide it).
2. Open **Task Manager -> Details** (or Process Explorer) and filter by `pc-optimizer.exe` and `msedgewebview2.exe`.
3. Wait `20s` (default `lazyWebviewUnloadSec = 15s`) with Mini Floating Widget turned **Off**.
4. Record:
   - `pc-optimizer.exe` Private Working Set (Target: **<10 MB**).
   - Child `msedgewebview2.exe` processes owned by `pc-optimizer.exe` (Target: **0 processes**).
   - Background CPU usage over 60s (Target: **~0.0% - 0.2%**).
5. Click the tray icon to reopen the flyout:
   - Verify flyout appears cleanly at bottom-right above the taskbar without clipping or horizontal overflow.
   - Verify clicking outside hides the flyout and destroys the WebView2 child process again after the configured delay.

## 2. Core Modules (Wave 1)

- **RAM Boost (Standard User vs Elevated):**
  - Click **Boost Now** as Standard User -> confirm working sets trim and foreground app + whitelisted processes (`code.exe`, `discord.exe`, `obs64.exe`) are untouched.
  - Click **Restart as Administrator** in Settings -> verify UAC prompt, old tray instance exits, elevated instance shows **Administrator** badge, and **Boost Now** reports `Standby purged`.
- **Junk Cleaner:**
  - Click **Scan** -> verify non-zero dry-run sizes for Windows/browser caches; clean a safe category (`user_temp`) and confirm no browser logins/cookies are affected.
- **Startup & Processes:**
  - Toggle one non-critical HKCU startup app off/on -> verify Task Manager -> Startup Apps reflects the `StartupApproved` state.
  - Toggle Eco Mode on a non-protected user process -> verify leaf icon appears in Task Manager.
  - Verify protected system processes (`explorer.exe`, `dwm.exe`, `lsass.exe`, `csrss.exe`) cannot be terminated or throttled.

## 3. Extension Modules (Wave 2)

Enable modules one by one in **Settings -> Extension Modules**:
- **Dev Cleaner:** Scan global caches; add a test project root and verify stale `node_modules`/`target` detection respects `staleDaysThreshold` and sibling manifest (`package.json` / `Cargo.toml`) checks.
- **Disk Scanner:** Scan a drive or folder, test **Cancel** mid-scan, and test **Reveal in Explorer** on a result row.
- **App Uninstaller:** Search installed apps, verify native uninstaller launches cleanly, and inspect AppData leftover scan results before deleting anything.
- **Mini Floating Widget:**
  - Enable toggle -> verify `248x36` pill appears without stealing focus, drags smoothly, and displays live RAM/CPU/Net down/up throughput.
  - Open a fullscreen app/video/game -> verify widget auto-hides within ~3 seconds and reappears on exit.
  - Disable toggle -> verify widget WebView2 destroys immediately.

## 4. Startup & Scheduled Task (Wave 3)

1. In **Settings -> Startup & Elevation**, toggle **Launch at Windows startup** on:
   - Verify `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\PcOptimizer` contains `"<full-path>\pc-optimizer.exe" --minimized`.
2. Toggle **Auto-elevate on login** on:
   - Approve UAC prompt (if not already elevated).
   - Verify Task Scheduler lists `\PcOptimizerAutoStart` configured with **Run with highest privileges** at **At log on**, and `HKCU\...\Run\PcOptimizer` was automatically cleared to prevent duplicate launches.
3. Sign out / reboot Windows -> confirm `pc-optimizer.exe` starts silently in the system tray (`--minimized`) with **Administrator** badge and zero UAC popup.

## Benchmark Log Template

| Scenario | Working Set (MB) | WebView2 Children | CPU (%) | Notes |
| :--- | ---: | ---: | ---: | :--- |
| Tray idle (`--minimized`, widget off) | | | | |
| Flyout open (RAM tab) | | | | |
| Flyout hidden + 20s wait | | | | |
| Mini Floating Widget active | | | | |
