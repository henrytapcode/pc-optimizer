export interface AppError {
  code: string;
  message: string;
}

export interface ModuleToggles {
  ramBoost: boolean;
  junkCleaner: boolean;
  startupManager: boolean;
  devCleaner: boolean;
  diskScanner: boolean;
  appUninstaller: boolean;
  miniWidget: boolean;
}

export interface RamConfig {
  whitelist: string[];
  autoBoostEnabled: boolean;
  autoBoostThresholdPct: number;
  pauseWhenFullscreen: boolean;
}

export interface AppConfig {
  modules: ModuleToggles;
  ram: RamConfig;
  lazyWebviewUnloadSec: number;
}

export interface SystemSnapshot {
  memoryTotalBytes: number;
  memoryUsedBytes: number;
  memoryAvailableBytes: number;
  memoryCachedBytes: number;
  memoryUsagePct: number;
  cpuUsagePct: number;
  isElevated: boolean;
  isFullscreen: boolean;
}

export interface BoostResult {
  freedBytes: number;
  trimmedProcesses: number;
  skippedProcesses: number;
  standbyPurged: boolean;
  beforeUsedBytes: number;
  afterUsedBytes: number;
  durationMs: number;
}

export type JunkGroup = 'windows' | 'browser';

export interface JunkCategory {
  id: string;
  name: string;
  group: JunkGroup;
  sizeBytes: number;
  fileCount: number;
  requiresAdmin: boolean;
  description: string;
}

export interface JunkScanResult {
  categories: JunkCategory[];
  totalBytes: number;
  totalFiles: number;
  scannedAtMs: number;
}

export interface CleanResult {
  freedBytes: number;
  deletedFiles: number;
  skippedFiles: number;
  requiresElevationIds: string[];
  durationMs: number;
}

export type StartupLocation = 'hkcu_run' | 'hklm_run' | 'startup_folder';

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  location: StartupLocation;
  enabled: boolean;
  requiresAdmin: boolean;
}

export interface ProcessInfo {
  pid: number;
  name: string;
  memoryBytes: number;
  isEcoMode: boolean;
  isProtected: boolean;
}

export interface EcoModeResult {
  pid: number;
  isEcoMode: boolean;
}

export interface TerminateResult {
  pid: number;
  terminated: boolean;
}

export type TabId = 'ram' | 'cleaner' | 'startup' | 'settings';
