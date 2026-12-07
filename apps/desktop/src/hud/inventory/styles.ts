/** 物品栏容器样式清单：贴图与格子坐标由 Rust 原生侧维护，这里只提供设置项 */

import type { MessageKey } from "@/i18n";

export interface ContainerStyleOption {
  file: string;
  nameKey: MessageKey;
  /** 仅 Windows 提供，Linux 暂不支持创造界面 */
  windowsOnly?: boolean;
}

const ALL_STYLES: ContainerStyleOption[] = [
  { file: "anvil.png", nameKey: "inventoryStyle.anvil" },
  { file: "beacon.png", nameKey: "inventoryStyle.beacon" },
  { file: "blast_furnace.png", nameKey: "inventoryStyle.blastFurnace" },
  { file: "brewing_stand.png", nameKey: "inventoryStyle.brewingStand" },
  { file: "cartography_table.png", nameKey: "inventoryStyle.cartographyTable" },
  { file: "crafter.png", nameKey: "inventoryStyle.crafter" },
  { file: "crafting_table.png", nameKey: "inventoryStyle.craftingTable" },
  { file: "dispenser.png", nameKey: "inventoryStyle.dispenser" },
  { file: "enchanting_table.png", nameKey: "inventoryStyle.enchantingTable" },
  { file: "furnace.png", nameKey: "inventoryStyle.furnace" },
  { file: "generic_54.png", nameKey: "inventoryStyle.largeChest" },
  { file: "grindstone.png", nameKey: "inventoryStyle.grindstone" },
  { file: "hopper.png", nameKey: "inventoryStyle.hopper" },
  { file: "horse.png", nameKey: "inventoryStyle.horse" },
  { file: "inventory.png", nameKey: "inventoryStyle.inventory" },
  { file: "loom.png", nameKey: "inventoryStyle.loom" },
  { file: "nautilus.png", nameKey: "inventoryStyle.nautilus" },
  { file: "shulker_box.png", nameKey: "inventoryStyle.shulkerBox" },
  { file: "smithing.png", nameKey: "inventoryStyle.smithing" },
  { file: "smoker.png", nameKey: "inventoryStyle.smoker" },
  { file: "stonecutter.png", nameKey: "inventoryStyle.stonecutter" },
  { file: "villager.png", nameKey: "inventoryStyle.villager" },
  { file: "creative_inventory/tab_inventory.png", nameKey: "inventoryStyle.creative", windowsOnly: true },
];

const WINDOWS = typeof navigator === "undefined" || /Windows/i.test(navigator.userAgent);

export const CONTAINER_STYLES = ALL_STYLES.filter((style) => !style.windowsOnly || WINDOWS);
