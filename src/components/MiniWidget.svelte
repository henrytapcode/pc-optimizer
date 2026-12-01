<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage, isTauriRuntime } from '../lib/api';
  import { formatRate, ramTone } from '../lib/format';
  import type { WidgetSnapshot } from '../lib/types';

  const inTauri = isTauriRuntime();

  let snapshot = $state<WidgetSnapshot | null>(null);
  let boosting = $state(false);
  let errorMsg = $state<string | null>(null);

  const ramColorClass = $derived.by(() => {
    if (!snapshot) return 'text-slate-300';
    const tone = ramTone(snapshot.memoryUsagePct);
    if (tone === 'high') return 'text-rose-400';
    if (tone === 'moderate') return 'text-amber-300';
    return 'text-emerald-400';
  });

  async function refreshSnapshot() {
    try {
      snapshot = await api.getWidgetSnapshot();
      errorMsg = null;
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  async function handleBoost() {
    if (boosting) return;
    boosting = true;
    try {
      await api.boostRam();
      await refreshSnapshot();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      boosting = false;
    }
  }

  async function handleOpenFlyout() {
    try {
      await api.openFlyoutWindow();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  onMount(() => {
    let active = true;
    (async () => {
      try {
        const snap = await api.getWidgetSnapshot();
        if (active) {
          snapshot = snap;
          errorMsg = null;
        }
      } catch (err) {
        if (active) errorMsg = extractErrorMessage(err);
      }
    })();

    const timer = window.setInterval(() => {
      api
        .getWidgetSnapshot()
        .then((snap) => {
          if (active) {
            snapshot = snap;
            errorMsg = null;
          }
        })
        .catch((err) => {
          if (active) errorMsg = extractErrorMessage(err);
        });
    }, 1500);

    return () => {
      active = false;
      window.clearInterval(timer);
    };
  });
</script>

<div
  class={inTauri
    ? 'h-full w-full'
    : 'flex min-h-full w-full flex-col items-center justify-center bg-[#06090f] p-4'}
>
  {#if !inTauri}
    <div class="mb-2 flex items-center gap-1.5 text-[11px] text-slate-400">
      <span class="h-1.5 w-1.5 rounded-full bg-sky-400"></span>
      <span>Mini Widget Preview (248 × 36)</span>
    </div>
  {/if}

  <div
    data-tauri-drag-region
    title={errorMsg ?? undefined}
    class="flex items-center justify-between gap-1 overflow-hidden border border-white/[0.12] bg-[#0c1017] px-1.5 text-[11px] text-slate-100 select-none {inTauri
      ? 'h-full w-full'
      : 'h-[36px] w-[248px] rounded-full shadow-lg shadow-black/60'}"
  >
    <div
      data-tauri-drag-region
      class="tabular-nums flex min-w-0 flex-1 items-center gap-1.5 whitespace-nowrap"
    >
      {#if snapshot}
        <span data-tauri-drag-region class="shrink-0 font-semibold {ramColorClass}">
          RAM {snapshot.memoryUsagePct}%
        </span>
        <span data-tauri-drag-region class="shrink-0 text-slate-300">
          CPU {snapshot.cpuUsagePct.toFixed(0)}%
        </span>
        <span
          data-tauri-drag-region
          title="Down {formatRate(snapshot.netDownBytesPerSec)} · Up {formatRate(snapshot.netUpBytesPerSec)}"
          class="min-w-0 truncate text-[10px] text-slate-400"
        >
          ↓{formatRate(snapshot.netDownBytesPerSec)} ↑{formatRate(snapshot.netUpBytesPerSec)}
        </span>
      {:else if errorMsg}
        <span data-tauri-drag-region class="min-w-0 truncate text-[10px] text-rose-300">
          {errorMsg}
        </span>
      {:else}
        <span data-tauri-drag-region class="text-[10px] text-slate-400">
          Loading...
        </span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1">
      <button
        type="button"
        disabled={boosting}
        onclick={handleBoost}
        title="Quick RAM Boost"
        aria-label="Quick RAM Boost"
        class="pressable flex h-5 w-5 items-center justify-center rounded-full border border-sky-400/30 bg-sky-500/15 text-[10px] text-sky-300 hover:bg-sky-500/25 disabled:opacity-45"
      >
        ⚡
      </button>
      <button
        type="button"
        onclick={handleOpenFlyout}
        title="Open PC Optimizer"
        aria-label="Open PC Optimizer"
        class="pressable flex h-5 w-5 items-center justify-center rounded-full border border-white/[0.12] bg-[#1a2232] text-[10px] text-slate-200 hover:bg-[#243045]"
      >
        ↗
      </button>
    </div>
  </div>
</div>
