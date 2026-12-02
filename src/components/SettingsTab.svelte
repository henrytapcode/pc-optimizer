<script lang="ts">
  import ToggleSwitch from './ToggleSwitch.svelte';
  import { api, extractErrorMessage, isTauriRuntime } from '../lib/api';
  import type { ThemePreference } from '../lib/theme';
  import type { AppConfig, AutostartStatus, ModuleToggles } from '../lib/types';

  interface Props {
    config: AppConfig;
    themePref: ThemePreference;
    onSelectTheme: (pref: ThemePreference) => void;
    onUpdateConfig: (next: AppConfig) => Promise<void>;
  }

  let { config, themePref, onSelectTheme, onUpdateConfig }: Props = $props();

  let autostart = $state<AutostartStatus | null>(null);
  let autostartBusy = $state(false);
  let autostartNotice = $state<string | null>(null);
  let autostartError = $state<string | null>(null);

  $effect(() => {
    let active = true;
    api
      .getAutostartStatus()
      .then((status) => {
        if (active) autostart = status;
      })
      .catch((err) => {
        if (active) autostartError = extractErrorMessage(err);
      });
    return () => {
      active = false;
    };
  });

  const CORE_MODULES: { key: keyof ModuleToggles; label: string; desc: string }[] = [
    { key: 'ramBoost', label: 'RAM Boost', desc: 'WorkingSet trim, Standby purge & whitelist' },
    { key: 'junkCleaner', label: 'Junk & Browser Cleaner', desc: 'Safe Windows & browser cache scan/clean' },
    { key: 'startupManager', label: 'Startup & Processes', desc: 'StartupApproved toggles & EcoQoS throttle' },
  ];

  const WAVE2_MODULES: { key: keyof ModuleToggles; label: string; desc: string }[] = [
    { key: 'devCleaner', label: 'Dev & Power-User Cleaner', desc: 'npm, pnpm, pip, cargo & stale node_modules' },
    { key: 'diskScanner', label: 'Disk & Large File Scanner', desc: 'Fast folder size breakdown & big files' },
    { key: 'appUninstaller', label: 'App Uninstaller & Leftovers', desc: 'Registry uninstall + AppData leftover scan' },
    { key: 'miniWidget', label: 'Mini Floating Widget', desc: 'Compact RAM/CPU/Net pill (auto-hides fullscreen)' },
  ];

  const UNLOAD_OPTIONS = [
    { sec: 10, label: '10s' },
    { sec: 15, label: '15s' },
    { sec: 30, label: '30s' },
    { sec: 60, label: '60s' },
    { sec: 0, label: 'Keep' },
  ];

  async function toggleModule(key: keyof ModuleToggles) {
    await onUpdateConfig({
      ...config,
      modules: { ...config.modules, [key]: !config.modules[key] },
    });
  }

  async function setUnloadDelay(sec: number) {
    await onUpdateConfig({
      ...config,
      lazyWebviewUnloadSec: sec,
    });
  }

  async function setThreshold(value: number) {
    await onUpdateConfig({
      ...config,
      ram: { ...config.ram, autoBoostThresholdPct: value },
    });
  }

  async function toggleLaunchAtStartup() {
    if (!autostart || autostartBusy) return;
    autostartBusy = true;
    autostartError = null;
    autostartNotice = null;
    try {
      autostart = await api.setLaunchAtStartup(!autostart.launchAtStartup);
      autostartNotice = autostart.launchAtStartup
        ? 'Registered HKCU startup (--minimized).'
        : 'Removed from Windows startup.';
    } catch (err) {
      autostartError = extractErrorMessage(err);
    } finally {
      autostartBusy = false;
    }
  }

  async function toggleElevatedTask() {
    if (!autostart || autostartBusy) return;
    autostartBusy = true;
    autostartError = null;
    autostartNotice = null;
    try {
      autostart = await api.setElevatedStartupTask(!autostart.elevatedTaskEnabled);
      autostartNotice = autostart.elevatedTaskEnabled
        ? 'Elevated Scheduled Task enabled (no UAC on login).'
        : 'Elevated Scheduled Task removed.';
    } catch (err) {
      autostartError = extractErrorMessage(err);
    } finally {
      autostartBusy = false;
    }
  }

  async function handleRelaunchAdmin() {
    if (autostartBusy) return;
    autostartBusy = true;
    autostartError = null;
    autostartNotice = null;
    try {
      const relaunched = await api.relaunchAsAdmin(false);
      if (relaunched) {
        autostart = await api.getAutostartStatus();
        autostartNotice = isTauriRuntime()
          ? 'Launching elevated instance...'
          : 'Simulated Administrator relaunch (Mock Mode).';
      }
    } catch (err) {
      autostartError = extractErrorMessage(err);
    } finally {
      autostartBusy = false;
    }
  }
</script>

{#snippet moduleRow(mod: { key: keyof ModuleToggles; label: string; desc: string })}
  <div class="flex items-center justify-between gap-3 px-3 py-2.5">
    <div class="min-w-0">
      <p class="text-[12px] font-medium" style="color: var(--win-text);">{mod.label}</p>
      <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);">{mod.desc}</p>
    </div>
    <ToggleSwitch
      checked={config.modules[mod.key]}
      ariaLabel="Toggle {mod.label}"
      onToggle={() => toggleModule(mod.key)}
    />
  </div>
{/snippet}

