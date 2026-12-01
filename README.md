# PC Optimizer

Lightweight local Windows system-tray optimizer inspired by Microsoft PC Manager, built with **Rust + Tauri v2 (Lazy WebView)** and **Svelte 5**.

## Highlights

- **Ultra-low idle RAM (<10 MB):** Automatically unloads the WebView2 UI after a configurable idle timeout (default 15s) while keeping the Rust tray icon and monitor alive.
- **Real Win32 RAM Boost:** Trims background process working sets (`EmptyWorkingSet`), skips active foreground windows & whitelisted processes, and optionally purges the Standby list when elevated.
- **Safe Junk & Browser Cleaner:** Dry-run scan before cleanup, strict allowlisted targets only, reparse-point/symlink protection, never touches browser cookies or passwords.
- **Startup & Process Manager:** Non-destructive `StartupApproved` toggle + Windows 11 Efficiency Mode (EcoQoS) and protected-process guards.
- **Modular by Design:** Toggle modules independently in `config.json`.

## Development

```bash
pnpm install
pnpm run dev      # Local browser preview (uses interactive mock bridge outside Tauri)
pnpm run check    # TypeScript & Svelte typecheck
pnpm run test     # Vitest unit tests
pnpm run build    # Production frontend bundle
```

## Building Windows `.exe` via GitHub Actions

Push to `main` or manually trigger **Build Windows App** in the GitHub Actions tab to run frontend checks, `cargo test`, `cargo clippy`, and compile both the portable `pc-optimizer.exe` and NSIS installer on `windows-latest`.
