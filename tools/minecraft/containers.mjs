// 由 26.3 版本目录生成容器快捷移动所需的物品集合：燃料、熔炼/切割/锻造输入、酿造集合与相关标签。
// 用法：node tools/minecraft/containers.mjs --data <版本目录> [--out <file>]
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

let root = path.resolve(arg("data", process.env.MC_DATA));
if (!fs.existsSync(path.join(root, "data/minecraft")) && fs.existsSync(path.join(root, "minecraft"))) {
  root = path.dirname(root);
}
const data = path.join(root, "data/minecraft");
if (!fs.existsSync(data)) {
  console.error("缺少 --data（26.3 版本目录，包含 data/minecraft）");
  process.exit(1);
}
const out = path.resolve(
  arg("out", path.join(repo, "apps/desktop/src-tauri/src/hud/item/data/containers.json"))
);

function norm(id) {
  return id.includes(":") ? id : `minecraft:${id}`;
}

const tagCache = new Map();
function resolveTag(raw) {
  const key = raw.replace(/^#/, "");
  if (tagCache.has(key)) return tagCache.get(key);
  const [namespace, name] = key.split(":");
  const file = path.join(data, "tags/item", namespace === "minecraft" ? `${name}.json` : `${namespace}/${name}.json`);
  if (!fs.existsSync(file)) {
    console.error(`缺少物品标签 ${raw}`);
    process.exit(1);
  }
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  const values = [];
  for (const value of json.values) {
    const entry = typeof value === "string" ? value : value.id;
    if (entry.startsWith("#")) values.push(...resolveTag(entry));
    else values.push(norm(entry));
  }
  tagCache.set(key, values);
  return values;
}

function ingredient(value) {
  if (Array.isArray(value)) return value.flatMap(ingredient);
  if (typeof value === "string") return value.startsWith("#") ? resolveTag(value) : [norm(value)];
  if (value && typeof value === "object") {
    if (value.tag) return resolveTag(value.tag);
    if (value.item) return [norm(value.item)];
    if (value.items) return value.items.flatMap(ingredient);
  }
  return [];
}

function collect(name, target) {
  for (const value of resolveTag(`#minecraft:${name}`)) target.add(value);
}

const sets = {
  fuel: new Set(),
  smelting: new Set(),
  blasting: new Set(),
  smoking: new Set(),
  stonecutting: new Set(),
  smithing_template: new Set(),
  smithing_base: new Set(),
  smithing_addition: new Set(),
  brewing_fuel: new Set(),
  brewing_reagent: new Set()
};

// ---- 配方：熔炼、切割、锻造与酿造 ----
const recipeDir = path.join(data, "recipe");
for (const name of fs.readdirSync(recipeDir, { recursive: true })) {
  if (!name.endsWith(".json")) continue;
  const json = JSON.parse(fs.readFileSync(path.join(recipeDir, name), "utf8"));
  switch (json.type) {
    case "minecraft:smelting":
      for (const id of ingredient(json.ingredient)) sets.smelting.add(id);
      break;
    case "minecraft:blasting":
      for (const id of ingredient(json.ingredient)) sets.blasting.add(id);
      break;
    case "minecraft:smoking":
      for (const id of ingredient(json.ingredient)) sets.smoking.add(id);
      break;
    case "minecraft:stonecutting":
      for (const id of ingredient(json.ingredient)) sets.stonecutting.add(id);
      break;
    case "minecraft:brewing":
      for (const id of ingredient(json.reagent)) sets.brewing_reagent.add(id);
      break;
    default:
      if (typeof json.type === "string" && json.type.startsWith("minecraft:smithing")) {
        for (const id of ingredient(json.template)) sets.smithing_template.add(id);
        for (const id of ingredient(json.base)) sets.smithing_base.add(id);
        for (const id of ingredient(json.addition)) sets.smithing_addition.add(id);
      }
  }
}

// ---- 物品标签 ----
const tags = {
  beacon_payment: "beacon_payment_items",
  banners: "banners",
  loom_dyes: "loom_dyes",
  loom_patterns: "loom_patterns",
  potion_inputs: "brewing_potion_inputs"
};
const tagSets = {};
for (const [key, name] of Object.entries(tags)) {
  const set = new Set();
  collect(name, set);
  tagSets[key] = set;
}

// ---- 燃料：Items.java 的 cookingFuel/brewingFuel 声明 ----
const itemsJava = path.join(root, "net/minecraft/world/item/Items.java");
if (!fs.existsSync(itemsJava)) {
  console.error("缺少 Items.java（版本目录需要包含反编译源码）");
  process.exit(1);
}
const java = fs.readFileSync(itemsJava, "utf8");
for (const chunk of java.split("public static final Item ")) {
  const cooking = chunk.includes("cookingFuel(");
  const brewing = chunk.includes("brewingFuel(");
  if (!cooking && !brewing) continue;
  const match = chunk.match(/(?:Block)?ItemIds\.([A-Z0-9_]+)/);
  if (!match) continue;
  const id = `minecraft:${match[1].toLowerCase()}`;
  if (cooking) sets.fuel.add(id);
  if (brewing) sets.brewing_fuel.add(id);
}

const json = {};
for (const [key, set] of Object.entries(sets)) json[key] = [...set].sort();
for (const [key, set] of Object.entries(tagSets)) json[key] = [...set].sort();
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify(json, null, 2)}\n`);

for (const [key, value] of Object.entries(json)) {
  console.log(`${key}: ${value.length}`);
}
