<script lang="ts">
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
  <div class="flex items-center justify-between gap-2 border-b border-white/[0.06] px-3.5 py-2.5">
    <div class="inline-flex rounded-lg bg-[#0b0f17] p-0.5 ring-1 ring-white/[0.06]">
      <button
        type="button"
        onclick={() => (subTab = 'startup')}
        class="pressable rounded-md px-2.5 py-1 text-[11px] font-medium {subTab === 'startup'
          ? 'bg-[#1d2738] text-slate-100'
          : 'text-slate-400 hover:text-slate-200'}"
      >
        Startup ({startupItems.length})
      </button>
      <button
        type="button"
        onclick={() => (subTab = 'processes')}
        class="pressable rounded-md px-2.5 py-1 text-[11px] font-medium {subTab === 'processes'
          ? 'bg-[#1d2738] text-slate-100'
          : 'text-slate-400 hover:text-slate-200'}"
      >
        Top RAM ({processes.length})
      </button>
    </div>

    <button
      type="button"
      disabled={loading}
      onclick={loadData}
      class="pressable rounded-md border border-white/[0.1] bg-[#1a2232] px-2 py-1 text-[11px] text-slate-300 hover:bg-[#243045] disabled:opacity-50"
    >
      Refresh
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-2 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-2.5 py-2 text-[11px] text-rose-200">
        {errorMsg}
      </p>
    {/if}

    {#if subTab === 'startup'}
      {#if startupItems.length === 0 && !loading}
        <p class="py-8 text-center text-[12px] text-slate-400">No startup entries detected.</p>
      {:else}
        {#each startupItems as item}
          <div class="flex items-center justify-between gap-2.5 rounded-lg border border-white/[0.07] bg-[#131924] px-3 py-2">
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-[12px] font-medium text-slate-100">{item.name}</span>
                {#if item.requiresAdmin}
                  <span class="rounded bg-amber-500/15 px-1 text-[9px] text-amber-300">HKLM</span>
                {/if}
              </div>
              <p class="truncate text-[10px] text-slate-500">{item.command}</p>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={item.enabled}
              aria-label="Toggle {item.name}"
              onclick={() => handleToggleStartup(item)}
              class="pressable relative h-5 w-9 shrink-0 rounded-full {item.enabled
                ? 'bg-sky-500'
                : 'bg-slate-700'}"
            >
              <span
                class="block h-3.5 w-3.5 rounded-full bg-white shadow"
                style="transform: translateX({item.enabled ? '18px' : '3px'}); transition: transform 150ms var(--ease-out);"
              ></span>
            </button>
          </div>
        {/each}
      {/if}
    {:else}
      {#each processes as proc}
        <div class="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#131924] px-3 py-2">
          <div class="min-w-0">
            <div class="flex items-center gap-1.5">
              <span class="truncate text-[12px] font-medium text-slate-100">{proc.name}</span>
              {#if proc.isProtected}
                <span class="rounded bg-slate-700/70 px-1 text-[9px] text-slate-300">System</span>
              {/if}
              {#if proc.isEcoMode}
                <span class="rounded bg-emerald-500/15 px-1 text-[9px] text-emerald-300">Eco</span>
              {/if}
            </div>
            <p class="tabular-nums text-[10px] text-slate-400">
              PID {proc.pid} · {formatBytes(proc.memoryBytes)}
            </p>
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <button
              type="button"
              disabled={proc.isProtected}
              onclick={() => handleEcoToggle(proc)}
              title="Toggle Windows Efficiency Mode (EcoQoS)"
              class="pressable rounded border px-2 py-1 text-[10px] font-medium disabled:opacity-35 {proc.isEcoMode
                ? 'border-emerald-400/35 bg-emerald-500/15 text-emerald-300'
                : 'border-white/[0.1] bg-[#1a2232] text-slate-300 hover:text-emerald-300'}"
            >
              Eco
            </button>
            <button
              type="button"
              disabled={proc.isProtected}
              onclick={() => handleTerminate(proc)}
              title="End process"
              class="pressable rounded border border-white/[0.1] bg-[#1a2232] px-2 py-1 text-[10px] font-medium text-rose-300 hover:border-rose-400/35 hover:bg-rose-500/15 disabled:opacity-35"
            >
              End
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>
