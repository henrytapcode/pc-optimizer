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

export interface DevCleanerConfig {
  projectRoots: string[];
  staleDaysThreshold: number;
}

export interface AppConfig {
  modules: ModuleToggles;
  ram: RamConfig;
  devCleaner: DevCleanerConfig;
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

// --- Wave 2 DTOs ---

export interface DevCacheCategory {
  id: string;
  name: string;
  pathHint: string;
  sizeBytes: number;
  fileCount: number;
  description: string;
}

export interface DevCacheScanResult {
  categories: DevCacheCategory[];
  totalBytes: number;
  totalFiles: number;
  scannedAtMs: number;
}

export type DevArtifactKind = 'nodeModules' | 'target';

export interface StaleDevDir {
  path: string;
  projectName: string;
  kind: DevArtifactKind;
  sizeBytes: number;
  fileCount: number;
  ageDays: number;
}

export interface StaleDevScanResult {
  items: StaleDevDir[];
  totalBytes: number;
  rootsScanned: number;
  skippedRoots: string[];
  scannedAtMs: number;
}

export interface DriveInfo {
  rootPath: string;
  label: string;
  totalBytes: number;
  freeBytes: number;
  usedBytes: number;
}

export type DiskScanState = 'idle' | 'scanning' | 'completed' | 'cancelled' | 'failed';

export interface DiskFolderEntry {
  path: string;
  name: string;
  sizeBytes: number;
  fileCount: number;
  pctOfScanned: number;
}

export interface DiskFileEntry {
  path: string;
  name: string;
  sizeBytes: number;
  modifiedMs: number;
}

export interface DiskScanStatus {
  scanId: number;
  state: DiskScanState;
  rootPath: string;
  minLargeFileMb: number;
  scannedBytes: number;
  scannedFiles: number;
  scannedDirs: number;
  skippedEntries: number;
  truncated: boolean;
  elapsedMs: number;
  error: string | null;
  topFolders: DiskFolderEntry[];
  largeFiles: DiskFileEntry[];
}

export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  estimatedSizeBytes: number;
  installLocation: string;
  installDate: string;
  requiresAdmin: boolean;
}

export interface LaunchUninstallResult {
  id: string;
  launched: boolean;
  usedElevation: boolean;
}

export type LeftoverRoot = 'localAppData' | 'roamingAppData' | 'programData';

export interface LeftoverItem {
  root: LeftoverRoot;
  folderName: string;
  fullPath: string;
  sizeBytes: number;
  fileCount: number;
}

export interface LeftoverTarget {
  root: LeftoverRoot;
  folderName: string;
}

export interface WidgetSnapshot {
  memoryUsagePct: number;
  cpuUsagePct: number;
  netDownBytesPerSec: number;
  netUpBytesPerSec: number;
  isFullscreen: boolean;
}

export interface AutostartStatus {
  launchAtStartup: boolean;
  elevatedTaskEnabled: boolean;
  isElevated: boolean;
}

export type TabId = 'ram' | 'cleaner' | 'dev' | 'disk' | 'apps' | 'startup' | 'settings';
