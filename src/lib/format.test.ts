import { describe, expect, it } from 'vitest';
import {
  formatBytes,
  formatDuration,
  formatRate,
  normalizeExeName,
  ramTone,
  visibleTabs,
} from './format';

describe('format utilities', () => {
  it('formats byte sizes accurately', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(-50)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024)).toBe('1.00 KB');
    expect(formatBytes(15 * 1024 * 1024)).toBe('15.0 MB');
    expect(formatBytes(256 * 1024 * 1024)).toBe('256 MB');
    expect(formatBytes(16 * 1024 ** 3)).toBe('16.0 GB');
  });

  it('formats durations cleanly', () => {
    expect(formatDuration(145)).toBe('145 ms');
    expect(formatDuration(1250)).toBe('1.25 s');
  });

  it('classifies RAM tone thresholds', () => {
    expect(ramTone(45)).toBe('healthy');
    expect(ramTone(70)).toBe('moderate');
    expect(ramTone(88)).toBe('high');
  });

  it('normalizes executable names safely', () => {
    expect(normalizeExeName('Code')).toBe('code.exe');
    expect(normalizeExeName('  Discord.EXE ')).toBe('discord.exe');
    expect(normalizeExeName('')).toBeNull();
    expect(normalizeExeName('bad/path.exe')).toBeNull();
    expect(normalizeExeName('has space.exe')).toBeNull();
  });

  it('formats network transfer rates cleanly', () => {
    expect(formatRate(0)).toBe('0 B/s');
    expect(formatRate(-10)).toBe('0 B/s');
    expect(formatRate(1536)).toBe('1.50 KB/s');
    expect(formatRate(12 * 1024 * 1024)).toBe('12.0 MB/s');
  });

  it('filters visible tabs from module toggles while keeping settings', () => {
    expect(
      visibleTabs({
        ramBoost: true,
        junkCleaner: false,
        startupManager: true,
        devCleaner: false,
        diskScanner: false,
        appUninstaller: false,
        miniWidget: false,
      }),
    ).toEqual(['ram', 'startup', 'settings']);

    expect(
      visibleTabs({
        ramBoost: true,
        junkCleaner: true,
        startupManager: true,
        devCleaner: true,
        diskScanner: true,
        appUninstaller: true,
        miniWidget: true,
      }),
    ).toEqual(['ram', 'cleaner', 'dev', 'disk', 'apps', 'startup', 'settings']);
  });
});
