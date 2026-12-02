# PC Optimizer

Lightweight local Windows system-tray optimizer inspired by Microsoft PC Manager, built with **Rust + Tauri v2 (Lazy WebView2)**, direct Win32 `windows-sys` APIs, and **Svelte 5**.

## Features

### Core Modules (Enabled by Default)
- **Ultra-low Idle RAM (<10 MB):** Automatically destroys the WebView2 UI after a configurable idle timeout (default `15s`) while keeping the Rust tray icon and background monitor alive.
- **Win32 RAM Boost:** Trims background process working sets (`EmptyWorkingSet`), skips active foreground windows & whitelisted processes, pauses auto-boost during fullscreen apps/games, and purges the Standby list when elevated.
- **Safe Junk & Browser Cleaner:** Dry-run scan before cleanup, handle-bound Win32 deletion, reparse-point/symlink guards, never touches browser cookies or passwords.
- **Startup & Process Manager:** Non-destructive `StartupApproved` toggle + Windows 11 Efficiency Mode (EcoQoS) and protected-process guards.

### Extension Modules (Opt-In in Settings)
- **Dev & Power-User Cleaner:** Scans/cleans 8 allowlisted dev caches (npm, pnpm, yarn, pip, uv, cargo, Gradle, NuGet) and stale `node_modules`/`target` folders with sibling manifest verification.
- **Disk & Large File Scanner:** Parallel folder-size breakdown + large-file finder with cancellation and Explorer reveal.
- **App Uninstaller & Leftovers:** WOW64-aware Registry app list, safe native uninstaller launcher, and allowlisted AppData/ProgramData leftover cleanup.
- **Mini Floating Widget:** Always-on-top compact RAM/CPU/Net pill (`248x36`) that auto-hides in fullscreen and destroys its WebView immediately when turned off.

### Startup & Elevation
- **Launch at Windows startup (`--minimized`):** Registers `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\PcOptimizer` to start silently in the system tray without UAC.
- **Auto-elevate on login (Scheduled Task):** Optional `\PcOptimizerAutoStart` Scheduled Task (`/RL HIGHEST /SC ONLOGON`) so elevated features (Standby RAM purge, system junk cleanup, HKLM startup toggles) work without a UAC prompt at every login.
- **Restart as Administrator:** On-demand UAC relaunch directly from Settings.

## Development

```bash
pnpm install
pnpm run dev      # Local browser preview (uses interactive mock bridge outside Tauri)
pnpm run check    # TypeScript & Svelte typecheck
pnpm run test     # Vitest unit tests
pnpm run build    # Production frontend bundle
```

## Building & Releasing via GitHub Actions

- **CI Builds:** Every push to `main` (or manual `workflow_dispatch`) runs `svelte-check`, `vitest`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, and builds both the portable `pc-optimizer.exe` and NSIS installer on `windows-latest` as the `pc-optimizer-windows-x64` workflow artifact.
- **GitHub Releases:** Tagging a release automatically publishes both binaries to GitHub Releases:

```bash
git tag v0.1.0
git push origin v0.1.0
```

## Real-Machine Verification

See [BENCHMARK.md](BENCHMARK.md) for the Windows RAM/CPU benchmark and smoke-test checklist.
