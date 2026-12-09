// 应用配置的类型与固定选项。

import type { LanguageCode } from "@/i18n";

export type { LanguageCode };

export type ClickMode = "single" | "double";
export type ThemeMode = "system" | "light" | "dark";
export type SkinType = "wide" | "slim";
export type UIFont = "system" | "yahei" | "unifont" | "songti" | "kaiti" | "heiti";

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
  /** 状态栏文件名标签是否斜体，只影响该标签 */
  fileNameItalic: boolean;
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
  /** 生存物品栏显示合成书按钮 */
  recipeBookSurvival: boolean;
  /** 工作台显示合成书按钮 */
  recipeBookCrafting: boolean;
  /** 附魔台周围书架数量，0-15，影响附魔成本 */
  bookshelfCount: number;
  /** 附魔成功音效 */
  enchantSound: boolean;
  /** 附魔音效音量，0-100 */
  enchantVolume: number;
  /** 铁砧取结果音效 */
  anvilSound: boolean;
  /** 铁砧音效音量，0-100 */
  anvilVolume: number;
  /** 打开铁砧界面音效 */
  anvilOpenSound: boolean;
  /** 砂轮取结果音效 */
  grindstoneSound: boolean;
  /** 砂轮音效音量，0-100 */
  grindstoneVolume: number;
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
  /** 血量下降时联动物品栏玩家预览的受伤动画，仅生命值 */
  inventoryHurtAnimation: boolean;
  /** 等级数字数据映射开关，仅经验条 */
  levelMappingEnabled: boolean;
  /** 等级数字映射来源，仅经验条 */
  levelMappingType: DataMappingType;
  /** 等级数字改用自定义值，仅经验条 */
  levelCustomValueEnabled: boolean;
  /** 自定义等级数字，整数且不设上限，仅经验条 */
  levelCurrentValue: number;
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

export const STORAGE_KEY = "craftsharp.config";
