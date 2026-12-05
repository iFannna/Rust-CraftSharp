/**
 * 应用配置，字段对齐原 AppSettings，暂存 localStorage。
 * 后续迁移 settings.json 时只替换本文件的读写实现。
 */

import { invoke } from "@tauri-apps/api/core";
import { isLanguage, type LanguageCode } from "@/i18n";
import { isTauri } from "@/lib/runtime";

export type { LanguageCode };

export type ClickMode = "single" | "double";
export type ThemeMode = "system" | "light" | "dark";
export type SkinType = "wide" | "slim";
/** pixel 为旧版配置保留，读取时迁移为 system */
export type UIFont = "system" | "yahei" | "pixel" | "unifont" | "songti" | "kaiti" | "heiti";

export interface PositionConfig {
  x: number;
  y: number;
}

export interface WindowSizeConfig {
  width: number;
  height: number;
}

export type AnimationFps = "vsync" | "60" | "90" | "120" | "144" | "unlimited";

const ANIMATION_FPS_VALUES: AnimationFps[] = ["vsync", "60", "90", "120", "144", "unlimited"];

export function isAnimationFps(value: unknown): value is AnimationFps {
  return typeof value === "string" && (ANIMATION_FPS_VALUES as string[]).includes(value);
}

export interface SystemConfig {
  language: LanguageCode;
  autoStart: boolean;
  defaultOpenSettings: boolean;
  rememberWindowPosition: boolean;
  rememberWindowSize: boolean;
  rememberNavSelection: boolean;
  rememberCardStates: boolean;
  /** 3D 模型动画渲染帧率，垂直同步为跟随显示器刷新率 */
  animationFps: AnimationFps;
  /** 快捷键绑定区分左右修饰键，默认开启 */
  distinguishModifiers: boolean;
  cardExpandedStates: Record<string, boolean>;
  windowPosition: PositionConfig | null;
  windowSize: WindowSizeConfig | null;
  /** 关闭应用时设置窗口是否处于最大化，跟随「记住窗口大小」一起恢复 */
  windowMaximized: boolean;
  lastSection: string;
}

export interface AppearanceConfig {
  theme: ThemeMode;
  font: UIFont;
  fontSize: number;
  /** 应用图标 id：block/xxx.png、item/xxx.png，空串为默认应用图标 */
  appIcon: string;
}

export interface StatusBarConfig {
  visible: boolean;
  locked: boolean;
  rememberPosition: boolean;
  position: PositionConfig | null;
  /** 记录位置时的窗口高度，换缩放比例时用它换算底边 */
  positionHeight?: number;
}

export interface HotbarConfig {
  visible: boolean;
  leftOffhand: boolean;
  rightOffhand: boolean;
  clickMode: ClickMode;
  hoverEffect: boolean;
  showTargetIcon: boolean;
  showFileName: boolean;
  fileNameColor: string;
}

export interface InventoryConfig {
  visible: boolean;
  locked: boolean;
  rememberPosition: boolean;
  position: PositionConfig | null;
  grayOverlay: boolean;
  grayOverlayOpacity: number;
  hideStatusBar: boolean;
  clickMode: ClickMode;
  style: string;
  sharedData: boolean;
  hoverEffect: boolean;
  /** 生存物品栏玩家区域渲染 3D 模型 */
  showModel: boolean;
  showTooltip: boolean;
  tooltipShowFileName: boolean;
  tooltipShowOriginalName: boolean;
  tooltipShowFilePath: boolean;
  tooltipShowFileType: boolean;
  fileNameColor: string;
}

export type HudElementId = "health" | "food" | "air" | "armor" | "absorbing" | "expBar";

export interface HudElementConfig {
  visible: boolean;
  iconStyle: string;
  /** 生命值与空气值的变化动画 */
  regenAnimation: boolean;
  /** 饥饿值饱和度 */
  saturationValue: number;
  dataMappingEnabled: boolean;
  dataMappingType: DataMappingType;
  customValueEnabled: boolean;
  currentValue: number;
  maxValue: number;
}

