<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes, formatDuration } from '../lib/format';
  import type { DiskScanStatus, DriveInfo } from '../lib/types';

  type ResultView = 'folders' | 'files';

  const THRESHOLD_OPTIONS = [
    { label: '100 MB', value: 100 },
    { label: '250 MB', value: 250 },
    { label: '500 MB', value: 500 },
    { label: '1 GB', value: 1024 },
  ] as const;

  let drives = $state<DriveInfo[]>([]);
  let loadingDrives = $state(false);
  let customPath = $state('');
  let minLargeFileMb = $state<number>(250);

  let scanStatus = $state<DiskScanStatus | null>(null);
  let startingScan = $state(false);
  let cancelling = $state(false);
  let resultView = $state<ResultView>('folders');
  let errorMsg = $state<string | null>(null);

  let pollTimer: ReturnType<typeof setInterval> | null = null;
  let pollInFlight = false;

  const isScanning = $derived(scanStatus?.state === 'scanning');

  function stopPolling() {
    if (pollTimer !== null) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
  }

  function startPolling() {
    stopPolling();
    pollTimer = setInterval(async () => {
      if (pollInFlight) return;
      pollInFlight = true;
      try {
        const status = await api.getDiskScanStatus();
        scanStatus = status;
        if (status.state !== 'scanning') {
          stopPolling();
          if (status.state === 'failed' && status.error) {
            errorMsg = status.error;
          }
        }
      } catch (err) {
        errorMsg = extractErrorMessage(err);
        stopPolling();
      } finally {
        pollInFlight = false;
      }
    }, 350);
  }

  async function loadDrives() {
    loadingDrives = true;
    try {
      drives = await api.listDrives();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      loadingDrives = false;
    }
  }

  async function startScan(rootPath: string) {
    const trimmed = rootPath.trim();
    if (!trimmed || startingScan || isScanning) return;
    startingScan = true;
    errorMsg = null;
    try {
      const status = await api.startDiskScan(trimmed, minLargeFileMb);
      scanStatus = status;
      if (status.state === 'scanning') {
        startPolling();
      } else if (status.state === 'failed' && status.error) {
        errorMsg = status.error;
      }
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      startingScan = false;
    }
  }

  async function cancelScan() {
    if (!isScanning || cancelling) return;
    cancelling = true;
    try {
      const status = await api.cancelDiskScan();
      scanStatus = status;
      if (status.state !== 'scanning') {
        stopPolling();
      }
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      cancelling = false;
    }
  }

  async function revealFile(path: string) {
    errorMsg = null;
    try {
      await api.revealInExplorer(path);
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    }
  }

  function driveUsedPct(drive: DriveInfo): number {
    if (drive.totalBytes <= 0) return 0;
    return Math.min(100, Math.max(0, Math.round((drive.usedBytes / drive.totalBytes) * 100)));
  }

  onMount(() => {
    void loadDrives();
    void api
      .getDiskScanStatus()
      .then((status) => {
        if (status.state !== 'idle') {
          scanStatus = status;
          if (status.state === 'scanning') {
            startPolling();
          }
        }
      })
      .catch(() => {});

    return () => {
      stopPolling();
    };
  });
</script>

