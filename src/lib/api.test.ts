import { describe, expect, it } from 'vitest';
import { createMockBackend } from './mock';
import { extractErrorMessage } from './api';

describe('mock backend contract parity', () => {
  it('clamps config bounds and deduplicates whitelist', async () => {
    const backend = createMockBackend();
    const cfg = await backend.getConfig();
    const saved = await backend.saveConfig({
      ...cfg,
      lazyWebviewUnloadSec: 999,
      ram: {
        ...cfg.ram,
        autoBoostThresholdPct: 10,
        whitelist: ['Code.exe', 'code.exe', '  OBS64.EXE  '],
      },
    });
    expect(saved.lazyWebviewUnloadSec).toBe(300);
    expect(saved.ram.autoBoostThresholdPct).toBe(60);
    expect(saved.ram.whitelist).toEqual(['code.exe', 'obs64.exe']);
  });

  it('rejects unknown junk categories and cleans valid ones', async () => {
    const backend = createMockBackend();
    await expect(backend.cleanJunk([])).rejects.toMatchObject({ code: 'INVALID_INPUT' });
    await expect(backend.cleanJunk(['../evil'])).rejects.toMatchObject({ code: 'INVALID_INPUT' });

    const before = await backend.scanJunk();
    expect(before.totalBytes).toBeGreaterThan(0);

    const res = await backend.cleanJunk(['user_temp', 'win_temp']);
    expect(res.freedBytes).toBeGreaterThan(0);
    expect(res.requiresElevationIds).toEqual(['win_temp']);
  });

  it('guards protected processes from eco mode or termination', async () => {
    const backend = createMockBackend();
    const procs = await backend.listTopProcesses();
    const explorer = procs.find((p) => p.name === 'explorer.exe');
    expect(explorer?.isProtected).toBe(true);

    await expect(backend.terminateProcess(explorer!.pid)).rejects.toMatchObject({
      code: 'PROTECTED_PROCESS',
    });
    await expect(backend.setProcessEcoMode(explorer!.pid, true)).rejects.toMatchObject({
      code: 'PROTECTED_PROCESS',
    });
  });

  it('extracts human-readable error messages safely', () => {
    expect(extractErrorMessage({ code: 'ACCESS_DENIED', message: 'Admin needed' })).toBe(
      'Admin needed',
    );
    expect(extractErrorMessage('plain error')).toBe('plain error');
    expect(extractErrorMessage(null)).toBe('Unexpected error occurred.');
  });

  it('sanitizes devCleaner config and supports dev cache + stale dir cleanup', async () => {
    const backend = createMockBackend();
    const cfg = await backend.getConfig();
    const saved = await backend.saveConfig({
      ...cfg,
      devCleaner: {
        projectRoots: ['D:\\Projects\\', 'd:\\projects', '\\\\evil\\share', '  '],
        staleDaysThreshold: 2,
      },
    });
    expect(saved.devCleaner.projectRoots).toEqual(['D:\\Projects']);
    expect(saved.devCleaner.staleDaysThreshold).toBe(7);

    const caches = await backend.scanDevCaches();
    expect(caches.categories.length).toBe(8);
    await expect(backend.cleanDevCaches(['unknown'])).rejects.toMatchObject({
      code: 'INVALID_INPUT',
    });
    const cleaned = await backend.cleanDevCaches(['npm_cache']);
    expect(cleaned.freedBytes).toBeGreaterThan(0);

    const stale = await backend.scanStaleDevDirs();
    expect(stale.items.length).toBeGreaterThan(0);
    const removed = await backend.cleanStaleDevDirs([stale.items[0].path]);
    expect(removed.freedBytes).toBe(stale.items[0].sizeBytes);
  });

  it('supports disk scan, uninstaller leftovers, and widget snapshot mocks', async () => {
    const backend = createMockBackend();
    const drives = await backend.listDrives();
    expect(drives.length).toBeGreaterThan(0);

    await expect(backend.startDiskScan('\\\\server\\share', 100)).rejects.toMatchObject({
      code: 'INVALID_INPUT',
    });
    const scan = await backend.startDiskScan('C:\\', 500);
    expect(scan.state).toBe('completed');
    expect(scan.topFolders.length).toBeGreaterThan(0);
    expect(scan.largeFiles.every((f) => f.sizeBytes >= 500 * 1024 * 1024)).toBe(true);

    const apps = await backend.listInstalledApps();
    expect(apps.length).toBeGreaterThan(0);
    const launch = await backend.launchUninstaller(apps[0].id);
    expect(launch.launched).toBe(true);

    const leftovers = await backend.scanAppLeftovers(apps[0].name, apps[0].publisher);
    expect(leftovers.length).toBeGreaterThan(0);
    const cleanRes = await backend.cleanAppLeftovers([
      { root: leftovers[0].root, folderName: leftovers[0].folderName },
    ]);
    expect(cleanRes.freedBytes).toBeGreaterThan(0);

    const widget = await backend.getWidgetSnapshot();
    expect(widget.memoryUsagePct).toBeGreaterThan(0);
    expect(widget.netDownBytesPerSec).toBeGreaterThanOrEqual(0);
  });

  it('supports Windows startup, elevated task, and admin relaunch mocks', async () => {
    const backend = createMockBackend();
    const initial = await backend.getAutostartStatus();
    expect(initial).toEqual({
      launchAtStartup: false,
      elevatedTaskEnabled: false,
      isElevated: false,
    });

    const withRun = await backend.setLaunchAtStartup(true);
    expect(withRun.launchAtStartup).toBe(true);

    // Enabling elevated task clears non-elevated HKCU Run entry to avoid duplicate launch.
    const withTask = await backend.setElevatedStartupTask(true);
    expect(withTask.elevatedTaskEnabled).toBe(true);
    expect(withTask.launchAtStartup).toBe(false);

    const relaunched = await backend.relaunchAsAdmin(false);
    expect(relaunched).toBe(true);
    const secondRelaunch = await backend.relaunchAsAdmin(false);
    expect(secondRelaunch).toBe(false);
  });
});