<div class="space-y-4 p-3.5">
  <section>
    <h2 class="win-section-title mb-1.5 px-0.5">Appearance</h2>
    <div class="win-list">
      <div class="flex items-center justify-between gap-3 px-3 py-2.5">
        <div class="min-w-0">
          <p class="text-[12px] font-medium" style="color: var(--win-text);">App theme</p>
          <p class="text-[11px]" style="color: var(--win-text-tertiary);">
            Follow Windows Light/Dark or pick one
          </p>
        </div>
        <div class="win-segmented shrink-0 text-[11px]">
          {#each (['system', 'light', 'dark'] as const) as opt}
            <button
              type="button"
              onclick={() => onSelectTheme(opt)}
              data-active={themePref === opt ? 'true' : 'false'}
              class="win-segment px-2 py-1 capitalize"
            >
              {opt}
            </button>
          {/each}
        </div>
      </div>
    </div>
  </section>

  <section>
    <div class="mb-1.5 flex items-center justify-between px-0.5">
      <h2 class="win-section-title">Startup &amp; Elevation</h2>
      {#if autostart}
        <span
          class="rounded px-1.5 py-0.5 text-[10px] font-medium"
          style={autostart.isElevated
            ? 'background: var(--win-success-bg); color: var(--win-success-text);'
            : 'background: var(--win-caution-bg); color: var(--win-caution-text);'}
        >
          {autostart.isElevated ? 'Administrator' : 'Standard User'}
        </span>
      {/if}
    </div>

    <div class="win-list">
      {#if autostart}
        <div class="flex items-center justify-between gap-3 px-3 py-2.5">
          <div class="min-w-0">
            <p class="text-[12px] font-medium" style="color: var(--win-text);">Launch at Windows startup</p>
            <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);">
              HKCU Run key with --minimized (no UAC)
            </p>
          </div>
          <ToggleSwitch
            checked={autostart.launchAtStartup}
            disabled={autostartBusy}
            ariaLabel="Toggle Launch at Windows startup"
            onToggle={toggleLaunchAtStartup}
          />
        </div>

        <div class="flex items-center justify-between gap-3 px-3 py-2.5">
          <div class="min-w-0">
            <p class="text-[12px] font-medium" style="color: var(--win-text);">Auto-elevate on login</p>
            <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);">
              Scheduled Task (\PcOptimizerAutoStart, skips UAC)
            </p>
          </div>
          <ToggleSwitch
            checked={autostart.elevatedTaskEnabled}
            disabled={autostartBusy}
            ariaLabel="Toggle Auto-elevate on login"
            onToggle={toggleElevatedTask}
          />
        </div>

        {#if !autostart.isElevated}
          <div class="px-3 py-2.5">
            <button
              type="button"
              disabled={autostartBusy}
              onclick={handleRelaunchAdmin}
              class="win-btn w-full py-1.5 text-[12px]"
            >
              {autostartBusy ? 'Working...' : 'Restart as Administrator'}
            </button>
          </div>
        {/if}
      {/if}
    </div>

    {#if autostartNotice}
      <p class="win-infobar-success mt-2 px-3 py-1.5 text-[11px]">{autostartNotice}</p>
    {/if}
    {#if autostartError}
      <p class="win-infobar-danger mt-2 px-3 py-1.5 text-[11px]">{autostartError}</p>
    {/if}
  </section>

  <section>
    <h2 class="win-section-title mb-1.5 px-0.5">Memory hygiene</h2>
    <div class="win-list">
      <div class="px-3 py-2.5">
        <p class="text-[12px] font-medium" style="color: var(--win-text);">
          Unload WebView2 when hidden
        </p>
        <p class="mt-0.5 text-[11px]" style="color: var(--win-text-tertiary);">
          Destroys UI process after idle timeout to keep tray RAM under 10 MB
        </p>
        <div class="win-segmented win-segmented-fill mt-2 text-[11px]">
          {#each UNLOAD_OPTIONS as opt}
            <button
              type="button"
              onclick={() => setUnloadDelay(opt.sec)}
              data-active={config.lazyWebviewUnloadSec === opt.sec ? 'true' : 'false'}
              class="win-segment py-1"
            >
              {opt.label}
            </button>
          {/each}
        </div>
      </div>

      <div class="px-3 py-2.5">
        <div class="flex items-center justify-between text-[12px]">
          <span class="font-medium" style="color: var(--win-text);">Auto-Boost threshold</span>
          <span class="tabular-nums font-semibold" style="color: var(--win-accent-soft);">
            {config.ram.autoBoostThresholdPct}%
          </span>
        </div>
        <input
          type="range"
          min="60"
          max="95"
          step="1"
          value={config.ram.autoBoostThresholdPct}
          onchange={(e) => setThreshold(Number((e.currentTarget as HTMLInputElement).value))}
          class="win-range mt-2 w-full"
        />
      </div>
    </div>
  </section>

  <section>
    <h2 class="win-section-title mb-1.5 px-0.5">Core modules</h2>
    <div class="win-list">
      {#each CORE_MODULES as mod}
        {@render moduleRow(mod)}
      {/each}
    </div>
  </section>

  <section>
    <div class="mb-1.5 flex items-center justify-between px-0.5">
      <h2 class="win-section-title">Extension modules</h2>
      <span class="text-[11px]" style="color: var(--win-text-tertiary);">Opt-in</span>
    </div>
    <div class="win-list">
      {#each WAVE2_MODULES as mod}
        {@render moduleRow(mod)}
      {/each}
    </div>
  </section>

  <p class="pb-1 text-center text-[11px]" style="color: var(--win-text-tertiary);">
    {isTauriRuntime() ? 'Windows Tauri v2' : 'Browser Preview · Mock Mode'} · v0.1.0
  </p>
</div>