<div class="flex h-full flex-col">
  <div
    class="flex shrink-0 items-center justify-between gap-2 px-3.5 py-2.5"
    style="border-bottom: 1px solid var(--win-stroke);"
  >
    <div class="min-w-0">
      <p class="text-[12px] font-semibold" style="color: var(--win-text);">Disk analyzer</p>
      <p class="truncate text-[11px]" style="color: var(--win-text-tertiary);">
        Large files threshold
      </p>
    </div>
    <div class="win-segmented shrink-0 text-[10px]">
      {#each THRESHOLD_OPTIONS as opt}
        <button
          type="button"
          disabled={isScanning || startingScan}
          onclick={() => (minLargeFileMb = opt.value)}
          data-active={minLargeFileMb === opt.value ? 'true' : 'false'}
          class="win-segment tabular-nums px-1.5 py-1 disabled:opacity-50"
        >
          {opt.label}
        </button>
      {/each}
    </div>
  </div>

  <div class="thin-scroll flex-1 space-y-4 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="win-infobar-danger px-3 py-2 text-[11px]">
        {errorMsg}
      </p>
    {/if}

    <section class="space-y-2">
      <div class="flex items-center justify-between px-0.5">
        <h2 class="win-section-title">Local drives</h2>
        {#if loadingDrives}
          <span class="text-[10px]" style="color: var(--win-text-tertiary);">Loading...</span>
        {/if}
      </div>

      {#if drives.length > 0}
        <div class="win-list">
          {#each drives as drive}
            {@const usedPct = driveUsedPct(drive)}
            <div class="px-3 py-2.5">
              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-1.5">
                    <span class="font-mono text-[12px] font-semibold" style="color: var(--win-text);">
                      {drive.rootPath}
                    </span>
                    <span class="truncate text-[11px]" style="color: var(--win-text-secondary);">
                      {drive.label || 'Local Disk'}
                    </span>
                  </div>
                  <p class="tabular-nums text-[11px]" style="color: var(--win-text-tertiary);">
                    {formatBytes(drive.usedBytes)} / {formatBytes(drive.totalBytes)} · {formatBytes(drive.freeBytes)} free
                  </p>
                </div>
                <button
                  type="button"
                  disabled={isScanning || startingScan}
                  onclick={() => startScan(drive.rootPath)}
                  class="win-btn shrink-0 px-2.5 py-1 text-[11px]"
                >
                  Scan
                </button>
              </div>
              <div
                class="mt-2 h-1.5 w-full overflow-hidden rounded-full"
                style="background: var(--win-meter-track);"
              >
                <div
                  class="h-full rounded-full"
                  style="width: {usedPct}%; background: {usedPct >= 90
                    ? 'var(--win-danger-dot)'
                    : usedPct >= 75
                      ? 'var(--win-caution-dot)'
                      : 'var(--win-accent)'}; transition: width 220ms var(--ease-out);"
                ></div>
              </div>
            </div>
          {/each}
        </div>
      {:else if !loadingDrives}
        <div class="win-card px-3 py-4 text-center text-[11px]" style="color: var(--win-text-secondary);">
          No fixed drives detected.
        </div>
      {/if}

      <form
        class="flex gap-1.5"
        onsubmit={(e) => {
          e.preventDefault();
          void startScan(customPath);
        }}
      >
        <input
          type="text"
          bind:value={customPath}
          disabled={isScanning || startingScan}
          placeholder="Custom folder (e.g. C:\Users)"
          class="win-input min-w-0 flex-1 px-2.5 py-1.5 text-[11px]"
        />
        <button
          type="submit"
          disabled={isScanning || startingScan || !customPath.trim()}
          class="win-btn shrink-0 px-3 py-1.5 text-[11px]"
        >
          Scan
        </button>
      </form>
    </section>

    {#if isScanning && scanStatus}
      <section class="win-card p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <p class="text-[12px] font-semibold" style="color: var(--win-accent-soft);">Scanning</p>
            <p class="truncate font-mono text-[10px]" style="color: var(--win-text-tertiary);" title={scanStatus.rootPath}>
              {scanStatus.rootPath}
            </p>
          </div>
          <button
            type="button"
            disabled={cancelling}
            onclick={cancelScan}
            class="win-btn-danger shrink-0 px-2.5 py-1 text-[11px]"
          >
            {cancelling ? 'Cancelling...' : 'Cancel'}
          </button>
        </div>

        <div
          class="mt-2.5 h-1.5 w-full overflow-hidden rounded-full"
          style="background: var(--win-meter-track);"
        >
          <div class="h-full w-2/3 animate-pulse rounded-full" style="background: var(--win-accent);"></div>
        </div>

        <div class="mt-2.5 grid grid-cols-2 gap-2 text-[11px]">
          <div class="rounded-[6px] px-2.5 py-1.5" style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke);">
            <span class="block text-[10px]" style="color: var(--win-text-tertiary);">Scanned</span>
            <span class="tabular-nums font-semibold" style="color: var(--win-text);">
              {formatBytes(scanStatus.scannedBytes)}
            </span>
          </div>
          <div class="rounded-[6px] px-2.5 py-1.5" style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke);">
            <span class="block text-[10px]" style="color: var(--win-text-tertiary);">Elapsed</span>
            <span class="tabular-nums font-semibold" style="color: var(--win-text);">
              {formatDuration(scanStatus.elapsedMs)}
            </span>
          </div>
          <div class="rounded-[6px] px-2.5 py-1.5" style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke);">
            <span class="block text-[10px]" style="color: var(--win-text-tertiary);">Files</span>
            <span class="tabular-nums font-semibold" style="color: var(--win-text);">
              {scanStatus.scannedFiles.toLocaleString()}
            </span>
          </div>
          <div class="rounded-[6px] px-2.5 py-1.5" style="background: var(--win-card-subtle); border: 1px solid var(--win-stroke);">
            <span class="block text-[10px]" style="color: var(--win-text-tertiary);">Folders</span>
            <span class="tabular-nums font-semibold" style="color: var(--win-text);">
              {scanStatus.scannedDirs.toLocaleString()}
            </span>
          </div>
        </div>
      </section>
    {:else if scanStatus && (scanStatus.state === 'completed' || scanStatus.state === 'cancelled')}
      <section class="space-y-2.5">
        <div class="win-card px-3 py-2">
          <div class="flex items-center gap-1.5">
            <span class="truncate font-mono text-[11px] font-semibold" style="color: var(--win-text);" title={scanStatus.rootPath}>
              {scanStatus.rootPath}
            </span>
            {#if scanStatus.state === 'cancelled'}
              <span
                class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                style="background: var(--win-caution-bg); color: var(--win-caution-text);"
              >
                Partial
              </span>
            {/if}
          </div>
          <p class="tabular-nums text-[11px]" style="color: var(--win-text-tertiary);">
            {formatBytes(scanStatus.scannedBytes)} · {scanStatus.scannedFiles.toLocaleString()} files · {formatDuration(scanStatus.elapsedMs)}
          </p>
        </div>

        {#if scanStatus.truncated}
          <div class="win-infobar-caution px-3 py-2 text-[11px]">
            Scan reached the safety entry cap; results reflect the scanned portion only.
          </div>
        {/if}

        <div class="win-segmented win-segmented-fill text-[11px]">
          <button
            type="button"
            onclick={() => (resultView = 'folders')}
            data-active={resultView === 'folders' ? 'true' : 'false'}
            class="win-segment py-1"
          >
            Top folders ({scanStatus.topFolders.length})
          </button>
          <button
            type="button"
            onclick={() => (resultView = 'files')}
            data-active={resultView === 'files' ? 'true' : 'false'}
            class="win-segment py-1"
          >
            Large files ({scanStatus.largeFiles.length})
          </button>
        </div>

        {#if resultView === 'folders'}
          {#if scanStatus.topFolders.length > 0}
            <div class="win-list">
              {#each scanStatus.topFolders as folder}
                {@const barWidth = Math.max(2, Math.min(100, folder.pctOfScanned))}
                <div class="px-3 py-2.5">
                  <div class="flex items-center justify-between gap-2">
                    <div class="min-w-0">
                      <p class="truncate text-[12px] font-medium" style="color: var(--win-text);" title={folder.path}>
                        {folder.name}
                      </p>
                      <p class="tabular-nums text-[10px]" style="color: var(--win-text-tertiary);">
                        {folder.fileCount.toLocaleString()} files
                      </p>
                    </div>
                    <div class="shrink-0 text-right">
                      <p class="tabular-nums text-[12px] font-semibold" style="color: var(--win-text);">
                        {formatBytes(folder.sizeBytes)}
                      </p>
                      <p class="tabular-nums text-[10px]" style="color: var(--win-text-secondary);">
                        {folder.pctOfScanned.toFixed(1)}%
                      </p>
                    </div>
                  </div>
                  <div
                    class="mt-1.5 h-1.5 w-full overflow-hidden rounded-full"
                    style="background: var(--win-meter-track);"
                  >
                    <div
                      class="h-full rounded-full"
                      style="width: {barWidth}%; background: var(--win-accent);"
                    ></div>
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <div class="win-card px-3 py-5 text-center text-[11px]" style="color: var(--win-text-secondary);">
              No subfolder data available for this scan.
            </div>
          {/if}
        {:else if scanStatus.largeFiles.length > 0}
          <div class="win-list">
            {#each scanStatus.largeFiles as file}
              <div class="flex items-center justify-between gap-2 px-3 py-2.5">
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <span class="truncate text-[12px] font-medium" style="color: var(--win-text);" title={file.name}>
                      {file.name}
                    </span>
                    <span class="shrink-0 tabular-nums text-[11px] font-semibold" style="color: var(--win-accent-soft);">
                      {formatBytes(file.sizeBytes)}
                    </span>
                  </div>
                  <p class="truncate font-mono text-[10px]" style="color: var(--win-text-tertiary);" title={file.path}>
                    {file.path}
                  </p>
                </div>
                <button
                  type="button"
                  onclick={() => revealFile(file.path)}
                  class="win-btn shrink-0 px-2 py-1 text-[11px]"
                >
                  Reveal
                </button>
              </div>
            {/each}
          </div>
        {:else}
          <div class="win-card px-3 py-5 text-center text-[11px]" style="color: var(--win-text-secondary);">
            No files ≥ {scanStatus.minLargeFileMb} MB found.
          </div>
        {/if}
      </section>
    {/if}
  </div>
</div>