export interface AttackIndicatorConfig {
  dataMappingEnabled: boolean;
  dataMappingType: DataMappingType;
  customValueEnabled: boolean;
  currentValue: number;
}

export interface HudElementsConfig {
  crosshairVisible: boolean;
  attackIndicatorVisible: boolean;
  crosshairTopMost: boolean;
  attackIndicator: AttackIndicatorConfig;
  elements: Record<HudElementId, HudElementConfig>;
}

export type BossBarColor = "blue" | "green" | "pink" | "purple" | "red" | "white" | "yellow";
export type BossBarNotch = "notched_6" | "notched_10" | "notched_12" | "notched_20";
export type DataMappingType = "battery" | "memory" | "cpu" | "gpu";

export interface BossBarConfig {
  id: string;
  name: string;
  color: BossBarColor;
  notch: BossBarNotch | null;
  enabled: boolean;
  dataMappingEnabled: boolean;
  dataMappingType: DataMappingType;
  customValueEnabled: boolean;
  currentValue: number;
}

export interface HotkeysConfig {
  settings: string;
  statusBar: string;
  inventory: string;
  crosshair: string;
  desktopIcons: string;
  dropItem: string;
  openInventory: string;
}

/** 托盘动作与全局热键动作集保持一致；退出只作为菜单固定项 */
export type TrayAction =
  | "none"
  | "menu"
  | "settings"
  | "statusBar"
  | "inventory"
  | "crosshair"
  | "desktopIcons";

export const TRAY_ACTIONS: TrayAction[] = [
  "none",
  "menu",
  "settings",
  "statusBar",
  "inventory",
  "crosshair",
  "desktopIcons"
];

export type TrayMenuItemId = "settings" | "statusBar" | "inventory" | "crosshair" | "desktopIcons";

export const TRAY_MENU_ITEM_IDS: TrayMenuItemId[] = [
  "settings",
  "statusBar",
  "inventory",
  "crosshair",
  "desktopIcons"
];

export interface TrayMenuItemConfig {
  id: TrayMenuItemId;
  visible: boolean;
}

export interface TrayClicksConfig {
  single: TrayAction;
  double: TrayAction;
  middle: TrayAction;
  right: TrayAction;
}

export interface TrayConfig {
  clicks: TrayClicksConfig;
  /** 保存全部条目的顺序与显隐，渲染时只取可见项 */
  menu: TrayMenuItemConfig[];
}

export interface PlayerConfig {
  skinPath: string;
  skinType: SkinType;
  skinName: string;
}

export type WallpaperMode = "sync" | "independent" | "span";
export type WallpaperKind = "static" | "dynamic";

export interface WallpaperEntry {
  id: string;
  title: string;
  type: WallpaperKind;
  localPath: string;
  previewPath: string;
}

export interface SpanTransform {
  /** 1 为 cover 基准，最大 3 */
  zoom: number;
  /** 相对源图宽高的中心偏移，范围 -1 到 1 */
  offsetX: number;
  offsetY: number;
}

/** 同步模式沿用顶层单图字段，多屏条目与拼接单独保存 */
export interface WallpaperConfig {
  mode: WallpaperMode;
  currentId: string;
  title: string;
  type: WallpaperKind | "none";
  localPath: string;
  monitors: Record<string, WallpaperEntry>;
  span: WallpaperEntry | null;
  transforms: Record<string, SpanTransform>;
}

export interface AppConfig {
  version: number;
  system: SystemConfig;
  appearance: AppearanceConfig;
  statusBar: StatusBarConfig;
  hotbar: HotbarConfig;
  inventory: InventoryConfig;
  hudElements: HudElementsConfig;
  bossBars: BossBarConfig[];
  hotkeys: HotkeysConfig;
  tray: TrayConfig;
  wallpaper: WallpaperConfig;
  player: PlayerConfig;
}

export const BOSS_BAR_COLORS: BossBarColor[] = ["blue", "green", "pink", "purple", "red", "white", "yellow"];
export const BOSS_BAR_NOTCHES: BossBarNotch[] = ["notched_6", "notched_10", "notched_12", "notched_20"];
export const DATA_MAPPING_TYPES: DataMappingType[] = ["battery", "memory", "cpu", "gpu"];

