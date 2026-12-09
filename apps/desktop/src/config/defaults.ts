// 默认配置；版本号与存储键在 types.ts。

import type { AppConfig, HudElementConfig, HudElementId } from "./types";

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
    maxValue,
    inventoryHurtAnimation: false,
    levelMappingEnabled: false,
    levelMappingType: "battery",
    levelCustomValueEnabled: true,
    levelCurrentValue: 0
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

export const DEFAULTS: AppConfig = {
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
    fileNameColor: "#FFFFFF",
    fileNameItalic: false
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
    showTooltip: true,
    tooltipShowFileName: true,
    tooltipShowOriginalName: false,
    tooltipShowFilePath: false,
    tooltipShowFileType: false,
    fileNameColor: "#FFFFFF",
    recipeBookSurvival: true,
    recipeBookCrafting: true,
    bookshelfCount: 15,
    enchantSound: true,
    enchantVolume: 100,
    anvilSound: true,
    anvilVolume: 100,
    anvilOpenSound: true,
    grindstoneSound: true,
    grindstoneVolume: 100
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
