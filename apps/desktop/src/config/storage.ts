// 配置的唯一真源在 Rust 的 settings.json：前端只提交字段补丁并读取完整快照。

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isTauri } from "@/lib/runtime";
import { DEFAULTS, defaultConfig } from "./defaults";
import { mergeConfig } from "./normalize";
import type { AppConfig } from "./types";
import { STORAGE_KEY } from "./types";

/** 供动态创建的窗口同步读取的权威快照缓存，键与 Rust init_script 一致 */
const CACHE_KEY = "craftsharp.config.cache";
const SAVE_DELAY = 120;

interface Snapshot {
  config: Partial<AppConfig> | null;
  gen: number;
}

export type ConfigPatch = {
  [K in keyof AppConfig]?: Partial<AppConfig[K]>;
};

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function normalize(raw: Partial<AppConfig> | null | undefined): AppConfig {
  return mergeConfig(DEFAULTS, raw ?? {});
}

/** 浏览器预览没有 Rust 侧，仍用 localStorage 保存 */
function localConfig(): AppConfig | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    return normalize(JSON.parse(raw) as Partial<AppConfig>);
  } catch {
    return null;
  }
}

function cachedSnapshot(): Snapshot | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const value = JSON.parse(raw) as Snapshot;
    return { config: value.config ?? null, gen: Number(value.gen) || 0 };
  } catch {
    return null;
  }
}

const injected = isTauri() ? window.__CRAFTSHARP_SNAPSHOT__ : undefined;
const initial = injected ?? (isTauri() ? cachedSnapshot() : null);
const hadSnapshot = Boolean(initial?.config);
let config = initial?.config
  ? normalize(initial.config as Partial<AppConfig>)
  : isTauri()
    ? defaultConfig()
    : localConfig() ?? defaultConfig();
let gen = initial?.gen ?? 0;

let lastCache = "";
/** 只有启动时注入快照的常驻窗口维护缓存，动态窗口只读 */
const cacheEnabled = isTauri() && Boolean(injected);

function saveCache(snapshot: Snapshot) {
  if (!cacheEnabled || !snapshot.config) return;
  try {
    const text = JSON.stringify(snapshot);
    if (text === lastCache) return;
    lastCache = text;
    localStorage.setItem(CACHE_KEY, text);
  } catch {
    // 缓存不可用时只依赖事件与启动注入
  }
}

const listeners = new Set<() => void>();

function notify() {
  for (const listener of listeners) listener();
}

export function getConfig(): AppConfig {
  return config;
}

export function subscribeConfig(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

let pending: ConfigPatch | null = null;
let saveTimer = 0;

function mergePending(base: ConfigPatch, patch: ConfigPatch): ConfigPatch {
  const next: Record<string, unknown> = { ...base };
  for (const [key, value] of Object.entries(patch)) {
    const current = next[key];
    next[key] =
      isPlainObject(current) && isPlainObject(value)
        ? { ...current, ...value }
        : value;
  }
  return next as ConfigPatch;
}

function flush() {
  const patch = pending;
  pending = null;
  if (!patch) return;
  void invoke("settings_patch", { patch, gen }).catch(() => undefined);
}

function schedule(patch: ConfigPatch) {
  pending = pending ? mergePending(pending, patch) : patch;
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(flush, SAVE_DELAY);
}

function applySnapshot(snapshot: Snapshot) {
  if (!snapshot) return;
  const reset = snapshot.gen !== gen;
  gen = snapshot.gen;
  if (snapshot.config) {
    config = normalize(snapshot.config);
  }
  saveCache(snapshot);
  // 恢复出厂后旧补丁必须让位；普通更新则保留本窗口未提交的修改
  if (reset) {
    pending = null;
    window.clearTimeout(saveTimer);
  } else if (pending) {
    config = mergeConfig(config, pending as Partial<AppConfig>);
  }
  notify();
}

export function updateConfig(patch: ConfigPatch) {
  config = mergeConfig(config, patch as Partial<AppConfig>);
  notify();
  if (!isTauri()) {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(config));
    } catch {
      // 浏览器预览没有持久化真源
    }
    return;
  }
  schedule(patch);
}

/** 主动拉取权威快照，用于重置完成或事件可能丢失的场景 */
export async function refreshConfig() {
  if (!isTauri()) return;
  try {
    applySnapshot(await invoke<Snapshot>("settings_snapshot"));
  } catch {
    // 保持当前内存态
  }
}

if (isTauri()) {
  const ready = listen<Snapshot>("settings-changed", (event) => applySnapshot(event.payload));
  void ready
    .then(async () => {
      if (!hadSnapshot) {
        await invoke("settings_patch", { patch: config, gen: 0 });
      }
      await refreshConfig();
    })
    .catch(() => undefined);
} else {
  window.addEventListener("storage", (event) => {
    if (event.key !== STORAGE_KEY) return;
    config = localConfig() ?? defaultConfig();
    notify();
  });
}
