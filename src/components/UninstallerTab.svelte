<script lang="ts">
  import { onMount } from 'svelte';
  import { api, extractErrorMessage } from '../lib/api';
  import { formatBytes } from '../lib/format';
  import type {
    CleanResult,
    InstalledApp,
    LeftoverItem,
    LeftoverRoot,
    LeftoverTarget,
  } from '../lib/types';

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
  <div
    class="flex shrink-0 items-center gap-2 px-3.5 py-2.5"
    style="border-bottom: 1px solid var(--win-stroke);"
  >
    <div class="min-w-0 flex-1">
      <input
        type="text"
        bind:value={searchQuery}
        placeholder="Search apps or publishers..."
        aria-label="Search installed apps"
        class="win-input w-full px-2.5 py-1.5 text-[11px]"
      />
    </div>

    <span
      class="tabular-nums shrink-0 text-[11px]"
      style="color: var(--win-text-tertiary);"
    >
      {filteredApps.length}
    </span>

    <button
      type="button"
      disabled={loading}
      onclick={loadApps}
      class="win-btn shrink-0 px-2.5 py-1.5 text-[11px]"
    >
      Refresh
    </button>
  </div>

  <div class="thin-scroll flex-1 space-y-3 overflow-y-auto p-3.5">
    {#if errorMsg}
      <p class="win-infobar-danger px-3 py-2 text-[11px]">
        {errorMsg}
      </p>
    {/if}

    {#if uninstallBanner}
      <div class="win-infobar-info px-3 py-2.5 text-[11px]">
        <p class="leading-snug">{uninstallBanner.message}</p>
        <div class="mt-2 flex items-center justify-between gap-2">
          <button
            type="button"
            onclick={() => uninstallBanner && handleScanLeftovers(uninstallBanner.app)}
            class="win-btn-primary px-2.5 py-1 text-[11px]"
          >
            Scan leftovers
          </button>
          <button
            type="button"
            onclick={() => (uninstallBanner = null)}
            class="win-btn-subtle px-2 py-1 text-[11px]"
          >
            Dismiss
          </button>
        </div>
      </div>
    {/if}

    {#if activeLeftoverApp}
      <section class="win-card p-3">
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <h3 class="truncate text-[12px] font-semibold" style="color: var(--win-text);">
              Leftovers · {activeLeftoverApp.name}
            </h3>
            <p class="text-[11px]" style="color: var(--win-text-secondary);">
              Select folders manually to remove residual files.
            </p>
          </div>
          <button
            type="button"
            onclick={closeLeftoverPanel}
            aria-label="Close leftovers panel"
            class="win-btn shrink-0 px-2 py-1 text-[11px]"
          >
            Close
          </button>
        </div>

        {#if leftoverCleanResult}
          <div class="win-infobar-success mt-2 px-2.5 py-1.5 text-[11px]">
            <span class="tabular-nums font-semibold">
              Freed {formatBytes(leftoverCleanResult.freedBytes)}
            </span>
            <span class="tabular-nums opacity-90">
              · {leftoverCleanResult.deletedFiles} deleted · {leftoverCleanResult.skippedFiles} skipped
            </span>
          </div>
        {/if}

        {#if scanningLeftovers}
          <p class="py-4 text-center text-[11px]" style="color: var(--win-text-secondary);">
            Scanning leftover folders...
          </p>
        {:else if leftovers.length === 0}
          <p class="py-4 text-center text-[11px]" style="color: var(--win-text-secondary);">
            No matching leftover folders found.
          </p>
        {:else}
          <div class="win-list mt-2.5">
            {#each leftovers as item}
              {@const checked = Boolean(selectedKeys[itemKey(item)])}
              <label
                class="win-row win-row-interactive flex cursor-pointer items-start gap-2.5 px-2.5 py-2"
                style={checked ? 'background: var(--win-selected);' : undefined}
              >
                <input
                  type="checkbox"
                  {checked}
                  onchange={() => toggleLeftover(item)}
                  class="win-checkbox mt-0.5 shrink-0"
                />
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex min-w-0 items-center gap-1.5">
                      <span
                        class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                        style="background: var(--win-accent-tint); color: var(--win-accent-soft);"
                      >
                        {rootLabel(item.root)}
                      </span>
                      <span class="truncate text-[11px] font-medium" style="color: var(--win-text);">
                        {item.folderName}
                      </span>
                    </div>
                    <span class="tabular-nums shrink-0 text-[11px] font-semibold" style="color: var(--win-text);">
                      {formatBytes(item.sizeBytes)}
                    </span>
                  </div>
                  <div class="mt-0.5 flex items-center justify-between gap-2">
                    <p class="min-w-0 truncate font-mono text-[10px]" style="color: var(--win-text-tertiary);" title={item.fullPath}>
                      {item.fullPath}
                    </p>
                    <span class="tabular-nums shrink-0 text-[10px]" style="color: var(--win-text-tertiary);">
                      {item.fileCount} {item.fileCount === 1 ? 'file' : 'files'}
                    </span>
                  </div>
                </div>
              </label>
            {/each}
          </div>

          <div class="mt-2.5 flex items-center justify-between gap-2">
            <span class="tabular-nums text-[11px]" style="color: var(--win-text-secondary);">
              {selectedCount} selected ({formatBytes(selectedBytes)})
            </span>
            <button
              type="button"
              disabled={selectedCount === 0 || cleaningLeftovers}
              onclick={handleDeleteLeftovers}
              class="win-btn-danger px-2.5 py-1 text-[11px]"
            >
              {cleaningLeftovers ? 'Deleting...' : 'Delete selected'}
            </button>
          </div>
        {/if}
      </section>
    {/if}

    {#if loading && apps.length === 0}
      <p class="py-8 text-center text-[12px]" style="color: var(--win-text-secondary);">
        Loading installed applications...
      </p>
    {:else if filteredApps.length === 0}
      <div class="win-card px-4 py-8 text-center text-[12px]" style="color: var(--win-text-secondary);">
        {searchQuery.trim() ? 'No matching applications found.' : 'No installed applications detected.'}
      </div>
    {:else}
      <div class="win-list">
        {#each filteredApps as app (app.id)}
          <div class="win-row flex items-center justify-between gap-2 px-3 py-2.5">
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-[12px] font-medium" style="color: var(--win-text);" title={app.name}>
                  {app.name}
                </span>
                {#if app.requiresAdmin}
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
                    style="background: var(--win-caution-bg); color: var(--win-caution-text);"
                  >
                    Admin
                  </span>
                {/if}
              </div>
              <p class="tabular-nums truncate text-[11px]" style="color: var(--win-text-tertiary);">
                {[
                  app.estimatedSizeBytes > 0 ? formatBytes(app.estimatedSizeBytes) : '',
                  app.publisher || 'Unknown publisher',
                  app.version ? `v${app.version}` : '',
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </p>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                disabled={launchingId === app.id}
                onclick={() => handleUninstall(app)}
                class="win-btn px-2 py-1 text-[11px]"
                style="color: var(--win-danger-text);"
              >
                {launchingId === app.id ? 'Launching...' : 'Uninstall'}
              </button>
              <button
                type="button"
                onclick={() => handleScanLeftovers(app)}
                class="win-btn px-2 py-1 text-[11px]"
              >
                Leftovers
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
