<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes, formatDuration } from '../lib/format';
  import type {
    AppConfig,
    CleanResult,
    DevCacheScanResult,
    StaleDevScanResult,
  } from '../lib/types';

  interface Props {
    config: AppConfig;
    onUpdateConfig: (next: AppConfig) => Promise<void>;
  }

  const { config, onUpdateConfig }: Props = $props();

  type SubView = 'caches' | 'stale';
  const STALE_DAY_OPTIONS = [14, 30, 60, 90] as const;

  let activeView = $state<SubView>('caches');

  let scanningCaches = $state(false);
  let cleaningCaches = $state(false);
  let cacheResult = $state<DevCacheScanResult | null>(null);
  let selectedCacheIds = $state<string[]>([]);
  let lastCacheClean = $state<CleanResult | null>(null);
  let cacheError = $state<string | null>(null);

  let rootInput = $state('');
  let savingConfig = $state(false);
  let scanningStale = $state(false);
  let cleaningStale = $state(false);
  let staleResult = $state<StaleDevScanResult | null>(null);
  let selectedStalePaths = $state<string[]>([]);
  let lastStaleClean = $state<CleanResult | null>(null);
  let staleError = $state<string | null>(null);

  const selectedCacheBytes = $derived(
    cacheResult
      ? cacheResult.categories
          .filter((c) => selectedCacheIds.includes(c.id))
          .reduce((sum, c) => sum + c.sizeBytes, 0)
      : 0,
  );

  const allCachesSelected = $derived(
    cacheResult !== null &&
      cacheResult.categories.length > 0 &&
      cacheResult.categories.every((c) => selectedCacheIds.includes(c.id)),
  );

  const selectedStaleBytes = $derived(
    staleResult
      ? staleResult.items
          .filter((item) => selectedStalePaths.includes(item.path))
          .reduce((sum, item) => sum + item.sizeBytes, 0)
      : 0,
  );

  const allStaleSelected = $derived(
    staleResult !== null &&
      staleResult.items.length > 0 &&
      staleResult.items.every((item) => selectedStalePaths.includes(item.path)),
  );

  async function fetchCacheScan() {
    scanningCaches = true;
    cacheError = null;
    try {
      const res = await api.scanDevCaches();
      cacheResult = res;
      selectedCacheIds = res.categories.filter((c) => c.sizeBytes > 0).map((c) => c.id);
    } catch (err) {
      cacheError = extractErrorMessage(err);
    } finally {
      scanningCaches = false;
    }
  }

  async function runCacheScan() {
    if (scanningCaches || cleaningCaches) return;
    await fetchCacheScan();
  }

  function toggleCache(id: string) {
    if (selectedCacheIds.includes(id)) {
      selectedCacheIds = selectedCacheIds.filter((item) => item !== id);
    } else {
      selectedCacheIds = [...selectedCacheIds, id];
    }
  }

  function toggleAllCaches() {
    if (!cacheResult) return;
    selectedCacheIds = allCachesSelected ? [] : cacheResult.categories.map((c) => c.id);
  }

  async function runCleanCaches() {
    if (cleaningCaches || selectedCacheIds.length === 0) return;
    cleaningCaches = true;
    cacheError = null;
    try {
      const res = await api.cleanDevCaches(selectedCacheIds);
      lastCacheClean = res;
      await fetchCacheScan();
    } catch (err) {
      cacheError = extractErrorMessage(err);
    } finally {
      cleaningCaches = false;
    }
  }

  async function addProjectRoot() {
    const trimmed = rootInput.trim();
    if (!trimmed || savingConfig) return;
    const exists = config.devCleaner.projectRoots.some(
      (r) => r.toLowerCase() === trimmed.toLowerCase(),
    );
    if (exists) {
      rootInput = '';
      return;
    }
    savingConfig = true;
    staleError = null;
    try {
      await onUpdateConfig({
        ...config,
        devCleaner: {
          ...config.devCleaner,
          projectRoots: [...config.devCleaner.projectRoots, trimmed],
        },
      });
      rootInput = '';
    } catch (err) {
      staleError = extractErrorMessage(err);
    } finally {
      savingConfig = false;
    }
  }

  async function removeProjectRoot(root: string) {
    if (savingConfig) return;
    savingConfig = true;
    staleError = null;
    try {
      await onUpdateConfig({
        ...config,
        devCleaner: {
          ...config.devCleaner,
          projectRoots: config.devCleaner.projectRoots.filter((r) => r !== root),
        },
      });
    } catch (err) {
      staleError = extractErrorMessage(err);
    } finally {
      savingConfig = false;
    }
  }

  async function setStaleDays(days: number) {
    if (savingConfig || config.devCleaner.staleDaysThreshold === days) return;
    savingConfig = true;
    staleError = null;
    try {
      await onUpdateConfig({
        ...config,
        devCleaner: {
          ...config.devCleaner,
          staleDaysThreshold: days,
        },
      });
    } catch (err) {
      staleError = extractErrorMessage(err);
    } finally {
      savingConfig = false;
    }
  }

  async function fetchStaleScan() {
    scanningStale = true;
    staleError = null;
    try {
      const res = await api.scanStaleDevDirs();
      staleResult = res;
      selectedStalePaths = res.items.map((item) => item.path);
    } catch (err) {
      staleError = extractErrorMessage(err);
    } finally {
      scanningStale = false;
    }
  }

  async function runStaleScan() {
    if (scanningStale || cleaningStale) return;
    await fetchStaleScan();
  }

  function toggleStaleItem(path: string) {
    if (selectedStalePaths.includes(path)) {
      selectedStalePaths = selectedStalePaths.filter((p) => p !== path);
    } else {
      selectedStalePaths = [...selectedStalePaths, path];
    }
  }

  function toggleAllStale() {
    if (!staleResult) return;
    selectedStalePaths = allStaleSelected ? [] : staleResult.items.map((item) => item.path);
  }

  async function runCleanStale() {
    if (cleaningStale || selectedStalePaths.length === 0) return;
    cleaningStale = true;
    staleError = null;
    try {
      const res = await api.cleanStaleDevDirs(selectedStalePaths);
      lastStaleClean = res;
      await fetchStaleScan();
    } catch (err) {
      staleError = extractErrorMessage(err);
    } finally {
      cleaningStale = false;
    }
  }

  onMount(() => {
    void fetchCacheScan();
  });
