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
  import { api, isTauriRuntime } from './lib/api';
  import { visibleTabs } from './lib/format';
  import type { AppConfig, SystemSnapshot, TabId } from './lib/types';

  let config = $state<AppConfig | null>(null);
  let snapshot = $state<SystemSnapshot | null>(null);
  let activeTab = $state<TabId>('ram');
  const inTauri = isTauriRuntime();

  const tabs = $derived(
    config ? visibleTabs(config.modules) : (['ram', 'cleaner', 'startup', 'settings'] as TabId[]),
  );

  $effect(() => {
    if (!tabs.includes(activeTab)) {
      activeTab = tabs[0] ?? 'settings';
    }
  });

  async function refreshSnapshot() {
    snapshot = await api.getSystemSnapshot();
  }

  async function handleUpdateConfig(next: AppConfig) {
    config = await api.saveConfig(next);
  }

  onMount(() => {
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
      if (unlistenConfig) {
        unlistenConfig();
      }
    };
  });
</script>

<div
  class={inTauri
    ? 'h-full w-full'
    : 'flex min-h-full w-full flex-col items-center justify-center bg-[#06090f] p-4'}
>
  {#if !inTauri}
    <div class="mb-2.5 flex items-center gap-2 text-[11px] text-slate-400">
      <span class="h-2 w-2 rounded-full bg-sky-400"></span>
      <span>PC Optimizer Flyout Preview (380 × 600 · Mock Win32 Bridge)</span>
    </div>
  {/if}

  <main
    class="flex flex-col overflow-hidden bg-[#0c1017] text-slate-100 {inTauri
      ? 'h-full w-full'
      : 'h-[600px] w-full max-w-[380px] rounded-2xl border border-white/[0.12] shadow-2xl shadow-black/70'}"
  >
    <Header
      {snapshot}
      {tabs}
      {activeTab}
      onSelectTab={(tab) => (activeTab = tab)}
      onHide={() => api.hideFlyoutWindow()}
    />

    <div class="thin-scroll min-h-0 flex-1 overflow-y-auto">
      {#if !config}
        <div class="flex h-full items-center justify-center text-[12px] text-slate-400">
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
        <SettingsTab {config} onUpdateConfig={handleUpdateConfig} />
      {/if}
    </div>
  </main>
</div>