const STORAGE_KEY = "craftsharp.config.v1";
const LEGACY_INVENTORY_KEY = "craftsharp.inventory.v1";

export const CONFIG_VERSION = 2;

function defaultHudElement(maxValue = 20): HudElementConfig {
  return {
    visible: true,
    iconStyle: "",
    regenAnimation: false,
    saturationValue: 0,
    dataMappingEnabled: false,
    dataMappingType: "battery",
    customValueEnabled: true,
    currentValue: maxValue,
    maxValue
  };
}

const DEFAULT_ELEMENTS: Record<HudElementId, HudElementConfig> = {
  health: defaultHudElement(),
  food: defaultHudElement(),
  air: { ...defaultHudElement(), visible: false },
  armor: { ...defaultHudElement(), visible: false },
  absorbing: { ...defaultHudElement(), visible: false },
  expBar: { ...defaultHudElement(100), currentValue: 0 }
};

const DEFAULTS: AppConfig = {
  version: CONFIG_VERSION,
  system: {
    language: "zh-CN",
    autoStart: false,
    defaultOpenSettings: false,
    rememberWindowPosition: false,
    rememberWindowSize: false,
    rememberNavSelection: false,
    rememberCardStates: false,
    animationFps: "vsync",
    distinguishModifiers: true,
    cardExpandedStates: {},
    windowPosition: null,
    windowSize: null,
    windowMaximized: false,
    lastSection: "system"
  },
  appearance: { theme: "dark", font: "yahei", fontSize: 14, appIcon: "" },
  statusBar: { visible: true, locked: false, rememberPosition: false, position: null },
  hotbar: {
    visible: true,
    leftOffhand: false,
    rightOffhand: false,
    clickMode: "double",
    hoverEffect: true,
    showTargetIcon: false,
    showFileName: true,
    fileNameColor: "#FCFCFC"
  },
  inventory: {
    visible: false,
    locked: false,
    rememberPosition: false,
    position: null,
    grayOverlay: true,
    grayOverlayOpacity: 75,
    hideStatusBar: false,
    clickMode: "single",
    style: "inventory.png",
    sharedData: true,
    hoverEffect: true,
    showModel: true,
    showTooltip: false,
    tooltipShowFileName: true,
    tooltipShowOriginalName: false,
    tooltipShowFilePath: false,
    tooltipShowFileType: false,
    fileNameColor: "#FCFCFC"
  },
  hudElements: {
    crosshairVisible: false,
    attackIndicatorVisible: false,
    crosshairTopMost: false,
    attackIndicator: {
      dataMappingEnabled: false,
      dataMappingType: "battery",
      customValueEnabled: true,
      currentValue: 99
    },
    elements: DEFAULT_ELEMENTS
  },
  bossBars: [],
  hotkeys: {
    settings: "Ctrl+Alt+S",
    statusBar: "Ctrl+Alt+H",
    inventory: "Ctrl+Alt+E",
    crosshair: "Ctrl+Alt+C",
    desktopIcons: "Ctrl+Alt+D",
    dropItem: "Q",
    openInventory: "E"
  },
  tray: {
    clicks: { single: "settings", double: "none", middle: "none", right: "menu" },
    menu: [
      { id: "settings", visible: true },
      { id: "statusBar", visible: true },
      { id: "inventory", visible: true },
      { id: "crosshair", visible: false },
      { id: "desktopIcons", visible: false }
    ]
  },
  wallpaper: {
    mode: "sync",
    currentId: "",
    title: "",
    type: "none",
    localPath: "",
    monitors: {},
    span: null,
    transforms: {}
  },
  player: { skinPath: "", skinType: "wide", skinName: "steve" }
};

export function defaultConfig(): AppConfig {
  return structuredClone(DEFAULTS);
}

