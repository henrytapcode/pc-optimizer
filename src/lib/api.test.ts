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
});
