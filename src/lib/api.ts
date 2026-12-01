import { invoke } from '@tauri-apps/api/core';
import { createMockBackend } from './mock';
import type {
  AppConfig,
  AppError,
  BoostResult,
  CleanResult,
  EcoModeResult,
  JunkScanResult,
  ProcessInfo,
  StartupItem,
  SystemSnapshot,
  TerminateResult,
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
};
