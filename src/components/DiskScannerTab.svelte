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
      .catch(() => {
        // Ignore initial status probe failure; user can still start a scan.
      });

    return () => {
      stopPolling();
    };
  });
</script>

<div class="flex h-full flex-col">
  <div class="border-b border-white/[0.06] px-3.5 py-2.5">
    <div class="flex items-center justify-between gap-2">
      <div class="min-w-0">
        <p class="text-[11px] uppercase tracking-wider text-slate-400">Disk Space Analyzer</p>
        <p class="truncate text-[12px] font-medium text-slate-200">
          Large files & top folder breakdown
        </p>
      </div>
      <div class="flex shrink-0 items-center gap-1">
        {#each THRESHOLD_OPTIONS as opt}
          <button
            type="button"
            disabled={isScanning || startingScan}
            onclick={() => (minLargeFileMb = opt.value)}
            class={`pressable rounded px-1.5 py-1 text-[10px] font-semibold tabular-nums transition-colors ${
              minLargeFileMb === opt.value
                ? 'bg-sky-500/20 text-sky-300 ring-1 ring-sky-400/40'
                : 'bg-[#131924] text-slate-400 hover:text-slate-200'
            } disabled:opacity-50`}
          >
            {opt.label}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-200">
        {errorMsg}
      </p>
    {/if}

    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <h2 class="text-[11px] font-semibold uppercase tracking-wider text-slate-400">Drives</h2>
        {#if loadingDrives}
          <span class="text-[10px] text-slate-500">Loading...</span>
        {/if}
      </div>

      {#if drives.length > 0}
        <div class="space-y-1.5">
          {#each drives as drive}
            {@const usedPct = driveUsedPct(drive)}
            <div class="rounded-lg border border-white/[0.08] bg-[#131924] px-2.5 py-2">
              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-1.5">
                    <span class="font-mono text-[12px] font-bold text-slate-100">{drive.rootPath}</span>
                    <span class="truncate text-[11px] text-slate-400">
                      {drive.label || 'Local Disk'}
                    </span>
                  </div>
                  <p class="tabular-nums text-[10px] text-slate-400">
                    {formatBytes(drive.usedBytes)} / {formatBytes(drive.totalBytes)} · {formatBytes(drive.freeBytes)} free
                  </p>
                </div>
                <button
                  type="button"
                  disabled={isScanning || startingScan}
                  onclick={() => startScan(drive.rootPath)}
                  class="pressable shrink-0 rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1 text-[11px] font-semibold text-sky-300 hover:bg-[#243045] disabled:opacity-45"
                >
                  Scan
                </button>
              </div>
              <div class="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[#0b0f17]">
                <div
                  class={`h-full rounded-full transition-all ${
                    usedPct >= 90 ? 'bg-rose-400' : usedPct >= 75 ? 'bg-amber-400' : 'bg-sky-400'
                  }`}
                  style={`width: ${usedPct}%`}
                ></div>
              </div>
            </div>
          {/each}
        </div>
      {:else if !loadingDrives}
        <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-3 text-center text-[11px] text-slate-400">
          No fixed drives detected.
        </div>
      {/if}

      <form
        class="flex gap-1.5 pt-0.5"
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
          class="min-w-0 flex-1 rounded-md border border-white/[0.1] bg-[#0b0f17] px-2.5 py-1.5 text-[11px] text-slate-100 placeholder:text-slate-500 focus:border-sky-400/60 focus:outline-none disabled:opacity-50"
        />
        <button
          type="submit"
          disabled={isScanning || startingScan || !customPath.trim()}
          class="pressable shrink-0 rounded-md border border-white/[0.1] bg-[#1a2232] px-2.5 py-1.5 text-[11px] font-medium text-slate-200 hover:bg-[#243045] disabled:opacity-45"
        >
          Scan
        </button>
      </form>
    </div>

    {#if isScanning && scanStatus}
      <div class="rounded-lg border border-sky-400/25 bg-[#131924] p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <p class="text-[11px] font-semibold text-sky-300">Scanning</p>
            <p class="truncate font-mono text-[10px] text-slate-400" title={scanStatus.rootPath}>
              {scanStatus.rootPath}
            </p>
          </div>
          <button
            type="button"
            disabled={cancelling}
            onclick={cancelScan}
            class="pressable shrink-0 rounded-md bg-rose-500/90 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-rose-400 disabled:opacity-50"
          >
            {cancelling ? 'Cancelling...' : 'Cancel'}
          </button>
        </div>

        <div class="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-[#0b0f17]">
          <div class="h-full w-2/3 animate-pulse rounded-full bg-sky-400"></div>
        </div>

        <div class="mt-2.5 grid grid-cols-2 gap-2 text-[11px]">
          <div class="rounded bg-[#0b0f17] px-2 py-1.5">
            <span class="block text-[9px] uppercase text-slate-500">Scanned</span>
            <span class="tabular-nums font-semibold text-slate-200">
              {formatBytes(scanStatus.scannedBytes)}
            </span>
          </div>
          <div class="rounded bg-[#0b0f17] px-2 py-1.5">
            <span class="block text-[9px] uppercase text-slate-500">Elapsed</span>
            <span class="tabular-nums font-semibold text-slate-200">
              {formatDuration(scanStatus.elapsedMs)}
            </span>
          </div>
          <div class="rounded bg-[#0b0f17] px-2 py-1.5">
            <span class="block text-[9px] uppercase text-slate-500">Files</span>
            <span class="tabular-nums font-semibold text-slate-200">
              {scanStatus.scannedFiles.toLocaleString()}
            </span>
          </div>
          <div class="rounded bg-[#0b0f17] px-2 py-1.5">
            <span class="block text-[9px] uppercase text-slate-500">Folders</span>
            <span class="tabular-nums font-semibold text-slate-200">
              {scanStatus.scannedDirs.toLocaleString()}
            </span>
          </div>
        </div>
      </div>
    {:else if scanStatus && (scanStatus.state === 'completed' || scanStatus.state === 'cancelled')}
      <div class="space-y-2.5">
        <div class="flex items-center justify-between gap-2 rounded-lg border border-white/[0.08] bg-[#131924] px-2.5 py-2">
          <div class="min-w-0">
            <div class="flex items-center gap-1.5">
              <span class="truncate font-mono text-[11px] font-semibold text-slate-200" title={scanStatus.rootPath}>
                {scanStatus.rootPath}
              </span>
              {#if scanStatus.state === 'cancelled'}
                <span class="shrink-0 rounded bg-amber-500/15 px-1.5 py-0.5 text-[9px] font-semibold text-amber-300">
                  Partial (Cancelled)
                </span>
              {/if}
            </div>
            <p class="tabular-nums text-[10px] text-slate-400">
              {formatBytes(scanStatus.scannedBytes)} · {scanStatus.scannedFiles.toLocaleString()} files · {formatDuration(scanStatus.elapsedMs)}
            </p>
          </div>
        </div>

        {#if scanStatus.truncated}
          <div class="rounded-lg border border-amber-400/25 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
            Scan reached the safety entry cap; results reflect the scanned portion only.
          </div>
        {/if}

        <div class="grid grid-cols-2 gap-1 rounded-lg border border-white/[0.08] bg-[#0b0f17] p-0.5">
          <button
            type="button"
            onclick={() => (resultView = 'folders')}
            class={`pressable rounded-md px-2 py-1 text-[11px] font-semibold transition-colors ${
              resultView === 'folders'
                ? 'bg-[#1a2232] text-sky-300'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            Top Folders ({scanStatus.topFolders.length})
          </button>
          <button
            type="button"
            onclick={() => (resultView = 'files')}
            class={`pressable rounded-md px-2 py-1 text-[11px] font-semibold transition-colors ${
              resultView === 'files'
                ? 'bg-[#1a2232] text-sky-300'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            Large Files ({scanStatus.largeFiles.length})
          </button>
        </div>

        {#if resultView === 'folders'}
          {#if scanStatus.topFolders.length > 0}
            <div class="space-y-1.5">
              {#each scanStatus.topFolders as folder}
                {@const barWidth = Math.max(2, Math.min(100, folder.pctOfScanned))}
                <div class="rounded-lg border border-white/[0.07] bg-[#131924] px-2.5 py-2">
                  <div class="flex items-center justify-between gap-2">
                    <div class="min-w-0">
                      <p class="truncate text-[12px] font-medium text-slate-100" title={folder.path}>
                        {folder.name}
                      </p>
                      <p class="tabular-nums text-[10px] text-slate-400">
                        {folder.fileCount.toLocaleString()} files
                      </p>
                    </div>
                    <div class="shrink-0 text-right">
                      <p class="tabular-nums text-[12px] font-semibold text-slate-200">
                        {formatBytes(folder.sizeBytes)}
                      </p>
                      <p class="tabular-nums text-[10px] text-sky-300/85">
                        {folder.pctOfScanned.toFixed(1)}%
                      </p>
                    </div>
                  </div>
                  <div class="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[#0b0f17]">
                    <div
                      class="h-full rounded-full bg-sky-400"
                      style={`width: ${barWidth}%`}
                    ></div>
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-5 text-center text-[11px] text-slate-400">
              No subfolder data available for this scan.
            </div>
          {/if}
        {:else if scanStatus.largeFiles.length > 0}
          <div class="space-y-1.5">
            {#each scanStatus.largeFiles as file}
              <div class="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#131924] px-2.5 py-2">
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <span class="truncate text-[12px] font-medium text-slate-100" title={file.name}>
                      {file.name}
                    </span>
                    <span class="shrink-0 tabular-nums text-[11px] font-semibold text-sky-300">
                      {formatBytes(file.sizeBytes)}
                    </span>
                  </div>
                  <p class="truncate font-mono text-[10px] text-slate-400" title={file.path}>
                    {file.path}
                  </p>
                </div>
                <button
                  type="button"
                  onclick={() => revealFile(file.path)}
                  class="pressable shrink-0 rounded-md border border-white/[0.1] bg-[#1a2232] px-2 py-1 text-[10px] font-medium text-slate-200 hover:bg-[#243045]"
                >
                  Reveal
                </button>
              </div>
            {/each}
          </div>
        {:else}
          <div class="rounded-lg border border-white/[0.06] bg-[#131924] px-3 py-5 text-center text-[11px] text-slate-400">
            No files ≥ {scanStatus.minLargeFileMb} MB found.
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>
