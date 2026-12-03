/** 图标选择器目录：26.3 官方创造模式分类，贴图按稳定路径按需加载 */

import catalog from "./iconCatalog.json";
import type { MessageKey } from "@/i18n";

export interface AppIconEntry {
  id: string;
  file: string;
  /** 3D 方块物品 id；存在时由离屏渲染器生成图标 */
  model?: string;
  categories?: string[];
}

export interface AppIconCategory {
  id: string;
  labelKey: MessageKey;
  entries: AppIconEntry[];
}

export interface AppIconGroup {
  id: "block" | "item";
  labelKey: MessageKey;
  categories: AppIconCategory[];
}

export type AppIconMode = "2d" | "3d";

const BLOCK_TABS: { id: string; labelKey: MessageKey }[] = [
  { id: "building_block", labelKey: "iconPicker.buildingBlock" },
  { id: "colored_block", labelKey: "iconPicker.coloredBlock" },
  { id: "functional_block", labelKey: "iconPicker.functionalBlock" },
  { id: "natural_block", labelKey: "iconPicker.naturalBlock" },
  { id: "redstone_block", labelKey: "iconPicker.redstoneBlock" }
];

const ITEM_TABS: { id: string; labelKey: MessageKey }[] = [
  { id: "combat", labelKey: "iconPicker.combat" },
  { id: "food_and_drink", labelKey: "iconPicker.food" },
  { id: "ingredient", labelKey: "iconPicker.ingredient" },
  { id: "spawn_egg", labelKey: "iconPicker.spawnEgg" },
  { id: "tool_and_utility", labelKey: "iconPicker.tool" }
];

function categories(
  allLabelKey: MessageKey,
  tabs: { id: string; labelKey: MessageKey }[],
  entries: AppIconEntry[]
): AppIconCategory[] {
  return [
    { id: "all", labelKey: allLabelKey, entries },
    ...tabs.map((tab) => ({
      id: tab.id,
      labelKey: tab.labelKey,
      entries: entries.filter((entry) => entry.categories?.includes(tab.id))
    }))
  ];
}

const BLOCKS_2D: AppIconEntry[] = catalog.blockTextures.map((entry) => ({
  id: `block/${entry.file}`,
  file: entry.file,
  categories: entry.categories
}));

const BLOCKS_3D: AppIconEntry[] = catalog.blocks.map((entry) => ({
  id: `block3d/${entry.id}`,
  file: entry.id,
  model: entry.id,
  categories: entry.categories
}));

const ITEMS_2D: AppIconEntry[] = catalog.itemTextures.map((entry) => ({
  id: `item/${entry.file}`,
  file: entry.file,
  categories: entry.categories
}));

const BLOCK_GROUPS: Record<AppIconMode, AppIconGroup> = {
  "2d": {
    id: "block",
    labelKey: "iconPicker.block",
    categories: categories("iconPicker.blockAll", BLOCK_TABS, BLOCKS_2D)
  },
  "3d": {
    id: "block",
    labelKey: "iconPicker.block",
    categories: categories("iconPicker.blockAll", BLOCK_TABS, BLOCKS_3D)
  }
};

// 物品没有 3D 模型资源，两个模式下都保留物品菜单并展示 2D 图标
const ITEM_GROUP: AppIconGroup = {
  id: "item",
  labelKey: "iconPicker.item",
  categories: categories("iconPicker.itemAll", ITEM_TABS, ITEMS_2D)
};

export function appIconGroups(mode: AppIconMode): AppIconGroup[] {
  return [BLOCK_GROUPS[mode], ITEM_GROUP];
}
