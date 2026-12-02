<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import Header from './components/Header.svelte';
  import RamTab from './components/RamTab.svelte';
  import CleanerTab from './components/CleanerTab.svelte';
  import DevCleanerTab from './components/DevCleanerTab.svelte';
  import DiskScannerTab from './components/DiskScannerTab.svelte';
  import UninstallerTab from './components/UninstallerTab.svelte';
  import StartupTab from './components/StartupTab.svelte';
  import SettingsTab from './components/SettingsTab.svelte';
  import MiniWidget from './components/MiniWidget.svelte';
  import { api, isTauriRuntime } from './lib/api';
  import { visibleTabs } from './lib/format';
  import {
    applyTheme,
    nextThemePreference,
    readThemePreference,
    saveThemePreference,
    subscribeThemeChanges,
    type ThemePreference,
  } from './lib/theme';
  import type { AppConfig, SystemSnapshot, TabId } from './lib/types';

  let config = $state<AppConfig | null>(null);
  let snapshot = $state<SystemSnapshot | null>(null);
  let activeTab = $state<TabId>('ram');
  let themePref = $state<ThemePreference>(readThemePreference());
  let previewShowWidget = $state(false);
  const inTauri = isTauriRuntime();

  const tabs = $derived(
    config ? visibleTabs(config.modules) : (['ram', 'cleaner', 'startup', 'settings'] as TabId[]),
  );

  $effect(() => {
    if (!tabs.includes(activeTab)) {
      activeTab = tabs[0] ?? 'settings';
    }
  });

  function handleCycleTheme() {
    const next = nextThemePreference(themePref);
    themePref = next;
    saveThemePreference(next);
  }

  function handleSelectTheme(pref: ThemePreference) {
    themePref = pref;
    saveThemePreference(pref);
  }

  async function refreshSnapshot() {
    snapshot = await api.getSystemSnapshot();
  }

  async function handleUpdateConfig(next: AppConfig) {
    config = await api.saveConfig(next);
  }

  onMount(() => {
    applyTheme(themePref);
    const unsubscribeTheme = subscribeThemeChanges((pref) => {
      themePref = pref;
    });

    let active = true;
    let unlistenConfig: (() => void) | null = null;

    (async () => {
      const [cfg, snap] = await Promise.all([api.getConfig(), api.getSystemSnapshot()]);
      if (!active) return;
      config = cfg;
      snapshot = snap;

      if (inTauri) {
        try {
          const unlisten = await listen<AppConfig>('config-updated', (event) => {
            if (active && event.payload) {
              config = event.payload;
            }
          });
          if (active) {
            unlistenConfig = unlisten;
          } else {
            unlisten();
          }
        } catch {
          // Ignore event listener errors if window closes during setup
        }
      }
    })();

    const timer = window.setInterval(() => {
      api.getSystemSnapshot().then((snap) => {
        if (active) snapshot = snap;
      });
    }, 2000);

    return () => {
      active = false;
      window.clearInterval(timer);
      unsubscribeTheme();
      if (unlistenConfig) {
        unlistenConfig();
      }
    };
  });
</script>

<div
  class={inTauri
    ? 'h-full w-full'
    : 'flex min-h-full w-full flex-col items-center justify-center gap-3 p-0 sm:p-4'}
  style={inTauri ? undefined : 'background: var(--win-backdrop);'}
>
  {#if !inTauri}
    <div class="flex w-full max-w-[380px] flex-wrap items-center justify-between gap-2 px-2 pt-2 text-[11px] sm:px-0 sm:pt-0" style="color: var(--win-text-secondary);">
      <span class="font-medium">Windows 11 Tray Flyout · 380 × 600</span>
      <div class="flex items-center gap-1.5">
        <div class="win-segmented text-[10px]">
          {#each (['system', 'light', 'dark'] as const) as opt}
            <button
              type="button"
              onclick={() => handleSelectTheme(opt)}
              data-active={themePref === opt ? 'true' : 'false'}
              class="win-segment px-2 py-0.5 capitalize"
            >
              {opt}
            </button>
          {/each}
        </div>
        <button
          type="button"
          onclick={() => (previewShowWidget = !previewShowWidget)}
          class="win-btn px-2 py-0.5 text-[10px]"
        >
          {previewShowWidget ? 'Hide Pill' : 'Pill'}
        </button>
      </div>
    </div>

    {#if previewShowWidget}
      <div class="h-[36px] w-[248px]">
        <MiniWidget embedded />
      </div>
    {/if}
  {/if}

  <main
    class="flex flex-col overflow-hidden {inTauri
      ? 'h-full w-full'
      : 'h-[600px] w-full max-w-[380px] rounded-[10px]'}"
    style="background: var(--win-bg); color: var(--win-text); {inTauri
      ? ''
      : 'border: 1px solid var(--win-stroke); box-shadow: var(--win-shadow-window);'}"
  >
    <Header
      {snapshot}
      {tabs}
      {activeTab}
      {themePref}
      onSelectTab={(tab) => (activeTab = tab)}
      onCycleTheme={handleCycleTheme}
      onHide={() => api.hideFlyoutWindow()}
    />

    <div class="thin-scroll min-h-0 flex-1 overflow-y-auto">
      {#if !config}
        <div class="flex h-full items-center justify-center text-[12px]" style="color: var(--win-text-secondary);">
          Loading PC Optimizer...
        </div>
      {:else if activeTab === 'ram'}
        <RamTab
          {snapshot}
          {config}
          onUpdateConfig={handleUpdateConfig}
          onRefreshSnapshot={refreshSnapshot}
        />
      {:else if activeTab === 'cleaner'}
        <CleanerTab />
      {:else if activeTab === 'dev'}
        <DevCleanerTab {config} onUpdateConfig={handleUpdateConfig} />
      {:else if activeTab === 'disk'}
        <DiskScannerTab />
      {:else if activeTab === 'apps'}
        <UninstallerTab />
      {:else if activeTab === 'startup'}
        <StartupTab />
      {:else}
        <SettingsTab
          {config}
          {themePref}
          onSelectTheme={handleSelectTheme}
          onUpdateConfig={handleUpdateConfig}
        />
      {/if}
    </div>
  </main>
</div>
