<script lang="ts">
  import { isTauriRuntime } from '../lib/api';
  import type { AppConfig, ModuleToggles } from '../lib/types';

  interface Props {
    config: AppConfig;
    onUpdateConfig: (next: AppConfig) => Promise<void>;
  }

  let { config, onUpdateConfig }: Props = $props();

  const CORE_MODULES: { key: keyof ModuleToggles; label: string; desc: string }[] = [
    { key: 'ramBoost', label: 'RAM Boost', desc: 'WorkingSet trim, Standby purge & whitelist' },
    { key: 'junkCleaner', label: 'Junk & Browser Cleaner', desc: 'Safe Windows & browser cache scan/clean' },
    { key: 'startupManager', label: 'Startup & Processes', desc: 'StartupApproved toggles & EcoQoS throttle' },
  ];

  const WAVE2_MODULES: { key: keyof ModuleToggles; label: string; desc: string }[] = [
    { key: 'devCleaner', label: 'Dev & Power-User Cleaner', desc: 'npm, pnpm, pip, cargo & stale node_modules' },
    { key: 'diskScanner', label: 'Disk & Large File Scanner', desc: 'Fast folder size breakdown & big files' },
    { key: 'appUninstaller', label: 'App Uninstaller & Leftovers', desc: 'Registry uninstall + AppData leftover scan' },
    { key: 'miniWidget', label: 'Mini Floating Widget', desc: 'Compact RAM/CPU/Net pill (auto-hides fullscreen)' },
  ];

  const UNLOAD_OPTIONS = [
    { sec: 10, label: '10s' },
    { sec: 15, label: '15s' },
    { sec: 30, label: '30s' },
    { sec: 60, label: '60s' },
    { sec: 0, label: 'Keep' },
  ];

  async function toggleModule(key: keyof ModuleToggles) {
    await onUpdateConfig({
      ...config,
      modules: { ...config.modules, [key]: !config.modules[key] },
    });
  }

  async function setUnloadDelay(sec: number) {
    await onUpdateConfig({
      ...config,
      lazyWebviewUnloadSec: sec,
    });
  }

  async function setThreshold(value: number) {
    await onUpdateConfig({
      ...config,
      ram: { ...config.ram, autoBoostThresholdPct: value },
    });
  }
</script>

<div class="space-y-3 p-3.5">
  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3">
    <h2 class="text-[12px] font-semibold text-slate-100">Core Modules</h2>
    <p class="mt-0.5 text-[11px] text-slate-400">
      Enable only what you use; disabled tabs stay hidden.
    </p>
    <div class="mt-2.5 space-y-2">
      {#each CORE_MODULES as mod}
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <p class="text-[12px] font-medium text-slate-100">{mod.label}</p>
            <p class="truncate text-[10px] text-slate-400">{mod.desc}</p>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={config.modules[mod.key]}
            aria-label="Toggle {mod.label}"
            onclick={() => toggleModule(mod.key)}
            class="pressable relative h-5 w-9 shrink-0 rounded-full {config.modules[mod.key]
              ? 'bg-sky-500'
              : 'bg-slate-700'}"
          >
            <span
              class="block h-3.5 w-3.5 rounded-full bg-white shadow"
              style="transform: translateX({config.modules[mod.key] ? '18px' : '3px'}); transition: transform 150ms var(--ease-out);"
            ></span>
          </button>
        </div>
      {/each}
    </div>
  </section>

  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3">
    <h2 class="text-[12px] font-semibold text-slate-100">Lazy WebView Memory Hygiene</h2>
    <p class="mt-0.5 text-[11px] text-slate-400">
      Destroy WebView2 after hiding to drop tray RAM under 10 MB.
    </p>
    <div class="mt-2 grid grid-cols-5 gap-1">
      {#each UNLOAD_OPTIONS as opt}
        <button
          type="button"
          onclick={() => setUnloadDelay(opt.sec)}
          class="pressable rounded-md border py-1.5 text-[11px] font-medium {config.lazyWebviewUnloadSec === opt.sec
            ? 'border-sky-400/40 bg-sky-500/20 text-sky-300'
            : 'border-white/[0.08] bg-[#0b0f17] text-slate-400 hover:text-slate-200'}"
        >
          {opt.label}
        </button>
      {/each}
    </div>

    <div class="mt-3 border-t border-white/[0.06] pt-2.5">
      <div class="flex items-center justify-between text-[11px]">
        <span class="text-slate-300">Auto-Boost Threshold</span>
        <span class="tabular-nums font-semibold text-sky-300">{config.ram.autoBoostThresholdPct}%</span>
      </div>
      <input
        type="range"
        min="60"
        max="95"
        step="1"
        value={config.ram.autoBoostThresholdPct}
        onchange={(e) => setThreshold(Number((e.currentTarget as HTMLInputElement).value))}
        class="mt-1.5 w-full accent-sky-400"
      />
    </div>
  </section>

  <section class="rounded-xl border border-white/[0.08] bg-[#131924] p-3">
    <div class="flex items-center justify-between">
      <h2 class="text-[12px] font-semibold text-slate-100">Upcoming Extension Modules</h2>
      <span class="rounded bg-sky-500/15 px-1.5 py-0.5 text-[10px] font-medium text-sky-300">
        Wave 2
      </span>
    </div>
    <div class="mt-2 space-y-2">
      {#each WAVE2_MODULES as mod}
        <div class="flex items-center justify-between gap-2 opacity-75">
          <div class="min-w-0">
            <p class="text-[12px] font-medium text-slate-200">{mod.label}</p>
            <p class="truncate text-[10px] text-slate-400">{mod.desc}</p>
          </div>
          <span class="shrink-0 rounded bg-slate-800 px-1.5 py-0.5 text-[10px] text-slate-400">
            Planned
          </span>
        </div>
      {/each}
    </div>
  </section>

  <p class="pb-1 text-center text-[10px] text-slate-500">
    Runtime: {isTauriRuntime() ? 'Native Windows Tauri v2' : 'Browser Preview (Mock Mode)'} · v0.1.0
  </p>
</div>
