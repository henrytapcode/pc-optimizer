import type {
  AppConfig,
  AutostartStatus,
  BoostResult,
  CleanResult,
  DevCacheCategory,
  DevCacheScanResult,
  DiskScanStatus,
  DriveInfo,
  EcoModeResult,
  InstalledApp,
  JunkCategory,
  JunkScanResult,
  LaunchUninstallResult,
  LeftoverItem,
  LeftoverTarget,
  ProcessInfo,
  StaleDevDir,
  StaleDevScanResult,
  StartupItem,
  SystemSnapshot,
  TerminateResult,
  WidgetSnapshot,
} from './types';

const GB = 1024 ** 3;
const MB = 1024 ** 2;
const KB = 1024;

const PROTECTED_NAMES = new Set(['explorer.exe', 'dwm.exe', 'lsass.exe', 'csrss.exe']);

export function createMockBackend() {
  let autostartStatus: AutostartStatus = {
    launchAtStartup: false,
    elevatedTaskEnabled: false,
    isElevated: false,
  };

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
    devCleaner: {
      projectRoots: ['D:\\Projects'],
      staleDaysThreshold: 30,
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

  let devCaches: DevCacheCategory[] = [
    {
      id: 'npm_cache',
      name: 'npm Cache',
      pathHint: '%LocalAppData%\\npm-cache',
      sizeBytes: 640 * MB,
      fileCount: 4120,
      description: 'Cached npm registry tarballs and metadata',
    },
    {
      id: 'pnpm_store',
      name: 'pnpm Store',
      pathHint: '%LocalAppData%\\pnpm\\store',
      sizeBytes: 1420 * MB,
      fileCount: 18400,
      description: 'Content-addressable pnpm package store',
    },
    {
      id: 'yarn_cache',
      name: 'Yarn Cache',
      pathHint: '%LocalAppData%\\Yarn\\Cache',
      sizeBytes: 185 * MB,
      fileCount: 920,
      description: 'Cached Yarn v1/Berry package archives',
    },
    {
      id: 'pip_cache',
      name: 'Python pip Cache',
      pathHint: '%LocalAppData%\\pip\\cache',
      sizeBytes: 312 * MB,
      fileCount: 480,
      description: 'Downloaded Python wheels and HTTP cache',
    },
    {
      id: 'uv_cache',
      name: 'Python uv Cache',
      pathHint: '%LocalAppData%\\uv\\cache',
      sizeBytes: 210 * MB,
      fileCount: 640,
      description: 'uv package resolver and wheel cache',
    },
    {
      id: 'cargo_cache',
      name: 'Cargo Registry Cache',
      pathHint: '%USERPROFILE%\\.cargo\\registry',
      sizeBytes: 890 * MB,
      fileCount: 9240,
      description: 'Crate .crate tarballs & unpacked sources (keeps .cargo/bin)',
    },
    {
      id: 'nuget_cache',
      name: 'NuGet Global Packages',
      pathHint: '%USERPROFILE%\\.nuget\\packages',
      sizeBytes: 420 * MB,
      fileCount: 3150,
      description: '.NET NuGet packages (re-downloads on next restore)',
    },
    {
      id: 'gradle_caches',
      name: 'Gradle Build Caches',
      pathHint: '%USERPROFILE%\\.gradle\\caches',
      sizeBytes: 530 * MB,
      fileCount: 2740,
      description: 'Gradle build-cache & transforms caches',
    },
  ];

  let staleDevDirs: StaleDevDir[] = [
    {
      path: 'D:\\Projects\\old-dashboard\\node_modules',
      projectName: 'old-dashboard',
      kind: 'nodeModules',
      sizeBytes: 486 * MB,
      fileCount: 24310,
      ageDays: 64,
    },
    {
      path: 'D:\\Projects\\rust-cli-proto\\target',
      projectName: 'rust-cli-proto',
      kind: 'target',
      sizeBytes: 1320 * MB,
      fileCount: 6180,
      ageDays: 47,
    },
    {
      path: 'D:\\Projects\\landing-v1\\node_modules',
      projectName: 'landing-v1',
      kind: 'nodeModules',
      sizeBytes: 295 * MB,
      fileCount: 15800,
      ageDays: 92,
    },
  ];

  const drives: DriveInfo[] = [
    {
      rootPath: 'C:\\',
      label: 'System (NTFS)',
      totalBytes: 512 * GB,
      freeBytes: 148 * GB,
      usedBytes: 364 * GB,
    },
    {
      rootPath: 'D:\\',
      label: 'Data',
      totalBytes: 1024 * GB,
      freeBytes: 412 * GB,
      usedBytes: 612 * GB,
    },
  ];

  let diskScanSeq = 0;
  let diskScanStatus: DiskScanStatus = {
    scanId: 0,
    state: 'idle',
    rootPath: '',
    minLargeFileMb: 100,
    scannedBytes: 0,
    scannedFiles: 0,
    scannedDirs: 0,
    skippedEntries: 0,
    truncated: false,
    elapsedMs: 0,
    error: null,
    topFolders: [],
    largeFiles: [],
  };

  let installedApps: InstalledApp[] = [
    {
      id: 'hkcu::Discord',
      name: 'Discord',
      publisher: 'Discord Inc.',
      version: '1.0.9165',
      estimatedSizeBytes: 342 * MB,
      installLocation: 'C:\\Users\\User\\AppData\\Local\\Discord',
      installDate: '20260912',
      requiresAdmin: false,
    },
    {
      id: 'hklm64::VLC media player',
      name: 'VLC media player',
      publisher: 'VideoLAN',
      version: '3.0.21',
      estimatedSizeBytes: 164 * MB,
      installLocation: 'C:\\Program Files\\VideoLAN\\VLC',
      installDate: '20260704',
      requiresAdmin: true,
    },
    {
      id: 'hklm32::Steam',
      name: 'Steam',
      publisher: 'Valve Corporation',
      version: '2.10.91.91',
      estimatedSizeBytes: 612 * MB,
      installLocation: 'C:\\Program Files (x86)\\Steam',
      installDate: '20260322',
      requiresAdmin: true,
    },
    {
      id: 'hkcu::Notion',
      name: 'Notion 3.16.0',
      publisher: 'Notion Labs, Inc',
      version: '3.16.0',
      estimatedSizeBytes: 288 * MB,
      installLocation: 'C:\\Users\\User\\AppData\\Local\\Programs\\Notion',
      installDate: '20261018',
      requiresAdmin: false,
    },
  ];

  let leftoverStore: LeftoverItem[] = [
    {
      root: 'roamingAppData',
      folderName: 'discord',
      fullPath: 'C:\\Users\\User\\AppData\\Roaming\\discord',
      sizeBytes: 184 * MB,
      fileCount: 912,
    },
    {
      root: 'localAppData',
      folderName: 'Discord',
      fullPath: 'C:\\Users\\User\\AppData\\Local\\Discord',
      sizeBytes: 226 * MB,
      fileCount: 1410,
    },
    {
      root: 'roamingAppData',
      folderName: 'vlc',
      fullPath: 'C:\\Users\\User\\AppData\\Roaming\\vlc',
      sizeBytes: 14 * MB,
      fileCount: 28,
    },
    {
      root: 'roamingAppData',
      folderName: 'Notion',
      fullPath: 'C:\\Users\\User\\AppData\\Roaming\\Notion',
      sizeBytes: 142 * MB,
      fileCount: 680,
    },
  ];

  return {
    async getConfig(): Promise<AppConfig> {
      return structuredClone(config);
    },

    async saveConfig(next: AppConfig): Promise<AppConfig> {
      const seenRoots = new Set<string>();
      const cleanRoots: string[] = [];
      for (const raw of next.devCleaner?.projectRoots ?? []) {
        const trimmed = raw.trim().replace(/[\\/]+$/, '');
        if (!trimmed || trimmed.length > 260 || trimmed.startsWith('\\\\') || trimmed.startsWith('//')) {
          continue;
        }
        const key = trimmed.toLowerCase();
        if (!seenRoots.has(key)) {
          seenRoots.add(key);
          cleanRoots.push(trimmed);
          if (cleanRoots.length >= 20) break;
        }
      }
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
        devCleaner: {
          projectRoots: cleanRoots,
          staleDaysThreshold: Math.min(
            365,
            Math.max(7, Math.round(next.devCleaner?.staleDaysThreshold ?? 30)),
          ),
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

    async openFlyoutWindow(): Promise<void> {
      // No-op in browser preview
    },

    async scanDevCaches(): Promise<DevCacheScanResult> {
      const totalBytesOut = devCaches.reduce((acc, c) => acc + c.sizeBytes, 0);
      const totalFilesOut = devCaches.reduce((acc, c) => acc + c.fileCount, 0);
      return {
        categories: structuredClone(devCaches),
        totalBytes: totalBytesOut,
        totalFiles: totalFilesOut,
        scannedAtMs: Date.now(),
      };
    },

    async cleanDevCaches(categoryIds: string[]): Promise<CleanResult> {
      if (categoryIds.length === 0) {
        throw { code: 'INVALID_INPUT', message: 'Select at least one dev cache to clean.' };
      }
      const allowed = new Set(devCaches.map((c) => c.id));
      for (const id of categoryIds) {
        if (!allowed.has(id)) {
          throw { code: 'INVALID_INPUT', message: `Unknown dev cache ID: ${id}` };
        }
      }
      const selected = new Set(categoryIds);
      let freedBytes = 0;
      let deletedFiles = 0;
      devCaches = devCaches.map((c) => {
        if (!selected.has(c.id)) return c;
        freedBytes += c.sizeBytes;
        deletedFiles += c.fileCount;
        return { ...c, sizeBytes: 0, fileCount: 0 };
      });
      return {
        freedBytes,
        deletedFiles,
        skippedFiles: 0,
        requiresElevationIds: [],
        durationMs: 280,
      };
    },

    async scanStaleDevDirs(): Promise<StaleDevScanResult> {
      const roots = config.devCleaner.projectRoots;
      const threshold = config.devCleaner.staleDaysThreshold;
      const matched =
        roots.length === 0
          ? []
          : staleDevDirs.filter((item) => item.ageDays >= threshold);
      const totalBytesOut = matched.reduce((acc, item) => acc + item.sizeBytes, 0);
      return {
        items: structuredClone(matched),
        totalBytes: totalBytesOut,
        rootsScanned: roots.length,
        skippedRoots: [],
        scannedAtMs: Date.now(),
      };
    },

    async cleanStaleDevDirs(paths: string[]): Promise<CleanResult> {
      if (paths.length === 0) {
        throw { code: 'INVALID_INPUT', message: 'Select at least one stale folder to remove.' };
      }
      const targetSet = new Set(paths);
      let freedBytes = 0;
      let deletedFiles = 0;
      const remaining: StaleDevDir[] = [];
      for (const item of staleDevDirs) {
        if (targetSet.has(item.path)) {
          freedBytes += item.sizeBytes;
          deletedFiles += item.fileCount;
        } else {
          remaining.push(item);
        }
      }
      staleDevDirs = remaining;
      return {
        freedBytes,
        deletedFiles,
        skippedFiles: 0,
        requiresElevationIds: [],
        durationMs: 420,
      };
    },

    async listDrives(): Promise<DriveInfo[]> {
      return structuredClone(drives);
    },

    async startDiskScan(rootPath: string, minLargeFileMb = 100): Promise<DiskScanStatus> {
      const trimmed = rootPath.trim();
      if (!trimmed || trimmed.startsWith('\\\\') || trimmed.includes('..')) {
        throw { code: 'INVALID_INPUT', message: 'Invalid scan root path.' };
      }
      const clampedMb = Math.min(10_000, Math.max(50, Math.round(minLargeFileMb)));
      diskScanSeq += 1;
      const base = trimmed.endsWith('\\') ? trimmed : `${trimmed}\\`;
      const topFolders = [
        { path: `${base}Users`, name: 'Users', sizeBytes: 142 * GB, fileCount: 184200, pctOfScanned: 52.6 },
        { path: `${base}Program Files`, name: 'Program Files', sizeBytes: 64 * GB, fileCount: 92400, pctOfScanned: 23.7 },
        { path: `${base}Games`, name: 'Games', sizeBytes: 42 * GB, fileCount: 38100, pctOfScanned: 15.6 },
        { path: `${base}Dev`, name: 'Dev', sizeBytes: 22 * GB, fileCount: 112400, pctOfScanned: 8.1 },
      ];
      const allLarge = [
        { path: `${base}Users\\User\\Videos\\capture_4k.mkv`, name: 'capture_4k.mkv', sizeBytes: Math.round(4.6 * GB), modifiedMs: Date.now() - 86400_000 * 5 },
        { path: `${base}Users\\User\\Downloads\\Win11_24H2.iso`, name: 'Win11_24H2.iso', sizeBytes: Math.round(5.4 * GB), modifiedMs: Date.now() - 86400_000 * 14 },
        { path: `${base}Dev\\docker_desktop_data.vhdx`, name: 'docker_desktop_data.vhdx', sizeBytes: Math.round(8.2 * GB), modifiedMs: Date.now() - 86400_000 * 2 },
        { path: `${base}Games\\CyberArchive\\pakchunk0.pak`, name: 'pakchunk0.pak', sizeBytes: 620 * MB, modifiedMs: Date.now() - 86400_000 * 32 },
      ];
      const largeFiles = allLarge
        .filter((f) => f.sizeBytes >= clampedMb * MB)
        .sort((a, b) => b.sizeBytes - a.sizeBytes);

      diskScanStatus = {
        scanId: diskScanSeq,
        state: 'completed',
        rootPath: trimmed,
        minLargeFileMb: clampedMb,
        scannedBytes: 270 * GB,
        scannedFiles: 427100,
        scannedDirs: 41280,
        skippedEntries: 18,
        truncated: false,
        elapsedMs: 640,
        error: null,
        topFolders,
        largeFiles,
      };
      return structuredClone(diskScanStatus);
    },

    async getDiskScanStatus(): Promise<DiskScanStatus> {
      return structuredClone(diskScanStatus);
    },

    async cancelDiskScan(): Promise<DiskScanStatus> {
      if (diskScanStatus.state === 'scanning') {
        diskScanStatus = { ...diskScanStatus, state: 'cancelled' };
      }
      return structuredClone(diskScanStatus);
    },

    async revealInExplorer(path: string): Promise<void> {
      if (!path.trim() || path.startsWith('\\\\') || path.includes('"')) {
        throw { code: 'INVALID_INPUT', message: 'Invalid path for Explorer.' };
      }
    },

    async listInstalledApps(): Promise<InstalledApp[]> {
      return structuredClone(installedApps);
    },

    async launchUninstaller(appId: string): Promise<LaunchUninstallResult> {
      const app = installedApps.find((a) => a.id === appId);
      if (!app) {
        throw { code: 'INVALID_INPUT', message: `Unknown application ID: ${appId}` };
      }
      return {
        id: app.id,
        launched: true,
        usedElevation: app.requiresAdmin,
      };
    },

    async scanAppLeftovers(appName: string, publisher?: string | null): Promise<LeftoverItem[]> {
      const needle = appName.trim().toLowerCase();
      if (needle.length < 2) {
        throw { code: 'INVALID_INPUT', message: 'Application name is too short.' };
      }
      const pubNeedle = (publisher ?? '').trim().toLowerCase();
      return structuredClone(
        leftoverStore.filter((item) => {
          const folder = item.folderName.toLowerCase();
          return (
            needle.includes(folder) ||
            folder.includes(needle.split(' ')[0] ?? '') ||
            (pubNeedle.length >= 4 && pubNeedle.includes(folder))
          );
        }),
      );
    },

    async cleanAppLeftovers(targets: LeftoverTarget[]): Promise<CleanResult> {
      if (targets.length === 0) {
        throw { code: 'INVALID_INPUT', message: 'Select at least one leftover folder to clean.' };
      }
      const keySet = new Set(targets.map((t) => `${t.root}::${t.folderName.toLowerCase()}`));
      let freedBytes = 0;
      let deletedFiles = 0;
      const remaining: LeftoverItem[] = [];
      for (const item of leftoverStore) {
        if (keySet.has(`${item.root}::${item.folderName.toLowerCase()}`)) {
          freedBytes += item.sizeBytes;
          deletedFiles += item.fileCount;
        } else {
          remaining.push(item);
        }
      }
      leftoverStore = remaining;
      return {
        freedBytes,
        deletedFiles,
        skippedFiles: 0,
        requiresElevationIds: [],
        durationMs: 190,
      };
    },

    async getWidgetSnapshot(): Promise<WidgetSnapshot> {
      const snap = await this.getSystemSnapshot();
      return {
        memoryUsagePct: snap.memoryUsagePct,
        cpuUsagePct: snap.cpuUsagePct,
        netDownBytesPerSec: Math.round((420 + Math.random() * 1600) * KB),
        netUpBytesPerSec: Math.round((45 + Math.random() * 240) * KB),
        isFullscreen: false,
      };
    },

    async getAutostartStatus(): Promise<AutostartStatus> {
      return { ...autostartStatus };
    },

    async setLaunchAtStartup(enabled: boolean): Promise<AutostartStatus> {
      autostartStatus = { ...autostartStatus, launchAtStartup: enabled };
      return { ...autostartStatus };
    },

    async setElevatedStartupTask(enabled: boolean): Promise<AutostartStatus> {
      autostartStatus = {
        ...autostartStatus,
        elevatedTaskEnabled: enabled,
        launchAtStartup: enabled ? false : autostartStatus.launchAtStartup,
      };
      return { ...autostartStatus };
    },

    async relaunchAsAdmin(_minimized = false): Promise<boolean> {
      if (autostartStatus.isElevated) return false;
      autostartStatus = { ...autostartStatus, isElevated: true };
      return true;
    },
  };
}
