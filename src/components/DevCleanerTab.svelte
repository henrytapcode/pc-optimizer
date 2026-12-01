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

  // Sub-view 1: Dev Caches
  let scanningCaches = $state(false);
  let cleaningCaches = $state(false);
  let cacheResult = $state<DevCacheScanResult | null>(null);
  let selectedCacheIds = $state<string[]>([]);
  let lastCacheClean = $state<CleanResult | null>(null);
  let cacheError = $state<string | null>(null);

  // Sub-view 2: Stale Artifacts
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
    if (allCachesSelected) {
      selectedCacheIds = [];
    } else {
      selectedCacheIds = cacheResult.categories.map((c) => c.id);
    }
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
    if (allStaleSelected) {
      selectedStalePaths = [];
    } else {
      selectedStalePaths = staleResult.items.map((item) => item.path);
    }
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
  <div class="border-b border-white/[0.06] px-3.5 py-2">
    <div class="grid grid-cols-2 gap-1 rounded-lg border border-white/[0.08] bg-[#0b0f17] p-0.5">
      <button
        type="button"
        onclick={() => (activeView = 'caches')}
        class={`pressable rounded-md px-2.5 py-1.5 text-[11px] font-semibold transition-colors ${
          activeView === 'caches'
            ? 'bg-[#1a2232] text-sky-300 shadow-sm'
            : 'text-slate-400 hover:text-slate-200'
        }`}
      >
        Dev Caches
      </button>
      <button
        type="button"
        onclick={() => (activeView = 'stale')}
        class={`pressable rounded-md px-2.5 py-1.5 text-[11px] font-semibold transition-colors ${
          activeView === 'stale'
            ? 'bg-[#1a2232] text-sky-300 shadow-sm'
            : 'text-slate-400 hover:text-slate-200'
        }`}
      >
        Stale Artifacts
      </button>
    </div>
  </div>

  {#if activeView === 'caches'}
    <div class="flex items-center justify-between border-b border-white/[0.06] px-3.5 py-2.5">
      <div class="min-w-0">
        <p class="text-[11px] uppercase tracking-wider text-slate-400">Reclaimable Dev Caches</p>
        <p class="tabular-nums text-[16px] font-bold text-slate-100">
          {cacheResult ? formatBytes(cacheResult.totalBytes) : 'Scanning...'}
        </p>
      </div>
      <div class="flex shrink-0 items-center gap-1.5">
        {#if cacheResult && cacheResult.categories.length > 0}
          <button
            type="button"
            disabled={scanningCaches || cleaningCaches}
            onclick={toggleAllCaches}
            class="pressable rounded-md border border-white/[0.08] bg-[#131924] px-2 py-1.5 text-[11px] font-medium text-slate-300 hover:border-white/[0.16] disabled:opacity-50"
          >
            {allCachesSelected ? 'None' : 'All'}
          </button>
        {/if}
        <button
          type="button"
          disabled={scanningCaches || cleaningCaches}
          onclick={runCacheScan}
          class="pressable rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1.5 text-[12px] font-medium text-slate-200 hover:bg-[#243045] disabled:opacity-50"
        >
          {scanningCaches ? 'Scanning...' : 'Rescan'}
        </button>
      </div>
    </div>

    <div class="thin-scroll flex-1 space-y-2 overflow-y-auto p-3.5">
      {#if lastCacheClean}
        <div class="rounded-lg border border-emerald-400/20 bg-emerald-500/10 px-3 py-2 text-[11px] text-emerald-200">
          <div class="flex items-center justify-between font-medium">
            <span>Cleaned {formatBytes(lastCacheClean.freedBytes)}</span>
            <span class="tabular-nums text-emerald-300/80">{formatDuration(lastCacheClean.durationMs)}</span>
          </div>
          <p class="mt-0.5 text-emerald-200/75">
            Removed {lastCacheClean.deletedFiles} files · Skipped {lastCacheClean.skippedFiles} locked
          </p>
        </div>
      {/if}

      {#if cacheError}
        <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-200">
          {cacheError}
        </p>
      {/if}

      {#if cacheResult}
        <div class="space-y-1.5">
          {#each cacheResult.categories as cat}
            <label
              class="flex cursor-pointer items-center justify-between gap-2.5 rounded-lg border border-white/[0.07] bg-[#131924] px-2.5 py-2 hover:border-white/[0.14]"
            >
              <div class="flex min-w-0 items-start gap-2.5">
                <input
                  type="checkbox"
                  checked={selectedCacheIds.includes(cat.id)}
                  onchange={() => toggleCache(cat.id)}
                  class="mt-0.5 h-3.5 w-3.5 shrink-0 accent-sky-400"
                />
                <div class="min-w-0">
                  <div class="truncate text-[12px] font-medium text-slate-100" title={cat.description}>
                    {cat.name}
                  </div>
                  <p class="truncate font-mono text-[10px] text-slate-400" title={cat.pathHint}>
                    {cat.pathHint}
                  </p>
                </div>
              </div>
              <div class="shrink-0 text-right">
                <div class="tabular-nums text-[12px] font-semibold text-slate-200">
                  {formatBytes(cat.sizeBytes)}
                </div>
                <div class="tabular-nums text-[10px] text-slate-500">{cat.fileCount} files</div>
              </div>
            </label>
          {/each}
        </div>
      {:else if !cacheError}
        <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-6 text-center text-[12px] text-slate-400">
          Scanning package & build caches...
        </div>
      {/if}
    </div>

    <div class="shrink-0 border-t border-white/[0.08] bg-[#101622] px-3.5 py-2.5">
      <button
        type="button"
        disabled={cleaningCaches || scanningCaches || selectedCacheIds.length === 0 || selectedCacheBytes === 0}
        onclick={runCleanCaches}
        class="pressable w-full rounded-lg bg-sky-500 px-3 py-2 text-[13px] font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-45"
      >
        {cleaningCaches
          ? 'Cleaning selected...'
          : `Clean Selected (${formatBytes(selectedCacheBytes)})`}
      </button>
    </div>
  {:else}
    <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
      <div class="rounded-lg border border-white/[0.08] bg-[#131924] p-2.5">
        <div class="mb-1.5 flex items-center justify-between gap-2">
          <span class="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Project Roots
          </span>
          <div class="flex items-center gap-1">
            {#each STALE_DAY_OPTIONS as days}
              <button
                type="button"
                disabled={savingConfig}
                onclick={() => setStaleDays(days)}
                class={`pressable rounded px-1.5 py-0.5 text-[10px] font-semibold tabular-nums transition-colors ${
                  config.devCleaner.staleDaysThreshold === days
                    ? 'bg-sky-500/20 text-sky-300 ring-1 ring-sky-400/40'
                    : 'bg-[#0b0f17] text-slate-400 hover:text-slate-200'
                }`}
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
            class="min-w-0 flex-1 rounded-md border border-white/[0.1] bg-[#0b0f17] px-2.5 py-1.5 text-[11px] text-slate-100 placeholder:text-slate-500 focus:border-sky-400/60 focus:outline-none"
          />
          <button
            type="submit"
            disabled={savingConfig || !rootInput.trim()}
            class="pressable shrink-0 rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1.5 text-[11px] font-medium text-slate-200 hover:bg-[#243045] disabled:opacity-45"
          >
            Add
          </button>
        </form>

        {#if config.devCleaner.projectRoots.length > 0}
          <div class="mt-2 flex flex-wrap gap-1.5">
            {#each config.devCleaner.projectRoots as root}
              <span
                class="inline-flex max-w-full items-center gap-1 rounded-md border border-white/[0.08] bg-[#0b0f17] px-2 py-0.5 text-[10px] text-slate-300"
                title={root}
              >
                <span class="truncate">{root}</span>
                <button
                  type="button"
                  disabled={savingConfig}
                  onclick={() => removeProjectRoot(root)}
                  aria-label={`Remove ${root}`}
                  class="shrink-0 text-slate-500 hover:text-rose-300 disabled:opacity-50"
                >
                  ×
                </button>
              </span>
            {/each}
          </div>
        {:else}
          <p class="mt-2 text-[10px] text-slate-500">
            Add at least one workspace folder to scan for stale node_modules or target directories.
          </p>
        {/if}

        <div class="mt-2.5 flex items-center justify-between gap-2">
          <button
            type="button"
            disabled={scanningStale || cleaningStale || config.devCleaner.projectRoots.length === 0}
            onclick={runStaleScan}
            class="pressable flex-1 rounded-md border border-sky-400/25 bg-sky-500/15 px-3 py-1.5 text-[12px] font-semibold text-sky-200 hover:bg-sky-500/25 disabled:opacity-45"
          >
            {scanningStale ? 'Scanning Projects...' : 'Scan Projects'}
          </button>
          {#if staleResult && staleResult.items.length > 0}
            <button
              type="button"
              disabled={scanningStale || cleaningStale}
              onclick={toggleAllStale}
              class="pressable shrink-0 rounded-md border border-white/[0.08] bg-[#0b0f17] px-2.5 py-1.5 text-[11px] font-medium text-slate-300 hover:border-white/[0.16] disabled:opacity-50"
            >
              {allStaleSelected ? 'None' : 'All'}
            </button>
          {/if}
        </div>
      </div>

      {#if lastStaleClean}
        <div class="rounded-lg border border-emerald-400/20 bg-emerald-500/10 px-3 py-2 text-[11px] text-emerald-200">
          <div class="flex items-center justify-between font-medium">
            <span>Removed {formatBytes(lastStaleClean.freedBytes)}</span>
            <span class="tabular-nums text-emerald-300/80">{formatDuration(lastStaleClean.durationMs)}</span>
          </div>
          <p class="mt-0.5 text-emerald-200/75">
            Deleted {lastStaleClean.deletedFiles} files · Skipped {lastStaleClean.skippedFiles} locked
          </p>
        </div>
      {/if}

      {#if staleError}
        <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-200">
          {staleError}
        </p>
      {/if}

      {#if staleResult && staleResult.skippedRoots.length > 0}
        <div class="rounded-lg border border-amber-400/25 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
          <p class="font-medium">Skipped unavailable roots:</p>
          <p class="mt-0.5 break-all text-amber-200/80">{staleResult.skippedRoots.join(', ')}</p>
        </div>
      {/if}

      {#if staleResult}
        {#if staleResult.items.length > 0}
          <div class="space-y-1.5">
            {#each staleResult.items as item}
              <label
                class="flex cursor-pointer items-center justify-between gap-2.5 rounded-lg border border-white/[0.07] bg-[#131924] px-2.5 py-2 hover:border-white/[0.14]"
              >
                <div class="flex min-w-0 items-start gap-2.5">
                  <input
                    type="checkbox"
                    checked={selectedStalePaths.includes(item.path)}
                    onchange={() => toggleStaleItem(item.path)}
                    class="mt-0.5 h-3.5 w-3.5 shrink-0 accent-sky-400"
                  />
                  <div class="min-w-0">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate text-[12px] font-medium text-slate-100">
                        {item.projectName}
                      </span>
                      <span
                        class={`shrink-0 rounded px-1 py-0.5 text-[9px] font-semibold ${
                          item.kind === 'nodeModules'
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-amber-500/15 text-amber-300'
                        }`}
                      >
                        {item.kind === 'nodeModules' ? 'node_modules' : 'target'}
                      </span>
                      <span class="shrink-0 tabular-nums text-[10px] text-slate-400">
                        {item.ageDays}d old
                      </span>
                    </div>
                    <p class="truncate font-mono text-[10px] text-slate-400" title={item.path}>
                      {item.path}
                    </p>
                  </div>
                </div>
                <div class="shrink-0 text-right">
                  <div class="tabular-nums text-[12px] font-semibold text-slate-200">
                    {formatBytes(item.sizeBytes)}
                  </div>
                  <div class="tabular-nums text-[10px] text-slate-500">{item.fileCount} files</div>
                </div>
              </label>
            {/each}
          </div>
        {:else}
          <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-5 text-center text-[11px] text-slate-400">
            No stale node_modules or target folders older than {config.devCleaner.staleDaysThreshold}d found.
          </div>
        {/if}
      {:else}
        <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-5 text-center text-[11px] text-slate-400">
          Click "Scan Projects" to find stale build artifacts in your project roots.
        </div>
      {/if}
    </div>

    <div class="shrink-0 border-t border-white/[0.08] bg-[#101622] px-3.5 py-2.5">
      <button
        type="button"
        disabled={cleaningStale || scanningStale || selectedStalePaths.length === 0 || selectedStaleBytes === 0}
        onclick={runCleanStale}
        class="pressable w-full rounded-lg bg-rose-500 px-3 py-2 text-[13px] font-semibold text-white hover:bg-rose-400 disabled:opacity-45"
      >
        {cleaningStale
          ? 'Removing selected...'
          : `Remove Selected (${formatBytes(selectedStaleBytes)})`}
      </button>
    </div>
  {/if}
</div>