function mergeHudElements(base: HudElementsConfig, raw?: Partial<HudElementsConfig>): HudElementsConfig {
  if (!raw) return base;
  const elements = { ...base.elements };
  const incoming = raw.elements as Partial<Record<HudElementId, Partial<HudElementConfig>>> | undefined;

  if (incoming) {
    for (const id of Object.keys(elements) as HudElementId[]) {
      const item = incoming[id];
      if (!item) continue;
      const fallback = elements[id];
      elements[id] = {
        visible: item.visible !== false,
        iconStyle: typeof item.iconStyle === "string" ? item.iconStyle : "",
        regenAnimation: item.regenAnimation === true,
        saturationValue: clampInt(item.saturationValue, 0, 9999, fallback.saturationValue),
        dataMappingEnabled: item.dataMappingEnabled === true,
        dataMappingType: DATA_MAPPING_TYPES.includes(item.dataMappingType as DataMappingType)
          ? (item.dataMappingType as DataMappingType)
          : fallback.dataMappingType,
        customValueEnabled: item.customValueEnabled === true,
        currentValue: clampInt(item.currentValue, 0, 9999, fallback.currentValue),
        maxValue: clampInt(item.maxValue, 1, 9999, fallback.maxValue)
      };
    }
  }

  const indicator = raw.attackIndicator ?? base.attackIndicator;
  return {
    crosshairVisible: raw.crosshairVisible !== false,
    attackIndicatorVisible: raw.attackIndicatorVisible !== false,
    crosshairTopMost: raw.crosshairTopMost === true,
    attackIndicator: {
      dataMappingEnabled: indicator.dataMappingEnabled === true,
      dataMappingType: DATA_MAPPING_TYPES.includes(indicator.dataMappingType as DataMappingType)
        ? (indicator.dataMappingType as DataMappingType)
        : base.attackIndicator.dataMappingType,
      customValueEnabled: indicator.customValueEnabled !== false,
      currentValue: clampInt(indicator.currentValue, 0, 100, base.attackIndicator.currentValue)
    },
    elements
  };
}

function normalizeBossBars(value: unknown): BossBarConfig[] {
  if (!Array.isArray(value)) return [];

  return value.flatMap((entry, index) => {
    if (!entry || typeof entry !== "object") return [];
    const raw = entry as Partial<BossBarConfig>;
    const color = BOSS_BAR_COLORS.includes(raw.color as BossBarColor) ? (raw.color as BossBarColor) : "blue";
    const notch = BOSS_BAR_NOTCHES.includes(raw.notch as BossBarNotch) ? (raw.notch as BossBarNotch) : null;
    const mapping = DATA_MAPPING_TYPES.includes(raw.dataMappingType as DataMappingType)
      ? (raw.dataMappingType as DataMappingType)
      : "battery";
    return [{
      id: typeof raw.id === "string" && raw.id ? raw.id : `boss_${index}`,
      name: typeof raw.name === "string" ? raw.name : "",
      color,
      notch,
      enabled: raw.enabled !== false,
      dataMappingEnabled: raw.dataMappingEnabled === true,
      dataMappingType: mapping,
      customValueEnabled: raw.customValueEnabled !== false,
      currentValue: clampInt(raw.currentValue, 0, 100, 100)
    }];
  });
}

function clampInt(value: unknown, min: number, max: number, fallback: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return fallback;
  return Math.min(max, Math.max(min, Math.round(value)));
}

function appearanceIconValue(raw: Partial<AppearanceConfig> | undefined): string | undefined {
  if (typeof raw?.appIcon === "string") return raw.appIcon;
  // 兼容上一版字段名
  const legacy = (raw as { trayIcon?: unknown } | undefined)?.trayIcon;
  return typeof legacy === "string" ? legacy : undefined;
}

function normalizeTrayAction(value: unknown, fallback: TrayAction): TrayAction {
  return TRAY_ACTIONS.includes(value as TrayAction) ? (value as TrayAction) : fallback;
}

