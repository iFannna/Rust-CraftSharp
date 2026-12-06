// 配置的读写、状态与订阅。

import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/lib/runtime";
import { DEFAULTS, defaultConfig } from "./defaults";
import { mergeConfig } from "./normalize";
import { migrateHudDefaults, migrateLegacyInventory, normalizeConfig } from "./migrate";
import type { AppConfig } from "./types";
import { CONFIG_VERSION, LEGACY_INVENTORY_KEY, STORAGE_KEY } from "./types";

let moved = false;

/** 安装目录变化后，修正配置里保存的旧绝对路径 */
function rewritePath(value: string): string {
  const moves = window.__CRAFTSHARP_MOVED__ ?? [];
  // 新目录可能嵌在旧目录里，已经迁移过的路径不能再加一层
  for (const [, to] of moves) {
    if (value === to || value.startsWith(to + "\\") || value.startsWith(to + "/")) return value;
  }
  for (const [from, to] of moves) {
    if (value === from) {
      moved = true;
      return to;
    }
    for (const sep of ["\\", "/"]) {
      if (value.startsWith(from + sep)) {
        moved = true;
        return to + value.slice(from.length);
      }
    }
  }
  return value;
}

function rewritePaths<T>(value: T): T {
  if (typeof value === "string") return rewritePath(value) as T;
  if (Array.isArray(value)) return value.map((item) => rewritePaths(item)) as T;
  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, rewritePaths(item)])
    ) as T;
  }
  return value;
}

function loadConfig(): AppConfig {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return migrateLegacyInventory(defaultConfig());

    const parsed = JSON.parse(raw) as Partial<AppConfig>;
    moved = false;
    const rewritten = rewritePaths(parsed);
    let next = normalizeConfig(mergeConfig(DEFAULTS, rewritten));
    if ((parsed.version ?? 1) < CONFIG_VERSION) {
      next = migrateHudDefaults(next);
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch {
        // 存储不可用时只保留内存态
      }
    }
    return next;
  } catch {
    return defaultConfig();
  }
}

let config = loadConfig();
const listeners = new Set<() => void>();

export function getConfig(): AppConfig {
  return config;
}

export type ConfigPatch = {
  [K in keyof Omit<AppConfig, "version">]?: Partial<AppConfig[K]>;
};

export function updateConfig(patch: ConfigPatch) {
  config = mergeConfig(config, patch as Partial<AppConfig>);
  persist();
  notify();
}

export function replaceConfig(next: AppConfig) {
  config = mergeConfig(DEFAULTS, next);
  persist();
  notify();
}

export function resetConfig() {
  config = defaultConfig();
  persist();
  notify();
}

/** 外部存储被清空后重新读取，不主动落盘 */
export function reloadConfig() {
  config = loadConfig();
  notify();
}

let saveTimer = 0;

/** localStorage 保持同步缓存，settings.json 是跨启动的持久化真源 */
function persist() {
  const text = JSON.stringify(config);
  try {
    localStorage.setItem(STORAGE_KEY, text);
  } catch {
    // 存储不可用时只保留内存态
  }
  if (!isTauri()) return;
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    void invoke("settings_write", { payload: text }).catch(() => undefined);
  }, 200);
}

function notify() {
  for (const listener of listeners) listener();
}

export function subscribeConfig(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

window.addEventListener("storage", (event) => {
  if (event.key !== STORAGE_KEY) return;
  config = loadConfig();
  notify();
});

// 首次运行还没有 settings.json 时立即落一份默认配置，用户能在安装目录看到
if (isTauri() && !window.__CRAFTSHARP_SETTINGS_EXISTS__) {
  persist();
}
// 路径迁移只能等模块初始化完成后再落盘
queueMicrotask(() => {
  if (moved) persist();
});