</script>

<div class="flex h-full flex-col">
  <div
    class="shrink-0 px-3.5 py-2.5"
    style="border-bottom: 1px solid var(--win-stroke);"
  >
    <div class="win-segmented win-segmented-fill text-[11px]">
      <button
        type="button"
        onclick={() => (activeView = 'caches')}
        data-active={activeView === 'caches' ? 'true' : 'false'}
        class="win-segment py-1"
      >
        Dev caches
      </button>
      <button
        type="button"
        onclick={() => (activeView = 'stale')}
        data-active={activeView === 'stale' ? 'true' : 'false'}
        class="win-segment py-1"
      >
        Stale artifacts
      </button>
    </div>
  </div>

  {#if activeView === 'caches'}
    <div
      class="flex shrink-0 items-center justify-between gap-2 px-3.5 py-2.5"
      style="border-bottom: 1px solid var(--win-stroke-divider);"
    >
      <div class="min-w-0">
        <p class="text-[11px]" style="color: var(--win-text-secondary);">Reclaimable dev caches</p>
        <p class="tabular-nums text-[18px] leading-tight font-semibold" style="color: var(--win-text);">
          {cacheResult ? formatBytes(cacheResult.totalBytes) : 'Scanning...'}
        </p>
      </div>
      <div class="flex shrink-0 items-center gap-1.5">
        {#if cacheResult && cacheResult.categories.length > 0}
          <button
            type="button"
            disabled={scanningCaches || cleaningCaches}
            onclick={toggleAllCaches}
            class="win-btn px-2 py-1.5 text-[11px]"
          >
            {allCachesSelected ? 'None' : 'All'}
          </button>
        {/if}
        <button
          type="button"
          disabled={scanningCaches || cleaningCaches}
          onclick={runCacheScan}
          class="win-btn px-2.5 py-1.5 text-[12px]"
        >
          {scanningCaches ? 'Scanning...' : 'Rescan'}
        </button>
      </div>
    </div>

    <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
      {#if lastCacheClean}
        <div class="win-infobar-success px-3 py-2 text-[11px]">
          <div class="flex items-center justify-between font-semibold">
            <span>Cleaned {formatBytes(lastCacheClean.freedBytes)}</span>
            <span class="tabular-nums opacity-80">{formatDuration(lastCacheClean.durationMs)}</span>
          </div>
          <p class="mt-0.5 opacity-90">
            Removed {lastCacheClean.deletedFiles} files · Skipped {lastCacheClean.skippedFiles} locked
          </p>
        </div>
      {/if}

      {#if cacheError}
        <p class="win-infobar-danger px-3 py-2 text-[11px]">
          {cacheError}
        </p>
      {/if}

      {#if cacheResult}
        <div class="win-list">
          {#each cacheResult.categories as cat}
            <label class="win-row win-row-interactive flex cursor-pointer items-center justify-between gap-2.5 px-3 py-2.5">
              <div class="flex min-w-0 items-start gap-2.5">
                <input
                  type="checkbox"
                  checked={selectedCacheIds.includes(cat.id)}
                  onchange={() => toggleCache(cat.id)}
                  class="win-checkbox mt-0.5 shrink-0"
                />
                <div class="min-w-0">
                  <div class="truncate text-[12px] font-medium" style="color: var(--win-text);" title={cat.description}>
                    {cat.name}
                  </div>
                  <p class="truncate font-mono text-[10px]" style="color: var(--win-text-tertiary);" title={cat.pathHint}>
                    {cat.pathHint}
                  </p>
                </div>
              </div>
              <div class="shrink-0 text-right">
                <div class="tabular-nums text-[12px] font-semibold" style="color: var(--win-text);">
                  {formatBytes(cat.sizeBytes)}
                </div>
                <div class="tabular-nums text-[10px]" style="color: var(--win-text-tertiary);">
                  {cat.fileCount} files
                </div>
              </div>
            </label>
          {/each}
        </div>
      {:else if !cacheError}
        <div class="win-card px-3 py-6 text-center text-[12px]" style="color: var(--win-text-secondary);">
          Scanning package &amp; build caches...
        </div>
      {/if}
    </div>

    <div
      class="shrink-0 px-3.5 py-2.5"
      style="background: var(--win-bg-alt); border-top: 1px solid var(--win-stroke);"
    >
      <button
        type="button"
        disabled={cleaningCaches || scanningCaches || selectedCacheIds.length === 0 || selectedCacheBytes === 0}
        onclick={runCleanCaches}
        class="win-btn-primary w-full px-3 py-2 text-[13px]"
      >
        {cleaningCaches
          ? 'Cleaning selected...'
          : `Clean selected (${formatBytes(selectedCacheBytes)})`}
      </button>
    </div>
  {:else}
    <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
      <section class="win-card p-3">
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="win-section-title">Project roots</span>
          <div class="win-segmented text-[10px]">
            {#each STALE_DAY_OPTIONS as days}
              <button
                type="button"
                disabled={savingConfig}
                onclick={() => setStaleDays(days)}
                data-active={config.devCleaner.staleDaysThreshold === days ? 'true' : 'false'}
                class="win-segment tabular-nums px-1.5 py-0.5"
              >
                {days}d
              </button>
            {/each}
          </div>
        </div>

        <form
          class="flex gap-1.5"
          onsubmit={(e) => {
            e.preventDefault();
            void addProjectRoot();
          }}
        >
          <input
            type="text"
            bind:value={rootInput}
            placeholder="D:\Projects"
            class="win-input min-w-0 flex-1 px-2.5 py-1.5 text-[11px]"
          />
          <button
            type="submit"
            disabled={savingConfig || !rootInput.trim()}
            class="win-btn shrink-0 px-3 py-1.5 text-[11px]"
          >
            Add
          </button>
        </form>

        {#if config.devCleaner.projectRoots.length > 0}
          <div class="mt-2 flex flex-wrap gap-1.5">
            {#each config.devCleaner.projectRoots as root}
              <span
                class="inline-flex max-w-full items-center gap-1 rounded-[5px] px-2 py-0.5 text-[11px]"
                style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke-control); color: var(--win-text);"
                title={root}
              >
                <span class="truncate">{root}</span>
                <button
                  type="button"
                  disabled={savingConfig}
                  onclick={() => removeProjectRoot(root)}
                  aria-label={`Remove ${root}`}
                  class="shrink-0 leading-none disabled:opacity-50"
                  style="color: var(--win-text-tertiary);"
                >
                  ×
                </button>
              </span>
            {/each}
          </div>
        {:else}
          <p class="mt-2 text-[11px]" style="color: var(--win-text-tertiary);">
            Add a workspace folder to scan for stale node_modules or Rust target directories.
          </p>
        {/if}

        <div class="mt-2.5 flex items-center gap-1.5">
          <button
            type="button"
            disabled={scanningStale || cleaningStale || config.devCleaner.projectRoots.length === 0}
            onclick={runStaleScan}
            class="win-btn flex-1 px-3 py-1.5 text-[12px]"
          >
            {scanningStale ? 'Scanning projects...' : 'Scan projects'}
          </button>
          {#if staleResult && staleResult.items.length > 0}
            <button
              type="button"
              disabled={scanningStale || cleaningStale}
              onclick={toggleAllStale}
              class="win-btn shrink-0 px-2.5 py-1.5 text-[11px]"
            >
              {allStaleSelected ? 'None' : 'All'}
            </button>
          {/if}
        </div>
      </section>

      {#if lastStaleClean}
        <div class="win-infobar-success px-3 py-2 text-[11px]">
          <div class="flex items-center justify-between font-semibold">
            <span>Removed {formatBytes(lastStaleClean.freedBytes)}</span>
            <span class="tabular-nums opacity-80">{formatDuration(lastStaleClean.durationMs)}</span>
          </div>
          <p class="mt-0.5 opacity-90">
            Deleted {lastStaleClean.deletedFiles} files · Skipped {lastStaleClean.skippedFiles} locked
          </p>
        </div>
      {/if}

      {#if staleError}
        <p class="win-infobar-danger px-3 py-2 text-[11px]">{staleError}</p>
      {/if}

      {#if staleResult && staleResult.skippedRoots.length > 0}
        <div class="win-infobar-caution px-3 py-2 text-[11px]">
          <p class="font-semibold">Skipped unavailable roots:</p>
          <p class="mt-0.5 break-all opacity-90">{staleResult.skippedRoots.join(', ')}</p>
        </div>
      {/if}

      {#if staleResult}
        {#if staleResult.items.length > 0}
          <div class="win-list">
            {#each staleResult.items as item}
              <label class="win-row win-row-interactive flex cursor-pointer items-center justify-between gap-2.5 px-3 py-2.5">
                <div class="flex min-w-0 items-start gap-2.5">
                  <input
                    type="checkbox"
                    checked={selectedStalePaths.includes(item.path)}
                    onchange={() => toggleStaleItem(item.path)}
                    class="win-checkbox mt-0.5 shrink-0"
                  />
                  <div class="min-w-0">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate text-[12px] font-medium" style="color: var(--win-text);">
                        {item.projectName}
                      </span>
                      <span
                        class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                        style={item.kind === 'nodeModules'
                          ? 'background: var(--win-success-bg); color: var(--win-success-text);'
                          : 'background: var(--win-caution-bg); color: var(--win-caution-text);'}
                      >
                        {item.kind === 'nodeModules' ? 'node_modules' : 'target'}
                      </span>
                      <span class="shrink-0 tabular-nums text-[10px]" style="color: var(--win-text-tertiary);">
                        {item.ageDays}d
                      </span>
                    </div>
                    <p class="truncate font-mono text-[10px]" style="color: var(--win-text-tertiary);" title={item.path}>
                      {item.path}
                    </p>
                  </div>
                </div>
                <div class="shrink-0 text-right">
                  <div class="tabular-nums text-[12px] font-semibold" style="color: var(--win-text);">
                    {formatBytes(item.sizeBytes)}
                  </div>
                  <div class="tabular-nums text-[10px]" style="color: var(--win-text-tertiary);">
                    {item.fileCount} files
                  </div>
                </div>
              </label>
            {/each}
          </div>
        {:else}
          <div class="win-card px-3 py-6 text-center text-[11px]" style="color: var(--win-text-secondary);">
            No stale node_modules or target folders older than {config.devCleaner.staleDaysThreshold}d found.
          </div>
        {/if}
      {:else}
        <div class="win-card px-3 py-6 text-center text-[11px]" style="color: var(--win-text-secondary);">
          Click "Scan projects" to find stale build artifacts in your project roots.
        </div>
      {/if}
    </div>

    <div
      class="shrink-0 px-3.5 py-2.5"
      style="background: var(--win-bg-alt); border-top: 1px solid var(--win-stroke);"
    >
      <button
        type="button"
        disabled={cleaningStale || scanningStale || selectedStalePaths.length === 0 || selectedStaleBytes === 0}
        onclick={runCleanStale}
        class="win-btn-danger w-full px-3 py-2 text-[13px]"
      >
        {cleaningStale
          ? 'Removing selected...'
          : `Remove selected (${formatBytes(selectedStaleBytes)})`}
      </button>
    </div>
  {/if}
</div>
