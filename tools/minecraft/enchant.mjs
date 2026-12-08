// 由 26.3 数据目录生成附魔数据：全部附魔定义（含宝箱词条）、诅咒、铁砧费用与物品位集。
// 用法：node tools/minecraft/enchant.mjs --data <版本目录>/data [--out <file>]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../..");
const dataArg = process.argv.includes("--data") ? process.argv[process.argv.indexOf("--data") + 1] : process.env.MC_DATA;
if (!dataArg || !fs.existsSync(dataArg)) {
  console.error("缺少 --data（26.3 版本目录，包含 data/minecraft 与 assets/minecraft）");
  process.exit(1);
}
const data = path.resolve(dataArg);
const out = path.resolve(
  process.argv.includes("--out")
    ? process.argv[process.argv.indexOf("--out") + 1]
    : path.join(repo, "apps/desktop/src-tauri/src/hud/inventory/enchant/data/enchant.json")
);

const NAMES = {
  aqua_affinity: ["Aqua Affinity", "水下速掘"],
  bane_of_arthropods: ["Bane of Arthropods", "节肢杀手"],
  binding_curse: ["Curse of Binding", "绑定诅咒"],
  blast_protection: ["Blast Protection", "爆炸保护"],
  breach: ["Breach", "破甲"],
  channeling: ["Channeling", "引雷"],
  density: ["Density", "致密"],
  depth_strider: ["Depth Strider", "深海探索者"],
  efficiency: ["Efficiency", "效率"],
  feather_falling: ["Feather Falling", "摔落缓冲"],
  fire_aspect: ["Fire Aspect", "火焰附加"],
  fire_protection: ["Fire Protection", "火焰保护"],
  flame: ["Flame", "火矢"],
  fortune: ["Fortune", "时运"],
  frost_walker: ["Frost Walker", "冰霜行者"],
  impaling: ["Impaling", "穿刺"],
  infinity: ["Infinity", "无限"],
  knockback: ["Knockback", "击退"],
  looting: ["Looting", "抢夺"],
  loyalty: ["Loyalty", "忠诚"],
  luck_of_the_sea: ["Luck of the Sea", "海之眷顾"],
  lunge: ["Lunge", "突进"],
  lure: ["Lure", "饵钓"],
  mending: ["Mending", "经验修补"],
  multishot: ["Multishot", "多重射击"],
  piercing: ["Piercing", "穿透"],
  power: ["Power", "力量"],
  projectile_protection: ["Projectile Protection", "弹射物保护"],
  protection: ["Protection", "保护"],
  punch: ["Punch", "冲击"],
  quick_charge: ["Quick Charge", "快速装填"],
  respiration: ["Respiration", "水下呼吸"],
  riptide: ["Riptide", "激流"],
  sharpness: ["Sharpness", "锋利"],
  silk_touch: ["Silk Touch", "精准采集"],
  smite: ["Smite", "亡灵杀手"],
  soul_speed: ["Soul Speed", "灵魂疾行"],
  sweeping_edge: ["Sweeping Edge", "横扫之刃"],
  swift_sneak: ["Swift Sneak", "迅捷潜行"],
  thorns: ["Thorns", "荆棘"],
  unbreaking: ["Unbreaking", "耐久"],
  vanishing_curse: ["Curse of Vanishing", "消失诅咒"],
  wind_burst: ["Wind Burst", "风爆"]
};

// 物品 Enchantable 组件值，来自 26.3 ArmorMaterials / ToolMaterial 与 Items.java 的显式声明。
const ARMOR = { leather: 15, copper: 8, chainmail: 12, iron: 9, golden: 25, diamond: 10, netherite: 15 };
const TOOL = { wooden: 15, stone: 5, copper: 13, iron: 14, golden: 22, diamond: 10, netherite: 15 };
const enchantability = {};
for (const [material, value] of Object.entries(ARMOR)) {
  for (const piece of ["helmet", "chestplate", "leggings", "boots"]) {
    enchantability[`minecraft:${material}_${piece}`] = value;
  }
}
enchantability["minecraft:turtle_helmet"] = 9;
for (const [material, value] of Object.entries(TOOL)) {
  for (const kind of ["sword", "pickaxe", "axe", "shovel", "hoe", "spear"]) {
    enchantability[`minecraft:${material}_${kind}`] = value;
  }
}
Object.assign(enchantability, {
  "minecraft:bow": 1,
  "minecraft:book": 1,
  "minecraft:fishing_rod": 1,
  "minecraft:crossbow": 1,
  "minecraft:trident": 1,
  "minecraft:mace": 15
});

const tagCache = new Map();
const itemTagCache = new Map();

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(data, rel), "utf8"));
}

