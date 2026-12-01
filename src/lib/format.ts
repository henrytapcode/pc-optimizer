import type { ModuleToggles, TabId } from './types';

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 B';
  }
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const decimals = idx === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(decimals)} ${units[idx]}`;
}

export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return '0 ms';
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${(ms / 1000).toFixed(2)} s`;
}

export function ramTone(usagePct: number): 'healthy' | 'moderate' | 'high' {
  if (usagePct >= 82) return 'high';
  if (usagePct >= 65) return 'moderate';
  return 'healthy';
}

export function normalizeExeName(raw: string): string | null {
  const cleaned = raw.trim().toLowerCase();
  if (!cleaned || cleaned.length > 128) return null;
  if (/[\s/\\:*?"<>|]/.test(cleaned)) return null;
  return cleaned.endsWith('.exe') ? cleaned : `${cleaned}.exe`;
}

export function formatRate(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) {
    return '0 B/s';
  }
  return `${formatBytes(bytesPerSec)}/s`;
}

export function visibleTabs(modules: ModuleToggles): TabId[] {
  const tabs: TabId[] = [];
  if (modules.ramBoost) tabs.push('ram');
  if (modules.junkCleaner) tabs.push('cleaner');
  if (modules.devCleaner) tabs.push('dev');
  if (modules.diskScanner) tabs.push('disk');
  if (modules.appUninstaller) tabs.push('apps');
  if (modules.startupManager) tabs.push('startup');
  tabs.push('settings');
  return tabs;
}
