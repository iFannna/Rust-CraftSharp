// 把外部存储的配置收敛到当前结构。

import { isLanguage } from "@/i18n";
import type {
  AppConfig,
  AppearanceConfig,
  BossBarColor,
  BossBarConfig,
  BossBarNotch,
  DataMappingType,
  HudElementConfig,
  HudElementId,
  HudElementsConfig,
  SpanTransform,
  TrayAction,
  TrayClicksConfig,
  TrayConfig,
  TrayMenuItemConfig,
  TrayMenuItemId,
  WallpaperEntry
} from "./types";
import {
  BOSS_BAR_COLORS,
  BOSS_BAR_NOTCHES,
  DATA_MAPPING_TYPES,
  TRAY_ACTIONS,
  TRAY_MENU_ITEM_IDS,
  isAnimationFps
} from "./types";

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
        maxValue: clampInt(item.maxValue, 1, 9999, fallback.maxValue),
        inventoryHurtAnimation: item.inventoryHurtAnimation === true,
        levelMappingEnabled: item.levelMappingEnabled === true,
        levelMappingType: DATA_MAPPING_TYPES.includes(item.levelMappingType as DataMappingType)
          ? (item.levelMappingType as DataMappingType)
          : fallback.levelMappingType,
        levelCustomValueEnabled: item.levelCustomValueEnabled !== false,
        // 等级数字不设上限，仅限制在 i32 范围内
        levelCurrentValue: clampInt(item.levelCurrentValue, 0, 2147483647, fallback.levelCurrentValue)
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
  return typeof raw?.appIcon === "string" ? raw.appIcon : undefined;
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

export function mergeConfig(base: AppConfig, raw: Partial<AppConfig>): AppConfig {
  const language = raw.system?.language;
  return {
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
    hotbar: { ...base.hotbar, ...raw.hotbar, fileNameItalic: raw.hotbar?.fileNameItalic === true },
    inventory: {
      ...base.inventory,
      ...raw.inventory,
      recipeBookSurvival: raw.inventory?.recipeBookSurvival !== false,
      recipeBookCrafting: raw.inventory?.recipeBookCrafting !== false,
      bookshelfCount: clampInt(raw.inventory?.bookshelfCount, 0, 15, base.inventory.bookshelfCount),
      enchantSound: raw.inventory?.enchantSound !== false,
      enchantVolume: clampInt(raw.inventory?.enchantVolume, 0, 100, base.inventory.enchantVolume),
      anvilSound: raw.inventory?.anvilSound !== false,
      anvilVolume: clampInt(raw.inventory?.anvilVolume, 0, 100, base.inventory.anvilVolume),
      anvilOpenSound: raw.inventory?.anvilOpenSound !== false,
      grindstoneSound: raw.inventory?.grindstoneSound !== false,
      grindstoneVolume: clampInt(raw.inventory?.grindstoneVolume, 0, 100, base.inventory.grindstoneVolume)
    },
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
