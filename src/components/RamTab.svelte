<script lang="ts">
  import ToggleSwitch from './ToggleSwitch.svelte';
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

  const usedPctWidth = $derived(Math.min(100, Math.max(0, pct)));
  const cachedPctWidth = $derived.by(() => {
    if (!snapshot || snapshot.memoryTotalBytes <= 0) return 0;
    const raw = (snapshot.memoryCachedBytes / snapshot.memoryTotalBytes) * 100;
    return Math.min(Math.max(0, 100 - usedPctWidth), Math.max(0, raw));
  });

  const barFillColor = $derived(
    tone === 'high'
      ? 'var(--win-danger-dot)'
      : tone === 'moderate'
        ? 'var(--win-caution-dot)'
        : 'var(--win-accent)',
  );

  const statusMeta = $derived(
    tone === 'high'
      ? { label: 'High pressure', color: 'var(--win-danger-dot)' }
      : tone === 'moderate'
        ? { label: 'Moderate', color: 'var(--win-caution-dot)' }
        : { label: 'Healthy', color: 'var(--win-success-dot)' },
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

<div class="space-y-4 p-3.5">
  <section class="win-card p-3.5">
    <div class="flex items-baseline justify-between gap-2">
      <div class="flex items-baseline gap-2">
        <span class="tabular-nums text-[28px] leading-none font-semibold tracking-[-0.02em]" style="color: var(--win-text);">
          {pct}%
        </span>
        <span class="tabular-nums text-[12px]" style="color: var(--win-text-secondary);">
          {snapshot
            ? `${formatBytes(snapshot.memoryUsedBytes)} / ${formatBytes(snapshot.memoryTotalBytes)}`
            : 'Reading memory...'}
        </span>
      </div>
      <span class="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium" style="color: var(--win-text-secondary);">
        <span class="h-1.5 w-1.5 rounded-full" style="background: {statusMeta.color};"></span>
        {statusMeta.label}
      </span>
    </div>

    <!-- Segmented Memory Allocation Bar -->
    <div
      class="mt-3 flex h-2 w-full overflow-hidden rounded-full"
      style="background: var(--win-meter-track);"
      role="img"
      aria-label="Memory usage {pct} percent"
    >
      <div
        class="h-full"
        style="width: {usedPctWidth}%; background: {barFillColor}; transition: width 220ms var(--ease-out), background-color 180ms ease;"
      ></div>
      <div
        class="h-full"
        style="width: {cachedPctWidth}%; background: var(--win-meter-cached); transition: width 220ms var(--ease-out);"
      ></div>
    </div>

    <div
      class="mt-3 grid grid-cols-3 gap-2 pt-2.5 text-[11px]"
      style="border-top: 1px solid var(--win-stroke-divider);"
    >
      <div>
        <div class="flex items-center gap-1.5" style="color: var(--win-text-tertiary);">
          <span class="h-1.5 w-1.5 rounded-full" style="background: {barFillColor};"></span>
          <span>In use</span>
        </div>
        <div class="tabular-nums mt-0.5 text-[12px] font-semibold" style="color: var(--win-text);">
          {snapshot ? formatBytes(snapshot.memoryUsedBytes) : '--'}
        </div>
      </div>
      <div>
        <div class="flex items-center gap-1.5" style="color: var(--win-text-tertiary);">
          <span class="h-1.5 w-1.5 rounded-full" style="background: var(--win-meter-cached);"></span>
          <span>Cached</span>
        </div>
        <div class="tabular-nums mt-0.5 text-[12px] font-semibold" style="color: var(--win-text);">
          {snapshot ? formatBytes(snapshot.memoryCachedBytes) : '--'}
        </div>
      </div>
      <div>
        <div class="flex items-center gap-1.5" style="color: var(--win-text-tertiary);">
          <span class="h-1.5 w-1.5 rounded-full" style="background: var(--win-meter-track);"></span>
          <span>Available</span>
        </div>
        <div class="tabular-nums mt-0.5 text-[12px] font-semibold" style="color: var(--win-text);">
          {snapshot ? formatBytes(snapshot.memoryAvailableBytes) : '--'}
        </div>
      </div>
    </div>

    <button
      type="button"
      disabled={boosting}
      onclick={handleBoost}
      class="win-btn-primary mt-3.5 w-full px-3.5 py-2 text-[13px]"
    >
      {boosting ? 'Optimizing memory...' : 'Boost memory'}
    </button>

    {#if lastBoost}
      <div class="win-infobar-success mt-2.5 px-3 py-2 text-[11px]">
        <div class="flex items-center justify-between font-semibold">
          <span>Reclaimed {formatBytes(lastBoost.freedBytes)}</span>
          <span class="tabular-nums opacity-80">{formatDuration(lastBoost.durationMs)}</span>
        </div>
        <p class="mt-0.5 opacity-90">
          Trimmed {lastBoost.trimmedProcesses} apps · Skipped {lastBoost.skippedProcesses} active/protected{lastBoost.standbyPurged
            ? ' · Standby purged'
            : ''}
        </p>
      </div>
    {/if}

    {#if errorMsg}
      <p class="win-infobar-danger mt-2.5 px-3 py-2 text-[11px]">
        {errorMsg}
      </p>
    {/if}
  </section>

  <section>
    <h2 class="win-section-title mb-1.5 px-0.5">Automation</h2>
    <div class="win-list">
      <div class="flex items-center justify-between gap-3 px-3 py-2.5">
        <div class="min-w-0">
          <p class="text-[12px] font-medium" style="color: var(--win-text);">Smart Auto-Boost</p>
          <p class="text-[11px]" style="color: var(--win-text-secondary);">
            Trim automatically above {config.ram.autoBoostThresholdPct}% RAM
          </p>
        </div>
        <ToggleSwitch
          checked={config.ram.autoBoostEnabled}
          ariaLabel="Toggle Smart Auto-Boost"
          onToggle={toggleAutoBoost}
        />
      </div>

      <div class="flex items-center justify-between gap-3 px-3 py-2.5">
        <div class="min-w-0">
          <p class="text-[12px] font-medium" style="color: var(--win-text);">Pause in fullscreen apps</p>
          <p class="text-[11px]" style="color: var(--win-text-secondary);">
            Skip Auto-Boost while gaming or watching video
          </p>
        </div>
        <ToggleSwitch
          checked={config.ram.pauseWhenFullscreen}
          ariaLabel="Toggle Pause in fullscreen apps"
          onToggle={togglePauseFullscreen}
        />
      </div>
    </div>
  </section>

  <section>
    <div class="mb-1.5 flex items-center justify-between px-0.5">
      <h2 class="win-section-title">Protected processes</h2>
      <span class="tabular-nums text-[11px]" style="color: var(--win-text-tertiary);">
        {config.ram.whitelist.length} excluded
      </span>
    </div>
    <div class="win-card p-3">
      <p class="text-[11px]" style="color: var(--win-text-secondary);">
        Excluded from working-set trim. Active foreground windows are always skipped.
      </p>

      {#if config.ram.whitelist.length > 0}
        <div class="mt-2.5 flex flex-wrap gap-1.5">
          {#each config.ram.whitelist as item}
            <span
              class="inline-flex items-center gap-1 rounded-[5px] px-2 py-0.5 text-[11px]"
              style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke-control); color: var(--win-text);"
            >
              <span>{item}</span>
              <button
                type="button"
                onclick={() => removeWhitelist(item)}
                aria-label="Remove {item}"
                class="ml-0.5 flex h-3.5 w-3.5 items-center justify-center rounded text-[12px] leading-none hover:opacity-100"
                style="color: var(--win-text-tertiary);"
              >
                ×
              </button>
            </span>
          {/each}
        </div>
      {/if}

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
          placeholder="Add executable (e.g. chrome.exe)"
          class="win-input min-w-0 flex-1 px-2.5 py-1.5 text-[12px]"
        />
        <button type="submit" class="win-btn shrink-0 px-3 py-1.5 text-[12px]">
          Add
        </button>
      </form>
    </div>
  </section>
</div>
