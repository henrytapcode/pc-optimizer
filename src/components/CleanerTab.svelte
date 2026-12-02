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
  <div
    class="flex shrink-0 items-center justify-between gap-2 px-3.5 py-2.5"
    style="border-bottom: 1px solid var(--win-stroke);"
  >
    <div>
      <p class="text-[11px]" style="color: var(--win-text-secondary);">Reclaimable space</p>
      <p class="tabular-nums text-[18px] leading-tight font-semibold" style="color: var(--win-text);">
        {scanResult ? formatBytes(scanResult.totalBytes) : 'Scanning...'}
      </p>
    </div>
    <button
      type="button"
      disabled={scanning || cleaning}
      onclick={runScan}
      class="win-btn px-2.5 py-1.5 text-[12px]"
    >
      {scanning ? 'Scanning...' : 'Rescan'}
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-4 overflow-y-auto p-3.5">
    {#if lastClean}
      <div class="win-infobar-success px-3 py-2 text-[11px]">
        <div class="flex items-center justify-between font-semibold">
          <span>Cleaned {formatBytes(lastClean.freedBytes)}</span>
          <span class="tabular-nums opacity-80">{formatDuration(lastClean.durationMs)}</span>
        </div>
        <p class="mt-0.5 opacity-90">
          Removed {lastClean.deletedFiles} files · Skipped {lastClean.skippedFiles} locked
          {#if lastClean.requiresElevationIds.length > 0}
            · Run as Admin for {lastClean.requiresElevationIds.join(', ')}
          {/if}
        </p>
      </div>
    {/if}

    {#if errorMsg}
      <p class="win-infobar-danger px-3 py-2 text-[11px]">
        {errorMsg}
      </p>
    {/if}

    {#each [
      { title: 'Windows system cache', list: windowsCategories },
      { title: 'Browser caches · keeps logins', list: browserCategories },
    ] as section}
      {#if section.list.length > 0}
        <div>
          <h2 class="win-section-title mb-1.5 px-0.5">{section.title}</h2>
          <div class="win-list">
            {#each section.list as cat}
              <label class="win-row win-row-interactive flex cursor-pointer items-center justify-between gap-2.5 px-3 py-2.5">
                <div class="flex min-w-0 items-start gap-2.5">
                  <input
                    type="checkbox"
                    checked={selectedIds.includes(cat.id)}
                    onchange={() => toggleCategory(cat.id)}
                    class="win-checkbox mt-0.5 shrink-0"
                  />
                  <div class="min-w-0">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate text-[12px] font-medium" style="color: var(--win-text);">
                        {cat.name}
                      </span>
                      {#if cat.requiresAdmin}
                        <span
                          class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                          style="background: var(--win-caution-bg); color: var(--win-caution-text);"
                        >
                          Admin
                        </span>
                      {/if}
                    </div>
                    <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);">
                      {cat.description}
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
        </div>
      {/if}
    {/each}
  </div>

  <div
    class="shrink-0 px-3.5 py-2.5"
    style="background: var(--win-bg-alt); border-top: 1px solid var(--win-stroke);"
  >
    <button
      type="button"
      disabled={cleaning || scanning || selectedIds.length === 0 || selectedBytes === 0}
      onclick={runClean}
      class="win-btn-primary w-full px-3 py-2 text-[13px]"
    >
      {cleaning ? 'Cleaning selected...' : `Clean selected (${formatBytes(selectedBytes)})`}
    </button>
  </div>
</div>