/** 菜单数组做去重、未知项过滤和缺项补全，旧配置直接沿用默认显隐 */
function normalizeTrayMenu(value: unknown, base: TrayMenuItemConfig[]): TrayMenuItemConfig[] {
  const seen = new Set<TrayMenuItemId>();
  const menu: TrayMenuItemConfig[] = [];

  if (Array.isArray(value)) {
    for (const entry of value) {
      if (!entry || typeof entry !== "object") continue;
      const raw = entry as { id?: unknown; visible?: unknown };
      const id = raw.id as TrayMenuItemId;
      if (!TRAY_MENU_ITEM_IDS.includes(id) || seen.has(id)) continue;
      seen.add(id);
      menu.push({ id, visible: raw.visible !== false });
    }
  }

  for (const id of TRAY_MENU_ITEM_IDS) {
    if (seen.has(id)) continue;
    const fallback = base.find((item) => item.id === id);
    menu.push({ id, visible: fallback?.visible ?? false });
  }

  return menu;
}

function mergeTray(base: TrayConfig, raw?: Partial<TrayConfig>): TrayConfig {
  const clicks = raw?.clicks as Partial<TrayClicksConfig> | undefined;
  return {
    clicks: {
      single: normalizeTrayAction(clicks?.single, base.clicks.single),
      double: normalizeTrayAction(clicks?.double, base.clicks.double),
      middle: normalizeTrayAction(clicks?.middle, base.clicks.middle),
      right: normalizeTrayAction(clicks?.right, base.clicks.right)
    },
    menu: normalizeTrayMenu(raw?.menu, base.menu)
  };
}

function normalizeWallpaperEntry(value: unknown): WallpaperEntry | null {
  if (!value || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  const id = typeof raw.id === "string" ? raw.id : "";
  const type = raw.type === "dynamic" ? "dynamic" : raw.type === "static" ? "static" : null;
  if (!id || !type) return null;
  return {
    id,
    title: typeof raw.title === "string" ? raw.title : "",
    type,
    localPath: typeof raw.localPath === "string" ? raw.localPath : "",
    previewPath: typeof raw.previewPath === "string" ? raw.previewPath : ""
  };
}

function normalizeWallpaperMonitors(value: unknown): Record<string, WallpaperEntry> {
  if (!value || typeof value !== "object") return {};
  const monitors: Record<string, WallpaperEntry> = {};
  for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
    const normalized = normalizeWallpaperEntry(entry);
    if (normalized) monitors[key] = normalized;
  }
  return monitors;
}

function normalizeSpanTransforms(value: unknown): Record<string, SpanTransform> {
  if (!value || typeof value !== "object") return {};
  const transforms: Record<string, SpanTransform> = {};
  const clamp = (input: unknown, min: number, max: number) =>
    typeof input === "number" && Number.isFinite(input) ? Math.min(max, Math.max(min, input)) : 0;
  for (const [key, entry] of Object.entries(value as Record<string, unknown>)) {
    if (!entry || typeof entry !== "object") continue;
    const raw = entry as Record<string, unknown>;
    transforms[key] = {
      zoom: Math.min(3, Math.max(1, typeof raw.zoom === "number" ? raw.zoom : 1)),
      offsetX: clamp(raw.offsetX, -1, 1),
      offsetY: clamp(raw.offsetY, -1, 1)
    };
  }
  return transforms;
}

