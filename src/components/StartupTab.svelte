<script lang="ts">
  import ToggleSwitch from './ToggleSwitch.svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes } from '../lib/format';
  import type { ProcessInfo, StartupItem } from '../lib/types';

  let subTab = $state<'startup' | 'processes'>('startup');
  let startupItems = $state<StartupItem[]>([]);
  let processes = $state<ProcessInfo[]>([]);
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);

  async function loadData() {
    loading = true;
    errorMsg = null;
    try {
      const [items, procs] = await Promise.all([
        api.listStartupItems(),
        api.listTopProcesses(15),
      ]);
      startupItems = items;
      processes = procs;
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  async function handleToggleStartup(item: StartupItem) {
    errorMsg = null;
    try {
      const updated = await api.toggleStartupItem(item.id, !item.enabled);
      startupItems = startupItems.map((s) => (s.id === item.id ? updated : s));
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  async function handleEcoToggle(proc: ProcessInfo) {
    errorMsg = null;
    try {
      const res = await api.setProcessEcoMode(proc.pid, !proc.isEcoMode);
      processes = processes.map((p) =>
        p.pid === res.pid ? { ...p, isEcoMode: res.isEcoMode } : p,
      );
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  async function handleTerminate(proc: ProcessInfo) {
    errorMsg = null;
    try {
      const res = await api.terminateProcess(proc.pid);
      if (res.terminated) {
        processes = processes.filter((p) => p.pid !== proc.pid);
      }
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  $effect(() => {
    loadData();
  });
</script>

<div class="flex h-full flex-col">
  <div
    class="flex shrink-0 items-center justify-between gap-2 px-3.5 py-2.5"
    style="border-bottom: 1px solid var(--win-stroke);"
  >
    <div class="win-segmented text-[11px]">
      <button
        type="button"
        onclick={() => (subTab = 'startup')}
        data-active={subTab === 'startup' ? 'true' : 'false'}
        class="win-segment px-2.5 py-1"
      >
        Startup ({startupItems.length})
      </button>
      <button
        type="button"
        onclick={() => (subTab = 'processes')}
        data-active={subTab === 'processes' ? 'true' : 'false'}
        class="win-segment px-2.5 py-1"
      >
        Processes ({processes.length})
      </button>
    </div>

    <button
      type="button"
      disabled={loading}
      onclick={loadData}
      class="win-btn px-2.5 py-1 text-[11px]"
    >
      Refresh
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="win-infobar-danger px-3 py-2 text-[11px]">
        {errorMsg}
      </p>
    {/if}

    {#if subTab === 'startup'}
      {#if startupItems.length === 0 && !loading}
        <div class="win-card px-4 py-8 text-center text-[12px]" style="color: var(--win-text-secondary);">
          No Windows startup entries found.
        </div>
      {:else if startupItems.length > 0}
        <div class="win-list">
          {#each startupItems as item}
            <div class="win-row flex items-center justify-between gap-3 px-3 py-2.5">
              <div class="min-w-0">
                <div class="flex items-center gap-1.5">
                  <span class="truncate text-[12px] font-medium" style="color: var(--win-text);">
                    {item.name}
                  </span>
                  {#if item.requiresAdmin}
                    <span
                      class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                      style="background: var(--win-caution-bg); color: var(--win-caution-text);"
                    >
                      HKLM
                    </span>
                  {/if}
                </div>
                <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);" title={item.command}>
                  {item.command}
                </p>
              </div>
              <ToggleSwitch
                checked={item.enabled}
                ariaLabel="Toggle {item.name}"
                onToggle={() => handleToggleStartup(item)}
              />
            </div>
          {/each}
        </div>
      {/if}
    {:else if processes.length > 0}
      <div class="win-list">
        {#each processes as proc}
          <div class="win-row flex items-center justify-between gap-2 px-3 py-2.5">
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-[12px] font-medium" style="color: var(--win-text);">
                  {proc.name}
                </span>
                {#if proc.isProtected}
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[10px]"
                    style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke); color: var(--win-text-tertiary);"
                  >
                    System
                  </span>
                {/if}
                {#if proc.isEcoMode}
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                    style="background: var(--win-success-bg); color: var(--win-success-text);"
                  >
                    Eco
                  </span>
                {/if}
              </div>
              <p class="tabular-nums text-[11px]" style="color: var(--win-text-tertiary);">
                PID {proc.pid} · {formatBytes(proc.memoryBytes)}
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                disabled={proc.isProtected}
                onclick={() => handleEcoToggle(proc)}
                title="Toggle Windows Efficiency Mode (EcoQoS)"
                class="win-btn px-2 py-1 text-[11px]"
                style={proc.isEcoMode
                  ? 'background: var(--win-success-bg); border-color: var(--win-success-border); color: var(--win-success-text);'
                  : undefined}
              >
                Eco
              </button>
              <button
                type="button"
                disabled={proc.isProtected}
                onclick={() => handleTerminate(proc)}
                title="End process"
                class="win-btn px-2 py-1 text-[11px]"
                style={!proc.isProtected ? 'color: var(--win-danger-text);' : undefined}
              >
                End
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
