<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes, formatDuration } from '../lib/format';
  import type { CleanResult, JunkScanResult } from '../lib/types';

  let scanning = $state(false);
  let cleaning = $state(false);
  let scanResult = $state<JunkScanResult | null>(null);
  let selectedIds = $state<string[]>([]);
  let lastClean = $state<CleanResult | null>(null);
  let errorMsg = $state<string | null>(null);

  const selectedBytes = $derived(
    scanResult
      ? scanResult.categories
          .filter((c) => selectedIds.includes(c.id))
          .reduce((sum, c) => sum + c.sizeBytes, 0)
      : 0,
  );

  const windowsCategories = $derived(
    scanResult ? scanResult.categories.filter((c) => c.group === 'windows') : [],
  );
  const browserCategories = $derived(
    scanResult ? scanResult.categories.filter((c) => c.group === 'browser') : [],
  );

  async function fetchScan() {
    scanning = true;
    errorMsg = null;
    try {
      const res = await api.scanJunk();
      scanResult = res;
      selectedIds = res.categories
        .filter((c) => c.sizeBytes > 0 && !c.requiresAdmin)
        .map((c) => c.id);
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      scanning = false;
    }
  }

  async function runScan() {
    if (scanning || cleaning) return;
    await fetchScan();
  }

  async function runClean() {
    if (cleaning || selectedIds.length === 0) return;
    cleaning = true;
    errorMsg = null;
    try {
      const res = await api.cleanJunk(selectedIds);
      lastClean = res;
      await fetchScan();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      cleaning = false;
    }
  }

  function toggleCategory(id: string) {
    if (selectedIds.includes(id)) {
      selectedIds = selectedIds.filter((item) => item !== id);
    } else {
      selectedIds = [...selectedIds, id];
    }
  }

  onMount(() => {
    void fetchScan();
  });
</script>

<div class="flex h-full flex-col">
  <div class="flex items-center justify-between border-b border-white/[0.06] px-3.5 py-2.5">
    <div>
      <p class="text-[11px] uppercase tracking-wider text-slate-400">Reclaimable Junk</p>
      <p class="tabular-nums text-[16px] font-bold text-slate-100">
        {scanResult ? formatBytes(scanResult.totalBytes) : 'Scanning...'}
      </p>
    </div>
    <button
      type="button"
      disabled={scanning || cleaning}
      onclick={runScan}
      class="pressable rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1.5 text-[12px] font-medium text-slate-200 hover:bg-[#243045] disabled:opacity-50"
    >
      {scanning ? 'Scanning...' : 'Rescan'}
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
    {#if lastClean}
      <div class="rounded-lg border border-emerald-400/20 bg-emerald-500/10 px-3 py-2 text-[11px] text-emerald-200">
        <div class="flex items-center justify-between font-medium">
          <span>Cleaned {formatBytes(lastClean.freedBytes)}</span>
          <span class="tabular-nums text-emerald-300/80">{formatDuration(lastClean.durationMs)}</span>
        </div>
        <p class="mt-0.5 text-emerald-200/75">
          Removed {lastClean.deletedFiles} files · Skipped {lastClean.skippedFiles} locked
          {#if lastClean.requiresElevationIds.length > 0}
            · Run as Admin for {lastClean.requiresElevationIds.join(', ')}
          {/if}
        </p>
      </div>
    {/if}

    {#if errorMsg}
      <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-200">
        {errorMsg}
      </p>
    {/if}

    {#each [
      { title: 'Windows System Cache', list: windowsCategories },
      { title: 'Browser Caches (Safe - Keeps Logins)', list: browserCategories },
    ] as section}
      {#if section.list.length > 0}
        <div>
          <h2 class="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            {section.title}
          </h2>
          <div class="space-y-1.5">
            {#each section.list as cat}
              <label
                class="flex cursor-pointer items-center justify-between gap-2.5 rounded-lg border border-white/[0.07] bg-[#131924] px-2.5 py-2 hover:border-white/[0.14]"
              >
                <div class="flex min-w-0 items-start gap-2.5">
                  <input
                    type="checkbox"
                    checked={selectedIds.includes(cat.id)}
                    onchange={() => toggleCategory(cat.id)}
                    class="mt-0.5 h-3.5 w-3.5 accent-sky-400"
                  />
                  <div class="min-w-0">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate text-[12px] font-medium text-slate-100">{cat.name}</span>
                      {#if cat.requiresAdmin}
                        <span class="rounded bg-amber-500/15 px-1 py-0.2 text-[9px] font-medium text-amber-300">
                          Admin
                        </span>
                      {/if}
                    </div>
                    <p class="truncate text-[10px] text-slate-400">{cat.description}</p>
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
        </div>
      {/if}
    {/each}
  </div>

  <div class="shrink-0 border-t border-white/[0.08] bg-[#101622] px-3.5 py-2.5">
    <button
      type="button"
      disabled={cleaning || scanning || selectedIds.length === 0 || selectedBytes === 0}
      onclick={runClean}
      class="pressable w-full rounded-lg bg-sky-500 px-3 py-2 text-[13px] font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-45"
    >
      {cleaning
        ? 'Cleaning selected...'
        : `Clean Selected (${formatBytes(selectedBytes)})`}
    </button>
  </div>
</div>
