import type {
  AppConfig,
  BoostResult,
  CleanResult,
  EcoModeResult,
  JunkCategory,
  JunkScanResult,
  ProcessInfo,
  StartupItem,
  SystemSnapshot,
  TerminateResult,
} from './types';

const GB = 1024 ** 3;
const MB = 1024 ** 2;

const PROTECTED_NAMES = new Set(['explorer.exe', 'dwm.exe', 'lsass.exe', 'csrss.exe']);

export function createMockBackend() {
  let config: AppConfig = {
    modules: {
      ramBoost: true,
      junkCleaner: true,
      startupManager: true,
      devCleaner: false,
      diskScanner: false,
      appUninstaller: false,
      miniWidget: false,
    },
    ram: {
      whitelist: ['code.exe', 'discord.exe', 'obs64.exe'],
      autoBoostEnabled: false,
      autoBoostThresholdPct: 85,
      pauseWhenFullscreen: true,
    },
    lazyWebviewUnloadSec: 15,
  };

  let usedBytes = Math.round(11.4 * GB);
  const totalBytes = 16 * GB;
  let cachedBytes = Math.round(2.4 * GB);

  let categories: JunkCategory[] = [
    {
      id: 'user_temp',
      name: 'User Temporary Files',
      group: 'windows',
      sizeBytes: 412 * MB,
      fileCount: 684,
      requiresAdmin: false,
      description: 'Temporary scratch files created by apps in %TEMP%',
    },
    {
      id: 'win_temp',
      name: 'Windows Temp',
      group: 'windows',
      sizeBytes: 128 * MB,
      fileCount: 92,
      requiresAdmin: true,
      description: 'System-wide temporary files in Windows\\Temp',
    },
    {
      id: 'thumbnails',
      name: 'Thumbnail & Icon Cache',
      group: 'windows',
      sizeBytes: 64 * MB,
      fileCount: 18,
      requiresAdmin: false,
      description: 'Explorer thumbcache_*.db and iconcache_*.db files',
    },
    {
      id: 'dx_shader',
      name: 'DirectX & GPU Shader Cache',
      group: 'windows',
      sizeBytes: 245 * MB,
      fileCount: 147,
      requiresAdmin: false,
      description: 'Compiled DirectX, NVIDIA, and AMD shader caches',
    },
    {
      id: 'crash_dumps',
      name: 'Crash Dumps & Error Reports',
      group: 'windows',
      sizeBytes: 38 * MB,
      fileCount: 6,
      requiresAdmin: false,
      description: 'Local app CrashDumps and Windows Error Reporting archives',
    },
    {
      id: 'recycle_bin',
      name: 'Recycle Bin',
      group: 'windows',
      sizeBytes: 518 * MB,
      fileCount: 24,
      requiresAdmin: false,
      description: 'Files waiting in the Windows Recycle Bin',
    },
    {
      id: 'chrome_cache',
      name: 'Google Chrome Cache',
      group: 'browser',
      sizeBytes: 682 * MB,
      fileCount: 2410,
      requiresAdmin: false,
      description: 'Cached web assets only (keeps cookies, passwords, history)',
    },
    {
      id: 'edge_cache',
      name: 'Microsoft Edge Cache',
      group: 'browser',
      sizeBytes: 194 * MB,
      fileCount: 830,
      requiresAdmin: false,
      description: 'Cached web assets only (keeps cookies, passwords, history)',
    },
    {
      id: 'brave_cache',
      name: 'Brave Browser Cache',
      group: 'browser',
      sizeBytes: 86 * MB,
      fileCount: 312,
      requiresAdmin: false,
      description: 'Cached web assets only (keeps cookies, passwords, history)',
    },
    {
      id: 'firefox_cache',
      name: 'Firefox Cache',
      group: 'browser',
      sizeBytes: 112 * MB,
      fileCount: 419,
      requiresAdmin: false,
      description: 'Firefox cache2 data only (keeps logins, bookmarks, history)',
    },
  ];

  let startupItems: StartupItem[] = [
    {
      id: 'hkcu_run::Discord',
      name: 'Discord',
      command: '"C:\\Users\\User\\AppData\\Local\\Discord\\Update.exe" --processStart Discord.exe',
      location: 'hkcu_run',
      enabled: true,
      requiresAdmin: false,
    },
    {
      id: 'hkcu_run::Steam',
      name: 'Steam Client Bootstrapper',
      command: '"C:\\Program Files (x86)\\Steam\\steam.exe" -silent',
      location: 'hkcu_run',
      enabled: false,
      requiresAdmin: false,
    },
    {
      id: 'hkcu_run::Spotify',
      name: 'Spotify',
      command: '"C:\\Users\\User\\AppData\\Roaming\\Spotify\\Spotify.exe" --minimized',
      location: 'hkcu_run',
      enabled: true,
      requiresAdmin: false,
    },
    {
      id: 'hklm_run::SecurityHealth',
      name: 'Windows Security notification icon',
      command: '%windir%\\system32\\SecurityHealthSystray.exe',
      location: 'hklm_run',
      enabled: true,
      requiresAdmin: true,
    },
  ];

  let processes: ProcessInfo[] = [
    { pid: 4120, name: 'chrome.exe', memoryBytes: 1840 * MB, isEcoMode: false, isProtected: false },
    { pid: 5216, name: 'Code.exe', memoryBytes: 1290 * MB, isEcoMode: false, isProtected: false },
    { pid: 3180, name: 'Discord.exe', memoryBytes: 512 * MB, isEcoMode: false, isProtected: false },
    { pid: 7812, name: 'Spotify.exe', memoryBytes: 348 * MB, isEcoMode: true, isProtected: false },
    { pid: 2210, name: 'msedgewebview2.exe', memoryBytes: 215 * MB, isEcoMode: false, isProtected: false },
    { pid: 1408, name: 'explorer.exe', memoryBytes: 184 * MB, isEcoMode: false, isProtected: true },
  ];

  return {
    async getConfig(): Promise<AppConfig> {
      return structuredClone(config);
    },

    async saveConfig(next: AppConfig): Promise<AppConfig> {
      const clamped: AppConfig = {
        modules: { ...next.modules },
        ram: {
          whitelist: Array.from(
            new Set(next.ram.whitelist.map((w) => w.trim().toLowerCase()).filter(Boolean)),
          ).slice(0, 100),
          autoBoostEnabled: next.ram.autoBoostEnabled,
          autoBoostThresholdPct: Math.min(95, Math.max(60, Math.round(next.ram.autoBoostThresholdPct))),
          pauseWhenFullscreen: next.ram.pauseWhenFullscreen,
        },
        lazyWebviewUnloadSec: Math.min(300, Math.max(0, Math.round(next.lazyWebviewUnloadSec))),
      };
      config = clamped;
      return structuredClone(config);
    },

    async getSystemSnapshot(): Promise<SystemSnapshot> {
      const jitter = Math.round((Math.random() - 0.5) * 35 * MB);
      usedBytes = Math.min(totalBytes - GB, Math.max(3 * GB, usedBytes + jitter));
      const availableBytes = totalBytes - usedBytes;
      return {
        memoryTotalBytes: totalBytes,
        memoryUsedBytes: usedBytes,
        memoryAvailableBytes: availableBytes,
        memoryCachedBytes: Math.min(cachedBytes, availableBytes),
        memoryUsagePct: Math.round((usedBytes / totalBytes) * 100),
        cpuUsagePct: Number((8 + Math.random() * 14).toFixed(1)),
        isElevated: false,
        isFullscreen: false,
      };
    },

    async boostRam(): Promise<BoostResult> {
      const beforeUsedBytes = usedBytes;
      const reclaim = Math.min(Math.round(1.6 * GB), Math.max(240 * MB, usedBytes - Math.round(4.5 * GB)));
      usedBytes = Math.max(Math.round(3.8 * GB), usedBytes - reclaim);
      cachedBytes = Math.max(Math.round(0.9 * GB), cachedBytes - Math.round(0.4 * GB));
      return {
        freedBytes: beforeUsedBytes - usedBytes,
        trimmedProcesses: 29,
        skippedProcesses: 14 + config.ram.whitelist.length,
        standbyPurged: false,
        beforeUsedBytes,
        afterUsedBytes: usedBytes,
        durationMs: 148,
      };
    },

    async scanJunk(): Promise<JunkScanResult> {
      const totalBytesOut = categories.reduce((acc, c) => acc + c.sizeBytes, 0);
      const totalFilesOut = categories.reduce((acc, c) => acc + c.fileCount, 0);
      return {
        categories: structuredClone(categories),
        totalBytes: totalBytesOut,
        totalFiles: totalFilesOut,
        scannedAtMs: Date.now(),
      };
    },

    async cleanJunk(categoryIds: string[]): Promise<CleanResult> {
      if (categoryIds.length === 0) {
        throw { code: 'INVALID_INPUT', message: 'Select at least one category to clean.' };
      }
      const allowed = new Set(categories.map((c) => c.id));
      for (const id of categoryIds) {
        if (!allowed.has(id)) {
          throw { code: 'INVALID_INPUT', message: `Unknown junk category ID: ${id}` };
        }
      }
      const selected = new Set(categoryIds);
      let freedBytes = 0;
      let deletedFiles = 0;
      const skippedFiles = 4;
      const requiresElevationIds: string[] = [];

      categories = categories.map((cat) => {
        if (!selected.has(cat.id)) return cat;
        if (cat.requiresAdmin) {
          requiresElevationIds.push(cat.id);
          return cat;
        }
        freedBytes += cat.sizeBytes;
        deletedFiles += cat.fileCount;
        return { ...cat, sizeBytes: 0, fileCount: 0 };
      });

      return {
        freedBytes,
        deletedFiles,
        skippedFiles,
        requiresElevationIds,
        durationMs: 215,
      };
    },

    async listStartupItems(): Promise<StartupItem[]> {
      return structuredClone(startupItems);
    },

    async toggleStartupItem(id: string, enabled: boolean): Promise<StartupItem> {
      const item = startupItems.find((s) => s.id === id);
      if (!item) {
        throw { code: 'INVALID_INPUT', message: `Unknown startup item: ${id}` };
      }
      if (item.requiresAdmin) {
        throw {
          code: 'ACCESS_DENIED',
          message: 'Administrator permission is required to modify system-wide startup entries.',
        };
      }
      item.enabled = enabled;
      return structuredClone(item);
    },

    async listTopProcesses(limit = 15): Promise<ProcessInfo[]> {
      return structuredClone(processes.slice(0, Math.min(50, Math.max(1, limit))));
    },

    async setProcessEcoMode(pid: number, enabled: boolean): Promise<EcoModeResult> {
      const proc = processes.find((p) => p.pid === pid);
      if (!proc || proc.isProtected || PROTECTED_NAMES.has(proc.name.toLowerCase())) {
        throw { code: 'PROTECTED_PROCESS', message: 'Cannot modify protected Windows process.' };
      }
      proc.isEcoMode = enabled;
      return { pid, isEcoMode: enabled };
    },

    async terminateProcess(pid: number): Promise<TerminateResult> {
      const proc = processes.find((p) => p.pid === pid);
      if (!proc || proc.isProtected || PROTECTED_NAMES.has(proc.name.toLowerCase())) {
        throw { code: 'PROTECTED_PROCESS', message: 'Refusing to terminate protected Windows process.' };
      }
      processes = processes.filter((p) => p.pid !== pid);
      return { pid, terminated: true };
    },

    async hideFlyoutWindow(): Promise<void> {
      // No-op in browser preview
    },
  };
}
