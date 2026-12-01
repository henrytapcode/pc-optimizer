<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes } from '../lib/format';
  import type { CleanResult, InstalledApp, LeftoverItem, LeftoverRoot, LeftoverTarget } from '../lib/types';

  let apps = $state<InstalledApp[]>([]);
  let searchQuery = $state('');
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);

  let launchingId = $state<string | null>(null);
  let uninstallBanner = $state<{ app: InstalledApp; message: string } | null>(null);

  let activeLeftoverApp = $state<InstalledApp | null>(null);
  let scanningLeftovers = $state(false);
  let cleaningLeftovers = $state(false);
  let leftovers = $state<LeftoverItem[]>([]);
  let selectedKeys = $state<Record<string, boolean>>({});
  let leftoverCleanResult = $state<CleanResult | null>(null);

  const filteredApps = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return apps;
    return apps.filter(
      (app) =>
        app.name.toLowerCase().includes(q) ||
        app.publisher.toLowerCase().includes(q),
    );
  });

  const selectedCount = $derived(
    leftovers.reduce((count, item) => (selectedKeys[itemKey(item)] ? count + 1 : count), 0),
  );

  const selectedBytes = $derived(
    leftovers.reduce(
      (total, item) => (selectedKeys[itemKey(item)] ? total + item.sizeBytes : total),
      0,
    ),
  );

  function itemKey(item: LeftoverItem): string {
    return `${item.root}:${item.folderName}`;
  }

  function rootLabel(root: LeftoverRoot): string {
    if (root === 'localAppData') return 'LocalAppData';
    if (root === 'roamingAppData') return 'Roaming';
    return 'ProgramData';
  }

  async function loadApps() {
    loading = true;
    errorMsg = null;
    try {
      apps = await api.listInstalledApps();
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  async function handleUninstall(app: InstalledApp) {
    launchingId = app.id;
    errorMsg = null;
    try {
      await api.launchUninstaller(app.id);
      uninstallBanner = {
        app,
        message: `Uninstaller launched for ${app.name}. After it finishes, scan leftovers below.`,
      };
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      launchingId = null;
    }
  }

  async function handleScanLeftovers(app: InstalledApp) {
    activeLeftoverApp = app;
    scanningLeftovers = true;
    leftoverCleanResult = null;
    selectedKeys = {};
    errorMsg = null;
    try {
      leftovers = await api.scanAppLeftovers(app.name, app.publisher || null);
    } catch (err) {
      leftovers = [];
      errorMsg = extractErrorMessage(err);
    } finally {
      scanningLeftovers = false;
    }
  }

  function toggleLeftover(item: LeftoverItem) {
    const key = itemKey(item);
    selectedKeys = {
      ...selectedKeys,
      [key]: !selectedKeys[key],
    };
  }

  async function handleDeleteLeftovers() {
    if (!activeLeftoverApp || selectedCount === 0) return;
    cleaningLeftovers = true;
    errorMsg = null;
    try {
      const targets: LeftoverTarget[] = leftovers
        .filter((item) => selectedKeys[itemKey(item)])
        .map((item) => ({ root: item.root, folderName: item.folderName }));

      const result = await api.cleanAppLeftovers(targets);
      leftoverCleanResult = result;
      selectedKeys = {};
      leftovers = await api.scanAppLeftovers(
        activeLeftoverApp.name,
        activeLeftoverApp.publisher || null,
      );
    } catch (err) {
      errorMsg = extractErrorMessage(err);
    } finally {
      cleaningLeftovers = false;
    }
  }

  function closeLeftoverPanel() {
    activeLeftoverApp = null;
    leftovers = [];
    selectedKeys = {};
    leftoverCleanResult = null;
  }

  onMount(() => {
    loadApps();
  });
</script>

<div class="flex h-full flex-col">
  <div class="flex items-center gap-2 border-b border-white/[0.06] px-3.5 py-2.5">
    <div class="relative min-w-0 flex-1">
      <input
        type="text"
        bind:value={searchQuery}
        placeholder="Search apps or publishers..."
        aria-label="Search installed apps"
        class="w-full rounded-lg border border-white/[0.08] bg-[#0b0f17] px-2.5 py-1.5 text-[11px] text-slate-100 placeholder:text-slate-500 focus:border-sky-400/50 focus:outline-none"
      />
    </div>

    <span class="tabular-nums shrink-0 rounded-md bg-[#131924] px-2 py-1 text-[10px] font-medium text-slate-300 ring-1 ring-white/[0.08]">
      {filteredApps.length}
    </span>

    <button
      type="button"
      disabled={loading}
      onclick={loadApps}
      class="pressable shrink-0 rounded-md border border-white/[0.1] bg-[#1a2232] px-2 py-1 text-[11px] text-slate-300 hover:bg-[#243045] disabled:opacity-50"
    >
      Refresh
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-2 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="rounded-lg border border-rose-400/25 bg-rose-500/10 px-2.5 py-2 text-[11px] text-rose-200">
        {errorMsg}
      </p>
    {/if}

    {#if uninstallBanner}
      <div class="rounded-lg border border-sky-400/25 bg-sky-500/10 px-3 py-2 text-[11px] text-sky-100">
        <p class="leading-snug">{uninstallBanner.message}</p>
        <div class="mt-2 flex items-center justify-between gap-2">
          <button
            type="button"
            onclick={() => uninstallBanner && handleScanLeftovers(uninstallBanner.app)}
            class="pressable rounded border border-sky-400/35 bg-sky-500/20 px-2 py-1 text-[10px] font-medium text-sky-200 hover:bg-sky-500/30"
          >
            Scan Leftovers
          </button>
          <button
            type="button"
            onclick={() => (uninstallBanner = null)}
            class="pressable text-[10px] text-slate-400 hover:text-slate-200"
          >
            Dismiss
          </button>
        </div>
      </div>
    {/if}

    {#if activeLeftoverApp}
      <section class="rounded-xl border border-white/[0.1] bg-[#0b0f17] p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <h3 class="truncate text-[12px] font-semibold text-slate-100">
              Leftovers · {activeLeftoverApp.name}
            </h3>
            <p class="text-[10px] text-slate-400">
              Select folders manually to remove residual files.
            </p>
          </div>
          <button
            type="button"
            onclick={closeLeftoverPanel}
            aria-label="Close leftovers panel"
            class="pressable shrink-0 rounded-md border border-white/[0.08] bg-[#131924] px-2 py-1 text-[10px] text-slate-300 hover:bg-[#1a2232]"
          >
            Close
          </button>
        </div>

        {#if leftoverCleanResult}
          <div class="mt-2 rounded-lg border border-emerald-400/25 bg-emerald-500/10 px-2.5 py-2 text-[11px] text-emerald-200">
            <span class="tabular-nums font-medium">
              Freed {formatBytes(leftoverCleanResult.freedBytes)}
            </span>
            <span class="tabular-nums text-emerald-300/90">
              · {leftoverCleanResult.deletedFiles} deleted · {leftoverCleanResult.skippedFiles} skipped
            </span>
          </div>
        {/if}

        {#if scanningLeftovers}
          <p class="py-4 text-center text-[11px] text-slate-400">Scanning leftover folders...</p>
        {:else if leftovers.length === 0}
          <p class="py-4 text-center text-[11px] text-slate-400">
            No matching leftover folders found.
          </p>
        {:else}
          <div class="mt-2.5 space-y-1.5">
            {#each leftovers as item}
              {@const checked = Boolean(selectedKeys[itemKey(item)])}
              <label
                class="flex cursor-pointer items-start gap-2 rounded-lg border px-2.5 py-2 {checked
                  ? 'border-sky-400/35 bg-[#162032]'
                  : 'border-white/[0.07] bg-[#131924] hover:border-white/[0.14]'}"
              >
                <input
                  type="checkbox"
                  {checked}
                  onchange={() => toggleLeftover(item)}
                  class="mt-0.5 h-3.5 w-3.5 shrink-0 accent-sky-400"
                />
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-1.5">
                      <span class="shrink-0 rounded bg-sky-500/15 px-1 py-0.5 text-[9px] font-medium text-sky-300">
                        {rootLabel(item.root)}
                      </span>
                      <span class="truncate text-[11px] font-medium text-slate-100">
                        {item.folderName}
                      </span>
                    </div>
                    <span class="tabular-nums shrink-0 text-[10px] font-medium text-slate-200">
                      {formatBytes(item.sizeBytes)}
                    </span>
                  </div>
                  <div class="mt-0.5 flex items-center justify-between gap-2">
                    <p class="min-w-0 truncate text-[10px] text-slate-500" title={item.fullPath}>
                      {item.fullPath}
                    </p>
                    <span class="tabular-nums shrink-0 text-[10px] text-slate-400">
                      {item.fileCount} {item.fileCount === 1 ? 'file' : 'files'}
                    </span>
                  </div>
                </div>
              </label>
            {/each}
          </div>

          <div class="mt-2.5 flex items-center justify-between gap-2">
            <span class="tabular-nums text-[10px] text-slate-400">
              {selectedCount} selected ({formatBytes(selectedBytes)})
            </span>
            <button
              type="button"
              disabled={selectedCount === 0 || cleaningLeftovers}
              onclick={handleDeleteLeftovers}
              class="pressable rounded-md border border-rose-400/35 bg-rose-500/15 px-2.5 py-1 text-[11px] font-medium text-rose-200 hover:bg-rose-500/25 disabled:opacity-40"
            >
              {cleaningLeftovers ? 'Deleting...' : 'Delete Selected Leftovers'}
            </button>
          </div>
        {/if}
      </section>
    {/if}

    {#if loading && apps.length === 0}
      <p class="py-8 text-center text-[12px] text-slate-400">Loading installed applications...</p>
    {:else if filteredApps.length === 0}
      <p class="py-8 text-center text-[12px] text-slate-400">
        {searchQuery.trim() ? 'No matching applications found.' : 'No installed applications detected.'}
      </p>
    {:else}
      {#each filteredApps as app (app.id)}
        <div class="flex items-center justify-between gap-2 rounded-lg border border-white/[0.07] bg-[#131924] px-3 py-2">
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-1.5">
              <span class="truncate text-[12px] font-medium text-slate-100" title={app.name}>
                {app.name}
              </span>
              {#if app.requiresAdmin}
                <span class="shrink-0 rounded bg-amber-500/15 px-1 text-[9px] text-amber-300">
                  Admin
                </span>
              {/if}
            </div>
            <p class="tabular-nums truncate text-[10px] text-slate-400">
              {#if app.publisher}{app.publisher}{:else}Unknown publisher{/if}{#if app.version} · v{app.version}{/if}{#if app.estimatedSizeBytes > 0} · {formatBytes(app.estimatedSizeBytes)}{/if}
            </p>
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <button
              type="button"
              disabled={launchingId === app.id}
              onclick={() => handleUninstall(app)}
              class="pressable rounded border border-rose-400/25 bg-rose-500/10 px-2 py-1 text-[10px] font-medium text-rose-300 hover:border-rose-400/40 hover:bg-rose-500/20 disabled:opacity-40"
            >
              {launchingId === app.id ? 'Launching...' : 'Uninstall'}
            </button>
            <button
              type="button"
              onclick={() => handleScanLeftovers(app)}
              class="pressable rounded border border-white/[0.1] bg-[#1a2232] px-2 py-1 text-[10px] font-medium text-slate-300 hover:bg-[#243045]"
            >
              Leftovers
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>
