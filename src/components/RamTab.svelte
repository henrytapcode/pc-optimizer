<script lang="ts">
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes, formatDuration, normalizeExeName, ramTone } from '../lib/format';
  import type { AppConfig, BoostResult, SystemSnapshot } from '../lib/types';

  interface Props {
    snapshot: SystemSnapshot | null;
    config: AppConfig;
    onUpdateConfig: (next: AppConfig) => Promise<void>;
    onRefreshSnapshot: () => Promise<void>;
  }

  let { snapshot, config, onUpdateConfig, onRefreshSnapshot }: Props = $props();

  let boosting = $state(false);
  let lastBoost = $state<BoostResult | null>(null);
  let errorMsg = $state<string | null>(null);
  let newExe = $state('');

  const pct = $derived(snapshot?.memoryUsagePct ?? 0);
  const tone = $derived(ramTone(pct));
  const circumference = 2 * Math.PI * 42;
  const dashOffset = $derived(circumference - (Math.min(100, Math.max(0, pct)) / 100) * circumference);

  const ringColor = $derived(
    tone === 'high' ? '#fb7185' : tone === 'moderate' ? '#fbbf24' : '#38bdf8',
  );

  async function handleBoost() {
    if (boosting) return;
    boosting = true;
    errorMsg = null;
    try {
      const res = await api.boostRam();
      lastBoost = res;
      await onRefreshSnapshot();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      boosting = false;
    }
  }

  async function toggleAutoBoost() {
    await onUpdateConfig({
      ...config,
      ram: { ...config.ram, autoBoostEnabled: !config.ram.autoBoostEnabled },
    });
  }

  async function togglePauseFullscreen() {
    await onUpdateConfig({
      ...config,
      ram: { ...config.ram, pauseWhenFullscreen: !config.ram.pauseWhenFullscreen },
    });
  }

  async function addWhitelist() {
    const normalized = normalizeExeName(newExe);
    if (!normalized) {
      errorMsg = 'Enter a valid executable name (e.g. game.exe).';
      return;
    }
    if (config.ram.whitelist.includes(normalized)) {
      newExe = '';
      return;
    }
    errorMsg = null;
    await onUpdateConfig({
      ...config,
      ram: {
        ...config.ram,
        whitelist: [...config.ram.whitelist, normalized],
      },
    });
    newExe = '';
  }

  async function removeWhitelist(item: string) {
    await onUpdateConfig({
      ...config,
      ram: {
        ...config.ram,
        whitelist: config.ram.whitelist.filter((w) => w !== item),
      },
    });
  }
</script>

