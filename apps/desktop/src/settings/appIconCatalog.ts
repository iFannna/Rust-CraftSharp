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
  /** 有子分类时作为可展开的父级菜单 */
  children?: AppIconCategory[];
}

export interface AppIconGroup {
  id: "block" | "item";
  labelKey: MessageKey;
  categories: AppIconCategory[];
}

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

export const APP_ICON_GROUPS: AppIconGroup[] = [
  {
    id: "block",
    labelKey: "iconPicker.block",
    categories: [
      {
        id: "2d",
        labelKey: "iconPicker.block2d",
        entries: [],
        children: categories("iconPicker.blockAll", BLOCK_TABS, BLOCKS_2D)
      },
      {
        id: "3d",
        labelKey: "iconPicker.block3d",
        entries: [],
        children: categories("iconPicker.blockAll", BLOCK_TABS, BLOCKS_3D)
      }
    ]
  },
  {
    id: "item",
    labelKey: "iconPicker.item",
    categories: categories("iconPicker.itemAll", ITEM_TABS, ITEMS_2D)
  }
];
