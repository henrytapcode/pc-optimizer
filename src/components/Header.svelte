<script lang="ts">
  import type { ThemePreference } from '../lib/theme';
  import type { SystemSnapshot, TabId } from '../lib/types';

  interface Props {
    snapshot: SystemSnapshot | null;
    tabs: TabId[];
    activeTab: TabId;
    themePref: ThemePreference;
    onSelectTab: (tab: TabId) => void;
    onCycleTheme: () => void;
    onHide: () => void;
  }

  let { snapshot, tabs, activeTab, themePref, onSelectTab, onCycleTheme, onHide }: Props = $props();

  const TAB_LABELS: Record<TabId, string> = {
    ram: 'Boost',
    cleaner: 'Clean',
    dev: 'Dev',
    disk: 'Disk',
    apps: 'Apps',
    startup: 'Startup',
    settings: 'Settings',
  };

  const themeLabel = $derived(
    themePref === 'system' ? 'Theme: System' : themePref === 'light' ? 'Theme: Light' : 'Theme: Dark',
  );
</script>

<header
  class="shrink-0"
  style="background: var(--win-bg-alt); border-bottom: 1px solid var(--win-stroke);"
>
  <div class="flex items-center justify-between gap-2 px-3.5 pt-2.5 pb-1.5">
    <div class="flex min-w-0 items-center gap-2">
      <svg
        class="h-4 w-4 shrink-0"
        style="color: var(--win-accent);"
        viewBox="0 0 20 20"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        aria-hidden="true"
      >
        <rect x="2.5" y="3.5" width="15" height="11" rx="2" />
        <path stroke-linecap="round" d="M6.5 17h7M10 14.5V17M6.5 9.5l2.2 2 4.8-4.5" />
      </svg>

      <div class="flex min-w-0 items-baseline gap-2">
        <h1 class="truncate text-[13px] font-semibold tracking-[-0.01em]" style="color: var(--win-text);">
          PC Optimizer
        </h1>
        {#if snapshot}
          <span class="tabular-nums shrink-0 text-[11px]" style="color: var(--win-text-tertiary);">
            CPU {snapshot.cpuUsagePct.toFixed(0)}% · RAM {snapshot.memoryUsagePct}%
          </span>
        {/if}
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-0.5">
      {#if snapshot?.isElevated}
        <span
          title="Running as Administrator"
          class="mr-1 inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium"
          style="background: var(--win-success-bg); color: var(--win-success-text);"
        >
          <svg class="h-3 w-3" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
            <path stroke-linejoin="round" d="M8 2L3 4v3.8c0 3 2.1 5.3 5 6.2 2.9-.9 5-3.2 5-6.2V4L8 2z" />
          </svg>
          Admin
        </span>
      {/if}

      <button
        type="button"
        onclick={onCycleTheme}
        title={`${themeLabel} (click to switch)`}
        aria-label={themeLabel}
        class="win-btn-subtle flex h-7 w-7 items-center justify-center"
      >
        {#if themePref === 'light'}
          <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6">
            <circle cx="10" cy="10" r="3.5" />
            <path stroke-linecap="round" d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4" />
          </svg>
        {:else if themePref === 'dark'}
          <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6">
            <path stroke-linecap="round" stroke-linejoin="round" d="M15.8 12.6A6.5 6.5 0 0 1 7.4 4.2a6.5 6.5 0 1 0 8.4 8.4z" />
          </svg>
        {:else}
          <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6">
            <circle cx="10" cy="10" r="6.5" />
            <path d="M10 3.5a6.5 6.5 0 0 1 0 13V3.5z" fill="currentColor" stroke="none" />
          </svg>
        {/if}
      </button>

      <button
        type="button"
        onclick={onHide}
        title="Hide to system tray"
        aria-label="Hide to system tray"
        class="win-btn-subtle flex h-7 w-7 items-center justify-center"
      >
        <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6">
          <path stroke-linecap="round" d="M5 5l10 10M15 5L5 15" />
        </svg>
      </button>
    </div>
  </div>

  <nav
    aria-label="Primary sections"
    class="no-scrollbar flex items-center overflow-x-auto {tabs.length >= 6 ? 'justify-between px-2' : 'gap-0.5 px-2.5'}"
  >
    {#each tabs as tab}
      {@const isActive = activeTab === tab}
      <button
        type="button"
        onclick={() => onSelectTab(tab)}
        aria-current={isActive ? 'page' : undefined}
        class="relative shrink-0 rounded-t-[5px] py-2 text-[12px] transition-colors {tabs.length >= 6
          ? 'px-1.5'
          : 'px-2.5'} {isActive ? 'font-semibold' : 'font-normal'}"
        style="color: {isActive ? 'var(--win-text)' : 'var(--win-text-secondary)'};"
      >
        {TAB_LABELS[tab]}
        {#if isActive}
          <span
            class="absolute right-1.5 bottom-0 left-1.5 h-[2.5px] rounded-full"
            style="background: var(--win-accent);"
          ></span>
        {/if}
      </button>
    {/each}
  </nav>
</header>