<div class="space-y-3 p-3.5">
  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3.5">
    <div class="flex items-center gap-4">
      <div class="relative flex h-24 w-24 shrink-0 items-center justify-center">
        <svg class="h-24 w-24 -rotate-90" viewBox="0 0 100 100">
          <circle
            cx="50"
            cy="50"
            r="42"
            fill="none"
            stroke="rgba(148,163,184,0.14)"
            stroke-width="8"
          />
          <circle
            cx="50"
            cy="50"
            r="42"
            fill="none"
            stroke={ringColor}
            stroke-width="8"
            stroke-linecap="round"
            stroke-dasharray={circumference}
            stroke-dashoffset={dashOffset}
            style="transition: stroke-dashoffset 220ms var(--ease-out), stroke 180ms ease;"
          />
        </svg>
        <div class="absolute inset-0 flex flex-col items-center justify-center">
          <span class="tabular-nums text-xl font-bold text-slate-100">{pct}%</span>
          <span class="text-[10px] uppercase tracking-wider text-slate-400">RAM</span>
        </div>
      </div>

      <div class="min-w-0 flex-1 space-y-1.5 text-[12px]">
        <div class="flex items-center justify-between">
          <span class="text-slate-400">In Use</span>
          <span class="tabular-nums font-medium text-slate-100">
            {snapshot ? formatBytes(snapshot.memoryUsedBytes) : '--'}
          </span>
        </div>
        <div class="flex items-center justify-between">
          <span class="text-slate-400">Cached</span>
          <span class="tabular-nums font-medium text-sky-300">
            {snapshot ? formatBytes(snapshot.memoryCachedBytes) : '--'}
          </span>
        </div>
        <div class="flex items-center justify-between">
          <span class="text-slate-400">Available</span>
          <span class="tabular-nums font-medium text-emerald-300">
            {snapshot ? formatBytes(snapshot.memoryAvailableBytes) : '--'}
          </span>
        </div>
        <div class="border-t border-white/[0.06] pt-1 flex items-center justify-between text-[11px]">
          <span class="text-slate-500">Total Physical</span>
          <span class="tabular-nums text-slate-300">
            {snapshot ? formatBytes(snapshot.memoryTotalBytes) : '--'}
          </span>
        </div>
      </div>
    </div>

    <button
      type="button"
      disabled={boosting}
      onclick={handleBoost}
      class="pressable mt-3.5 flex w-full items-center justify-center gap-2 rounded-lg bg-sky-500 px-3.5 py-2.5 text-[13px] font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-60"
    >
      <svg class="h-4 w-4 {boosting ? 'animate-spin' : ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
        <path stroke-linecap="round" stroke-linejoin="round" d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
      </svg>
      <span>{boosting ? 'Optimizing memory...' : 'Boost RAM Now'}</span>
    </button>

    {#if lastBoost}
      <div class="mt-2.5 rounded-lg border border-emerald-400/20 bg-emerald-500/10 px-2.5 py-2 text-[11px] text-emerald-200">
        <div class="flex items-center justify-between font-medium">
          <span>Reclaimed {formatBytes(lastBoost.freedBytes)}</span>
          <span class="tabular-nums text-emerald-300/80">{formatDuration(lastBoost.durationMs)}</span>
        </div>
        <p class="mt-0.5 text-emerald-200/75">
          Trimmed {lastBoost.trimmedProcesses} apps · Skipped {lastBoost.skippedProcesses} protected/active
          {lastBoost.standbyPurged ? ' · Standby purged' : ''}
        </p>
      </div>
    {/if}

    {#if errorMsg}
      <p class="mt-2 rounded-md border border-rose-400/25 bg-rose-500/10 px-2.5 py-1.5 text-[11px] text-rose-200">
        {errorMsg}
      </p>
    {/if}
  </section>

  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3 space-y-2.5">
    <div class="flex items-center justify-between gap-2">
      <div>
        <h2 class="text-[12px] font-semibold text-slate-100">Smart Auto-Boost</h2>
        <p class="text-[11px] text-slate-400">
          Trim automatically above {config.ram.autoBoostThresholdPct}% RAM
        </p>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={config.ram.autoBoostEnabled}
        aria-label="Toggle Smart Auto-Boost"
        onclick={toggleAutoBoost}
        class="pressable relative h-5 w-9 shrink-0 rounded-full {config.ram.autoBoostEnabled
          ? 'bg-sky-500'
          : 'bg-slate-700'}"
      >
        <span
          class="block h-3.5 w-3.5 rounded-full bg-white shadow"
          style="transform: translateX({config.ram.autoBoostEnabled ? '18px' : '3px'}); transition: transform 150ms var(--ease-out);"
        ></span>
      </button>
    </div>

    <div class="flex items-center justify-between gap-2 border-t border-white/[0.06] pt-2">
      <div>
        <p class="text-[11px] font-medium text-slate-200">Pause in fullscreen apps</p>
        <p class="text-[10px] text-slate-400">Skip Auto-Boost while gaming or watching video</p>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={config.ram.pauseWhenFullscreen}
        aria-label="Toggle Pause in fullscreen apps"
        onclick={togglePauseFullscreen}
        class="pressable relative h-5 w-9 shrink-0 rounded-full {config.ram.pauseWhenFullscreen
          ? 'bg-sky-500'
          : 'bg-slate-700'}"
      >
        <span
          class="block h-3.5 w-3.5 rounded-full bg-white shadow"
          style="transform: translateX({config.ram.pauseWhenFullscreen ? '18px' : '3px'}); transition: transform 150ms var(--ease-out);"
        ></span>
      </button>
    </div>
  </section>

  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3">
    <div class="flex items-center justify-between">
      <h2 class="text-[12px] font-semibold text-slate-100">Protected Whitelist</h2>
      <span class="tabular-nums text-[11px] text-slate-400">{config.ram.whitelist.length} apps</span>
    </div>
    <p class="mt-0.5 text-[11px] text-slate-400">
      Never trimmed during Boost (foreground app is always skipped).
    </p>

    <div class="mt-2 flex flex-wrap gap-1.5">
      {#each config.ram.whitelist as item}
        <span class="inline-flex items-center gap-1 rounded-md border border-white/[0.08] bg-[#1a2232] px-2 py-0.5 text-[11px] text-slate-200">
          {item}
          <button
            type="button"
            onclick={() => removeWhitelist(item)}
            aria-label="Remove {item}"
            class="text-slate-400 hover:text-rose-300"
          >
            ×
          </button>
        </span>
      {/each}
    </div>

    <form
      class="mt-2.5 flex gap-1.5"
      onsubmit={(e) => {
        e.preventDefault();
        addWhitelist();
      }}
    >
      <input
        type="text"
        bind:value={newExe}
        placeholder="Add process (e.g. chrome.exe)"
        class="min-w-0 flex-1 rounded-md border border-white/[0.1] bg-[#0b0f17] px-2.5 py-1.5 text-[12px] text-slate-100 placeholder:text-slate-500 focus:border-sky-400/60 focus:outline-none"
      />
      <button
        type="submit"
        class="pressable rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1.5 text-[12px] font-medium text-slate-200 hover:bg-[#232d40]"
      >
        Add
      </button>
    </form>
  </section>
</div>
