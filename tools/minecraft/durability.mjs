// 由 26.3 数据目录生成物品耐久与修复材料：工具/护甲材料表、特殊物品、repairs_* 标签。
// 用法：node tools/minecraft/durability.mjs --data <版本目录>/data [--out <file>]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../..");
const args = process.argv.slice(2);
function arg(name, fallback) {
  const index = args.indexOf(`--${name}`);
  return index >= 0 ? args[index + 1] : fallback;
}
const data = path.resolve(arg("data", process.env.MC_DATA));
if (!fs.existsSync(data)) {
  console.error("缺少 --data（26.3 版本目录，包含 data/minecraft）");
  process.exit(1);
}
const out = path.resolve(
  arg("out", path.join(repo, "apps/desktop/src-tauri/src/hud/item/data/durability.json"))
);

const toolCache = new Map();
function resolveTag(raw) {
  const key = raw.replace(/^#/, "");
  if (toolCache.has(key)) return toolCache.get(key);
  const [namespace, name] = key.split(":");
  const file = path.join(data, "data/minecraft/tags/item", `${namespace === "minecraft" ? name : `${namespace}/${name}`}.json`);
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  const values = [];
  for (const value of json.values) {
    const entry = typeof value === "string" ? value : value.id;
    if (entry.startsWith("#")) values.push(...resolveTag(entry));
    else values.push(entry.startsWith("minecraft:") ? entry : `minecraft:${entry}`);
  }
  toolCache.set(key, values);
  return values;
}

function repair(tag) {
  return tag ? resolveTag(tag) : [];
}

// ToolMaterial：26.3 ToolMaterial.java
const TOOL = {
  wooden: { durability: 59, repair: "#minecraft:wooden_tool_materials" },
  stone: { durability: 131, repair: "#minecraft:stone_tool_materials" },
  copper: { durability: 190, repair: "#minecraft:copper_tool_materials" },
  iron: { durability: 250, repair: "#minecraft:iron_tool_materials" },
  golden: { durability: 32, repair: "#minecraft:gold_tool_materials" },
  diamond: { durability: 1561, repair: "#minecraft:diamond_tool_materials" },
  netherite: { durability: 2031, repair: "#minecraft:netherite_tool_materials" }
};
const KINDS = ["sword", "pickaxe", "axe", "shovel", "hoe", "spear"];

// ArmorMaterial 耐久倍率与 ArmorType 部位单位：26.3 ArmorMaterials.java / ArmorType.java
const ARMOR = {
  leather: { durability: 5, repair: "#minecraft:repairs_leather_armor" },
  copper: { durability: 11, repair: "#minecraft:repairs_copper_armor" },
  chainmail: { durability: 15, repair: "#minecraft:repairs_chain_armor" },
  iron: { durability: 15, repair: "#minecraft:repairs_iron_armor" },
  golden: { durability: 7, repair: "#minecraft:repairs_gold_armor" },
  diamond: { durability: 33, repair: "#minecraft:repairs_diamond_armor" },
  netherite: { durability: 37, repair: "#minecraft:repairs_netherite_armor" }
};
const UNIT = { helmet: 11, chestplate: 16, leggings: 15, boots: 13 };

// 显式 durability 与 repairable：26.3 Items.java
const SPECIAL = {
  "minecraft:elytra": { maxDamage: 432, repair: ["minecraft:phantom_membrane"] },
  "minecraft:mace": { maxDamage: 500, repair: ["minecraft:breeze_rod"] },
  "minecraft:shield": { maxDamage: 336, repair: repair("#minecraft:wooden_tool_materials") },
  "minecraft:bow": { maxDamage: 384 },
  "minecraft:crossbow": { maxDamage: 465 },
  "minecraft:trident": { maxDamage: 250 },
  "minecraft:fishing_rod": { maxDamage: 64 },
  "minecraft:flint_and_steel": { maxDamage: 64 },
  "minecraft:shears": { maxDamage: 238 },
  "minecraft:brush": { maxDamage: 64 },
  "minecraft:carrot_on_a_stick": { maxDamage: 25 },
  "minecraft:warped_fungus_on_a_stick": { maxDamage: 100 },
  "minecraft:turtle_helmet": { maxDamage: 275, repair: repair("#minecraft:repairs_turtle_helmet") },
  "minecraft:wolf_armor": { maxDamage: 64, repair: repair("#minecraft:repairs_wolf_armor") }
};

const items = {};
for (const [material, entry] of Object.entries(TOOL)) {
  for (const kind of KINDS) {
    items[`minecraft:${material}_${kind}`] = {
      maxDamage: entry.durability,
      repair: repair(entry.repair)
    };
  }
}
for (const [material, entry] of Object.entries(ARMOR)) {
  for (const [piece, unit] of Object.entries(UNIT)) {
    items[`minecraft:${material}_${piece}`] = {
      maxDamage: entry.durability * unit,
      repair: repair(entry.repair)
    };
  }
}
Object.assign(items, SPECIAL);

fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify(items, null, 2)}\n`);
console.log(`items ${Object.keys(items).length} -> ${out}`);
