import { invoke } from '@tauri-apps/api/core';
import { createMockBackend } from './mock';
import type {
  AppConfig,
  AppError,
  AutostartStatus,
  BoostResult,
  CleanResult,
  DevCacheScanResult,
  DiskScanStatus,
  DriveInfo,
  EcoModeResult,
  InstalledApp,
  JunkScanResult,
  LaunchUninstallResult,
  LeftoverItem,
  LeftoverTarget,
  ProcessInfo,
  StaleDevScanResult,
  StartupItem,
  SystemSnapshot,
  TerminateResult,
  WidgetSnapshot,
} from './types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function extractErrorMessage(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err && typeof err === 'object' && 'message' in err) {
    const maybe = err as Partial<AppError>;
    if (typeof maybe.message === 'string' && maybe.message.trim()) {
      return maybe.message;
    }
  }
  return 'Unexpected error occurred.';
}

const mock = createMockBackend();

export const api = {
  getConfig(): Promise<AppConfig> {
    return isTauriRuntime() ? invoke<AppConfig>('get_config') : mock.getConfig();
  },

  saveConfig(config: AppConfig): Promise<AppConfig> {
    return isTauriRuntime()
      ? invoke<AppConfig>('save_config', { config })
      : mock.saveConfig(config);
  },

  getSystemSnapshot(): Promise<SystemSnapshot> {
    return isTauriRuntime()
      ? invoke<SystemSnapshot>('get_system_snapshot')
      : mock.getSystemSnapshot();
  },

  boostRam(): Promise<BoostResult> {
    return isTauriRuntime() ? invoke<BoostResult>('boost_ram') : mock.boostRam();
  },

  scanJunk(): Promise<JunkScanResult> {
    return isTauriRuntime() ? invoke<JunkScanResult>('scan_junk') : mock.scanJunk();
  },

  cleanJunk(categoryIds: string[]): Promise<CleanResult> {
    return isTauriRuntime()
      ? invoke<CleanResult>('clean_junk', { categoryIds })
      : mock.cleanJunk(categoryIds);
  },

  listStartupItems(): Promise<StartupItem[]> {
    return isTauriRuntime()
      ? invoke<StartupItem[]>('list_startup_items')
      : mock.listStartupItems();
  },

  toggleStartupItem(id: string, enabled: boolean): Promise<StartupItem> {
    return isTauriRuntime()
      ? invoke<StartupItem>('toggle_startup_item', { id, enabled })
      : mock.toggleStartupItem(id, enabled);
  },

  listTopProcesses(limit = 15): Promise<ProcessInfo[]> {
    return isTauriRuntime()
      ? invoke<ProcessInfo[]>('list_top_processes', { limit })
      : mock.listTopProcesses(limit);
  },

  setProcessEcoMode(pid: number, enabled: boolean): Promise<EcoModeResult> {
    return isTauriRuntime()
      ? invoke<EcoModeResult>('set_process_eco_mode', { pid, enabled })
      : mock.setProcessEcoMode(pid, enabled);
  },

  terminateProcess(pid: number): Promise<TerminateResult> {
    return isTauriRuntime()
      ? invoke<TerminateResult>('terminate_process', { pid })
      : mock.terminateProcess(pid);
  },

  hideFlyoutWindow(): Promise<void> {
    return isTauriRuntime() ? invoke<void>('hide_flyout_window') : mock.hideFlyoutWindow();
  },

  openFlyoutWindow(): Promise<void> {
    return isTauriRuntime() ? invoke<void>('open_flyout_window') : mock.openFlyoutWindow();
  },

  scanDevCaches(): Promise<DevCacheScanResult> {
    return isTauriRuntime() ? invoke<DevCacheScanResult>('scan_dev_caches') : mock.scanDevCaches();
  },

  cleanDevCaches(categoryIds: string[]): Promise<CleanResult> {
    return isTauriRuntime()
      ? invoke<CleanResult>('clean_dev_caches', { categoryIds })
      : mock.cleanDevCaches(categoryIds);
  },

  scanStaleDevDirs(): Promise<StaleDevScanResult> {
    return isTauriRuntime()
      ? invoke<StaleDevScanResult>('scan_stale_dev_dirs')
      : mock.scanStaleDevDirs();
  },

  cleanStaleDevDirs(paths: string[]): Promise<CleanResult> {
    return isTauriRuntime()
      ? invoke<CleanResult>('clean_stale_dev_dirs', { paths })
      : mock.cleanStaleDevDirs(paths);
  },

  listDrives(): Promise<DriveInfo[]> {
    return isTauriRuntime() ? invoke<DriveInfo[]>('list_drives') : mock.listDrives();
  },

  startDiskScan(rootPath: string, minLargeFileMb?: number): Promise<DiskScanStatus> {
    return isTauriRuntime()
      ? invoke<DiskScanStatus>('start_disk_scan', { rootPath, minLargeFileMb })
      : mock.startDiskScan(rootPath, minLargeFileMb);
  },

  getDiskScanStatus(): Promise<DiskScanStatus> {
    return isTauriRuntime()
      ? invoke<DiskScanStatus>('get_disk_scan_status')
      : mock.getDiskScanStatus();
  },

  cancelDiskScan(): Promise<DiskScanStatus> {
    return isTauriRuntime()
      ? invoke<DiskScanStatus>('cancel_disk_scan')
      : mock.cancelDiskScan();
  },

  revealInExplorer(path: string): Promise<void> {
    return isTauriRuntime()
      ? invoke<void>('reveal_in_explorer', { path })
      : mock.revealInExplorer(path);
  },

  listInstalledApps(): Promise<InstalledApp[]> {
    return isTauriRuntime()
      ? invoke<InstalledApp[]>('list_installed_apps')
      : mock.listInstalledApps();
  },

  launchUninstaller(appId: string): Promise<LaunchUninstallResult> {
    return isTauriRuntime()
      ? invoke<LaunchUninstallResult>('launch_uninstaller', { appId })
      : mock.launchUninstaller(appId);
  },

  scanAppLeftovers(appName: string, publisher?: string | null): Promise<LeftoverItem[]> {
    return isTauriRuntime()
      ? invoke<LeftoverItem[]>('scan_app_leftovers', { appName, publisher: publisher ?? null })
      : mock.scanAppLeftovers(appName, publisher);
  },

  cleanAppLeftovers(targets: LeftoverTarget[]): Promise<CleanResult> {
    return isTauriRuntime()
      ? invoke<CleanResult>('clean_app_leftovers', { targets })
      : mock.cleanAppLeftovers(targets);
  },

  getWidgetSnapshot(): Promise<WidgetSnapshot> {
    return isTauriRuntime()
      ? invoke<WidgetSnapshot>('get_widget_snapshot')
      : mock.getWidgetSnapshot();
  },

  getAutostartStatus(): Promise<AutostartStatus> {
    return isTauriRuntime()
      ? invoke<AutostartStatus>('get_autostart_status')
      : mock.getAutostartStatus();
  },

  setLaunchAtStartup(enabled: boolean): Promise<AutostartStatus> {
    return isTauriRuntime()
      ? invoke<AutostartStatus>('set_launch_at_startup', { enabled })
      : mock.setLaunchAtStartup(enabled);
  },

  setElevatedStartupTask(enabled: boolean): Promise<AutostartStatus> {
    return isTauriRuntime()
      ? invoke<AutostartStatus>('set_elevated_startup_task', { enabled })
      : mock.setElevatedStartupTask(enabled);
  },

  relaunchAsAdmin(minimized = false): Promise<boolean> {
    return isTauriRuntime()
      ? invoke<boolean>('relaunch_as_admin', { minimized })
      : mock.relaunchAsAdmin(minimized);
  },
};