function resolveTag(raw) {
  if (tagCache.has(raw)) return tagCache.get(raw);
  const [namespace, name] = raw.replace(/^#/, "").split(":");
  const id = namespace === "minecraft" ? name : `${namespace}/${name}`;
  const file = path.join("data/minecraft/tags/item", `${id}.json`);
  if (!fs.existsSync(path.join(data, file))) throw new Error(`未知物品标签 ${raw}`);
  const json = readJson(file);
  const values = [];
  for (const value of json.values) {
    const entry = typeof value === "string" ? value : value.id;
    if (entry.startsWith("#")) values.push(...resolveTag(entry));
    else values.push(entry.startsWith("minecraft:") ? entry : `minecraft:${entry}`);
  }
  tagCache.set(raw, values);
  return values;
}

function itemTag(pathName) {
  const values = resolveTag(`#minecraft:${pathName}`);
  return new Set(values);
}

const tableTag = readJson("data/minecraft/tags/enchantment/in_enchanting_table.json");
const tableIds = [];
for (const value of tableTag.values) {
  tableIds.push(...(value.startsWith("#") ? resolveEnchantTag(value) : [value.replace(/^minecraft:/, "")]));
}
const curseIds = readJson("data/minecraft/tags/enchantment/curse.json").values.map((value) =>
  value.replace(/^minecraft:/, "")
);
const ids = [...tableIds, ...curseIds.filter((id) => !tableIds.includes(id))];
// 附魔台与诅咒之外的宝箱词条也要收录：创造物品栏的附魔书按名称还原时依赖同一份表
const known = new Set(ids);
for (const file of fs.readdirSync(path.join(data, "data/minecraft/enchantment")).sort()) {
  if (file.endsWith(".json") && !known.has(file.replace(/\.json$/, ""))) {
    ids.push(file.replace(/\.json$/, ""));
  }
}

function resolveEnchantTag(raw) {
  const result = [];
  const id = raw.replace(/^#/, "").replace(/^minecraft:/, "");
  const json = JSON.parse(fs.readFileSync(path.join(data, "data/minecraft/tags/enchantment", `${id}.json`), "utf8"));
  for (const value of json.values) {
    result.push(...(value.startsWith("#") ? resolveEnchantTag(value) : [value.replace(/^minecraft:/, "")]));
  }
  return result;
}

const enchantments = [];
for (const id of ids) {
  const json = readJson(`data/minecraft/enchantment/${id}.json`);
  const [en, zh] = NAMES[id];
  const supported = itemTag(json.supported_items.replace(/^#minecraft:/, ""));
  const primary = json.primary_items ? itemTag(json.primary_items.replace(/^#minecraft:/, "")) : null;
  const exclusive = new Set();
  if (json.exclusive_set) {
    for (const member of resolveEnchantTag(json.exclusive_set)) exclusive.add(member);
  }
  enchantments.push({
    id: `minecraft:${id}`,
    en,
    zh,
    weight: json.weight,
    maxLevel: json.max_level,
    min: [json.min_cost.base, json.min_cost.per_level_above_first],
    max: [json.max_cost.base, json.max_cost.per_level_above_first],
    anvilCost: json.anvil_cost,
    curse: curseIds.includes(id),
    table: tableIds.includes(id),
    exclusive,
    supported,
    primary
  });
}

for (const enchantment of enchantments) {
  let mask = 0n;
  for (const member of enchantment.exclusive) {
    const other = enchantments.findIndex((entry) => entry.id === `minecraft:${member}`);
    if (other >= 0) mask |= 1n << BigInt(other);
  }
  enchantment.exclusiveMask = Number(mask);
}

const items = {};
for (const [id, ench] of Object.entries(enchantability)) {
  let mask = 0n;
  for (let index = 0; index < enchantments.length; index += 1) {
    const entry = enchantments[index];
    const supported = entry.supported.has(id);
    const primary = entry.primary ? entry.primary.has(id) : supported;
    if (entry.table && (id === "minecraft:book" || (supported && primary))) mask |= 1n << BigInt(index);
  }
  items[id] = { ench, book: id === "minecraft:book", mask: Number(mask) };
}

const payload = {
  enchantments: enchantments.map(({ id, en, zh, weight, maxLevel, min, max, anvilCost, curse, exclusiveMask }) => ({
    id,
    en,
    zh,
    weight,
    maxLevel,
    min,
    max,
    anvilCost,
    curse,
    exclusive: exclusiveMask
  })),
  items
};
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify(payload, null, 2)}\n`);
console.log(`enchantments ${payload.enchantments.length}, items ${Object.keys(items).length} -> ${out}`);
