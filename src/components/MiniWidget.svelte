<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage, isTauriRuntime } from '../lib/api';
  import { formatRate, ramTone } from '../lib/format';
  import { applyTheme, readThemePreference, subscribeThemeChanges } from '../lib/theme';
  import type { WidgetSnapshot } from '../lib/types';

  interface Props {
    embedded?: boolean;
  }

  let { embedded = false }: Props = $props();

  const inTauri = isTauriRuntime();

  let snapshot = $state<WidgetSnapshot | null>(null);
  let boosting = $state(false);
  let errorMsg = $state<string | null>(null);

  function formatCompactRate(bytesPerSec: number): string {
    if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0K';
    if (bytesPerSec >= 1024 * 1024 * 1024) {
      return `${(bytesPerSec / (1024 * 1024 * 1024)).toFixed(1)}G`;
    }
    if (bytesPerSec >= 1024 * 1024) {
      return `${(bytesPerSec / (1024 * 1024)).toFixed(1)}M`;
    }
    return `${Math.round(bytesPerSec / 1024)}K`;
  }

  const ramColorStyle = $derived.by(() => {
    if (!snapshot) return 'color: var(--win-text-secondary);';
    const tone = ramTone(snapshot.memoryUsagePct);
    if (tone === 'high') return 'color: var(--win-danger-dot);';
    if (tone === 'moderate') return 'color: var(--win-caution-dot);';
    return 'color: var(--win-accent-soft);';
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
    applyTheme(readThemePreference());
    const unsubscribeTheme = subscribeThemeChanges(() => {});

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
      unsubscribeTheme();
    };
  });
</script>

<div
  class={inTauri || embedded
    ? 'h-full w-full'
    : 'flex min-h-full w-full flex-col items-center justify-center p-4'}
  style={inTauri || embedded ? undefined : 'background: var(--win-backdrop);'}
>
  {#if !inTauri && !embedded}
    <div class="mb-2 text-[11px] font-medium" style="color: var(--win-text-secondary);">
      Mini Floating Widget · 248 × 36
    </div>
  {/if}

  <div
    data-tauri-drag-region
    title={errorMsg ?? undefined}
    class="flex items-center justify-between gap-1.5 overflow-hidden px-2 text-[11px] select-none {inTauri
      ? 'h-full w-full'
      : 'h-[36px] w-[248px] rounded-full'}"
    style="background: var(--win-card); color: var(--win-text); border: 1px solid var(--win-stroke-control); {inTauri
      ? ''
      : 'box-shadow: var(--win-shadow-widget);'}"
  >
    <div
      data-tauri-drag-region
      class="tabular-nums flex min-w-0 flex-1 items-center gap-1.5 whitespace-nowrap"
    >
      {#if snapshot}
        <span data-tauri-drag-region class="shrink-0 font-semibold" style={ramColorStyle}>
          RAM {snapshot.memoryUsagePct}%
        </span>
        <span
          data-tauri-drag-region
          class="h-2.5 w-px shrink-0"
          style="background: var(--win-stroke-control);"
        ></span>
        <span data-tauri-drag-region class="shrink-0" style="color: var(--win-text-secondary);">
          CPU {snapshot.cpuUsagePct.toFixed(0)}%
        </span>
        <span
          data-tauri-drag-region
          title="Down {formatRate(snapshot.netDownBytesPerSec)} · Up {formatRate(snapshot.netUpBytesPerSec)}"
          class="min-w-0 truncate text-[10px]"
          style="color: var(--win-text-tertiary);"
        >
          ↓{formatCompactRate(snapshot.netDownBytesPerSec)} ↑{formatCompactRate(snapshot.netUpBytesPerSec)}
        </span>
      {:else if errorMsg}
        <span
          data-tauri-drag-region
          class="min-w-0 truncate text-[10px]"
          style="color: var(--win-danger-text);"
        >
          {errorMsg}
        </span>
      {:else}
        <span data-tauri-drag-region class="text-[10px]" style="color: var(--win-text-tertiary);">
          Loading...
        </span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-0.5">
      <button
        type="button"
        disabled={boosting}
        onclick={handleBoost}
        title="Quick RAM Boost"
        aria-label="Quick RAM Boost"
        class="win-btn-subtle flex h-6 w-6 items-center justify-center rounded-full"
        style="color: var(--win-accent-soft);"
      >
        <svg class="h-3 w-3 {boosting ? 'animate-spin' : ''}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75">
          <path stroke-linecap="round" stroke-linejoin="round" d="M8.8 1.8L3.5 9h4l-.7 5.2L12.5 7h-4l.3-5.2z" />
        </svg>
      </button>
      <button
        type="button"
        onclick={handleOpenFlyout}
        title="Open PC Optimizer"
        aria-label="Open PC Optimizer"
        class="win-btn-subtle flex h-6 w-6 items-center justify-center rounded-full"
      >
        <svg class="h-3 w-3" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.75">
          <path stroke-linecap="round" stroke-linejoin="round" d="M5.5 10.5l5-5M6.5 5.5h4v4" />
        </svg>
      </button>
    </div>
  </div>
</div>