function mergeConfig(base: AppConfig, raw: Partial<AppConfig>): AppConfig {
  const language = raw.system?.language;
  return {
    version: CONFIG_VERSION,
    system: {
      ...base.system,
      ...raw.system,
      language: isLanguage(language) ? language : base.system.language,
      animationFps: isAnimationFps(raw.system?.animationFps) ? raw.system.animationFps : base.system.animationFps
    },
    appearance: {
      theme: raw.appearance?.theme ?? base.appearance.theme,
      font: raw.appearance?.font ?? base.appearance.font,
      fontSize: clampInt(raw.appearance?.fontSize, 10, 20, base.appearance.fontSize),
      appIcon: appearanceIconValue(raw.appearance) ?? base.appearance.appIcon
    },
    statusBar: { ...base.statusBar, ...raw.statusBar },
    hotbar: { ...base.hotbar, ...raw.hotbar },
    inventory: { ...base.inventory, ...raw.inventory },
    hudElements: mergeHudElements(base.hudElements, raw.hudElements),
    bossBars: Array.isArray(raw.bossBars) ? normalizeBossBars(raw.bossBars) : base.bossBars,
    hotkeys: { ...base.hotkeys, ...raw.hotkeys },
    tray: mergeTray(base.tray, raw.tray),
    wallpaper: {
      mode:
        raw.wallpaper?.mode === "independent" || raw.wallpaper?.mode === "span"
          ? raw.wallpaper.mode
          : base.wallpaper.mode,
      currentId:
        typeof raw.wallpaper?.currentId === "string"
          ? raw.wallpaper.currentId
          : base.wallpaper.currentId,
      title: typeof raw.wallpaper?.title === "string" ? raw.wallpaper.title : base.wallpaper.title,
      type:
        raw.wallpaper?.type === "static" || raw.wallpaper?.type === "dynamic"
          ? raw.wallpaper.type
          : base.wallpaper.type,
      localPath:
        typeof raw.wallpaper?.localPath === "string"
          ? raw.wallpaper.localPath
          : base.wallpaper.localPath,
      monitors: normalizeWallpaperMonitors(raw.wallpaper?.monitors),
      span: normalizeWallpaperEntry(raw.wallpaper?.span),
      transforms: normalizeSpanTransforms(raw.wallpaper?.transforms)
    },
    player: { ...base.player, ...raw.player }
  };
}

function migrateLegacyInventory(config: AppConfig): AppConfig {
  try {
    const raw = localStorage.getItem(LEGACY_INVENTORY_KEY);
    if (!raw) return config;
    const legacy = JSON.parse(raw) as Record<string, unknown>;
    return mergeConfig(config, {
      inventory: {
        ...config.inventory,
        style: typeof legacy.style === "string" ? legacy.style : config.inventory.style,
        sharedData: typeof legacy.sharedData === "boolean" ? legacy.sharedData : config.inventory.sharedData,
        clickMode: legacy.clickMode === "double" ? "double" : legacy.clickMode === "single" ? "single" : config.inventory.clickMode,
        hoverEffect: typeof legacy.hoverEffect === "boolean" ? legacy.hoverEffect : config.inventory.hoverEffect,
        showTooltip: typeof legacy.showTooltip === "boolean" ? legacy.showTooltip : config.inventory.showTooltip,
        grayOverlay: typeof legacy.grayOverlay === "boolean" ? legacy.grayOverlay : config.inventory.grayOverlay,
        grayOverlayOpacity: typeof legacy.grayOverlayOpacity === "number" ? legacy.grayOverlayOpacity : config.inventory.grayOverlayOpacity,
        locked: typeof legacy.lockPosition === "boolean" ? legacy.lockPosition : config.inventory.locked,
        rememberPosition: typeof legacy.rememberPosition === "boolean" ? legacy.rememberPosition : config.inventory.rememberPosition,
        position: (legacy.position as PositionConfig | null) ?? config.inventory.position
      }
    });
  } catch {
    return config;
  }
}

/** 旧版内置像素字体已移除，读取时并入系统字体 */
function normalizeConfig(config: AppConfig): AppConfig {
  if (config.appearance.font !== "pixel") return config;
  return { ...config, appearance: { ...config.appearance, font: "system" } };
}

/** 版本 2 迁移：重置受 HUD 默认值影响的字段 */
function migrateHudDefaults(config: AppConfig): AppConfig {
  const defaults = defaultConfig();
  const elements = { ...config.hudElements.elements };
  for (const id of Object.keys(elements) as HudElementId[]) {
    const fallback = defaults.hudElements.elements[id];
    elements[id] = {
      ...elements[id],
      visible: fallback.visible,
      customValueEnabled: true,
      currentValue: fallback.currentValue,
      maxValue: fallback.maxValue,
      saturationValue: 0
    };
  }
  return {
    ...config,
    version: CONFIG_VERSION,
    statusBar: { ...config.statusBar, rememberPosition: false },
    hudElements: {
      ...config.hudElements,
      crosshairVisible: false,
      attackIndicatorVisible: false,
      attackIndicator: { ...config.hudElements.attackIndicator, currentValue: 99 },
      elements
    }
  };
}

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
