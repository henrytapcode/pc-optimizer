<script lang="ts">
  import type { SystemSnapshot, TabId } from '../lib/types';

  interface Props {
    snapshot: SystemSnapshot | null;
    tabs: TabId[];
    activeTab: TabId;
    onSelectTab: (tab: TabId) => void;
    onHide: () => void;
  }

  let { snapshot, tabs, activeTab, onSelectTab, onHide }: Props = $props();

  const TAB_LABELS: Record<TabId, string> = {
    ram: 'Boost',
    cleaner: 'Clean',
    dev: 'Dev',
    disk: 'Disk',
    apps: 'Apps',
    startup: 'Startup',
    settings: 'Settings',
  };

  const navCols = $derived(tabs.length > 4 ? 4 : Math.max(1, tabs.length));
</script>

<header class="shrink-0 border-b border-white/[0.08] bg-[#101622]/95 px-3.5 pt-3 pb-2.5">
  <div class="flex items-center justify-between gap-2">
    <div class="flex items-center gap-2.5 min-w-0">
      <div
        class="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-sky-500/15 ring-1 ring-sky-400/30"
      >
        <svg class="h-4 w-4 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
        </svg>
      </div>
      <div class="min-w-0">
        <div class="flex items-center gap-1.5">
          <h1 class="truncate text-[13px] font-semibold tracking-tight text-slate-100">
            PC Optimizer
          </h1>
          {#if snapshot}
            <span
              class="rounded px-1.5 py-0.5 text-[10px] font-medium {snapshot.isElevated
                ? 'bg-emerald-500/15 text-emerald-300 ring-1 ring-emerald-400/25'
                : 'bg-slate-700/60 text-slate-300'}"
            >
              {snapshot.isElevated ? 'Admin' : 'User'}
            </span>
          {/if}
        </div>
        <p class="tabular-nums text-[11px] text-slate-400">
          {#if snapshot}
            CPU {snapshot.cpuUsagePct.toFixed(0)}% · RAM {snapshot.memoryUsagePct}%
          {:else}
            Monitoring...
          {/if}
        </p>
      </div>
    </div>

    <button
      type="button"
      onclick={onHide}
      title="Hide to system tray"
      aria-label="Hide to system tray"
      class="pressable flex h-7 w-7 items-center justify-center rounded-md text-slate-400 hover:bg-white/[0.07] hover:text-slate-100"
    >
      <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12" />
      </svg>
    </button>
  </div>

  <nav
    class="mt-2.5 grid gap-1 rounded-lg bg-[#0b0f17] p-1 ring-1 ring-white/[0.06]"
    style="grid-template-columns: repeat({navCols}, minmax(0, 1fr));"
  >
    {#each tabs as tab}
      <button
        type="button"
        onclick={() => onSelectTab(tab)}
        class="pressable truncate rounded-md px-1.5 py-1.5 text-[11px] font-medium {activeTab === tab
          ? 'bg-sky-500/20 text-sky-300 ring-1 ring-sky-400/30'
          : 'text-slate-400 hover:bg-white/[0.04] hover:text-slate-200'}"
      >
        {TAB_LABELS[tab]}
      </button>
    {/each}
  </nav>
</header>
