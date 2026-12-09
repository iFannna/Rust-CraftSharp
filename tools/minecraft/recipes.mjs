// 由 26.3 版本目录生成全部配方数据：合成、烹饪、切石、锻造、酿造与染料表。
// 用法：node tools/minecraft/recipes.mjs --data <版本目录> [--out <file>]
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
  arg("out", path.join(repo, "apps/desktop/src-tauri/src/hud/item/data/recipes.json"))
);

function norm(id) {
  return id.includes(":") ? id : `minecraft:${id}`;
}

const tagCache = new Map();
function itemTag(raw) {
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
    if (entry.startsWith("#")) values.push(...itemTag(entry));
    else values.push(norm(entry));
  }
  tagCache.set(key, values);
  return values;
}

function ingredient(value) {
  if (Array.isArray(value)) return value.flatMap(ingredient);
  if (typeof value === "string") return value.startsWith("#") ? itemTag(value) : [norm(value)];
  if (value && typeof value === "object") {
    if (value.tag) return itemTag(value.tag);
    if (value.item) return [norm(value.item)];
    if (value.items) return value.items.flatMap(ingredient);
  }
  return [];
}

// 与 ShapedRecipePattern.shrink 一致：去掉整行的空白与外圈空列，内部空格保留
function firstNonEmpty(line) {
  let index = 0;
  while (index < line.length && line[index] === " ") index++;
  return index;
}

function lastNonEmpty(line) {
  let index = line.length - 1;
  while (index >= 0 && line[index] === " ") index--;
  return index;
}

function shrink(pattern) {
  let left = Infinity;
  let right = 0;
  let top = 0;
  let bottom = 0;
  pattern.forEach((line, index) => {
    left = Math.min(left, firstNonEmpty(line));
    const last = lastNonEmpty(line);
    right = Math.max(right, last);
    if (last < 0) {
      if (top === index) top++;
      bottom++;
    } else {
      bottom = 0;
    }
  });
  if (pattern.length === bottom) return [];
  const rows = [];
  for (let line = 0; line < pattern.length - bottom - top; line++) {
    rows.push(pattern[line + top].substring(left, right + 1));
  }
  return rows;
}

const items = [];
const itemIndex = new Map();
function itemId(id) {
  if (!itemIndex.has(id)) {
    itemIndex.set(id, items.length);
    items.push(id);
  }
  return itemIndex.get(id);
}

const ingredients = [];
const ingredientIndex = new Map();
function ingredientId(list) {
  const ids = [...new Set(list)].sort();
  if (ids.length === 0) {
    console.error("原料为空");
    process.exit(1);
  }
  const key = ids.join("\n");
  if (!ingredientIndex.has(key)) {
    ingredientIndex.set(key, ingredients.length);
    ingredients.push(ids.map(itemId));
  }
  return ingredientIndex.get(key);
}

const shaped = [];
const shapeless = [];
const transmute = [];
const dye = [];
const imbue = [];
const decorated = [];
const cooking = [];
const cutting = [];
const transform = [];
const trim = [];
const brewing = [];
const mapCloning = [];
let skipped = 0;

function resultOf(value) {
  return value && value.id && [...Object.keys(value)].every((key) => ["id", "count"].includes(key) || key === "components");
}

function collect(file) {
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  const type = json.type;
  if (type === "minecraft:brewing") {
    const potion = json.input.potion_contents?.potions ?? json.input.potion_contents?.potion;
    const output = json.output.components?.["minecraft:potion_contents"]?.potion;
    if (!potion || !output) {
      skipped++;
      return;
    }
    brewing.push([
      itemId(norm(json.input.item)),
      norm(potion),
      ingredientId(ingredient(json.reagent)),
      itemId(norm(json.output.id)),
      norm(output),
    ]);
    return;
  }
  if (type === "minecraft:smithing_trim") {
    trim.push([
      ingredientId(ingredient(json.template)),
      ingredientId(ingredient(json.base)),
      ingredientId(ingredient(json.addition)),
      norm(json.pattern),
    ]);
    return;
  }
  if (type === "minecraft:crafting_transmute" && json.add_material_count_to_result) {
    mapCloning.push([ingredientId(ingredient(json.input)), ingredientId(ingredient(json.material))]);
    return;
  }
  if (!json.result || !json.result.id) {
    if (type.startsWith("minecraft:crafting")) skipped++;
    return;
  }
  const extra = json.result.components ? Object.keys(json.result.components) : [];
  const stew = extra.length === 1 && extra[0] === "minecraft:suspicious_stew_effects"
    ? json.result.components["minecraft:suspicious_stew_effects"].map((effect) => ({
        id: effect.id,
        duration: effect.duration,
      }))
    : null;
  if (extra.length && !stew) {
    skipped++;
    return;
  }
  const result = itemId(norm(json.result.id));
  const count = json.result.count ?? 1;
  const components = stew ? { effects: stew } : undefined;
  // 合成书页签：building 0、equipment 1、misc 2、redstone 3
  const category = { building: 0, equipment: 1, misc: 2, redstone: 3 }[json.category ?? "misc"] ?? 2;
  const group = json.group ? { q: json.group } : {};
  switch (type) {
    case "minecraft:crafting_shaped": {
      const pattern = shrink(json.pattern);
      if (pattern.length === 0) {
        console.error(`空图案 ${file}`);
        process.exit(1);
      }
      const key = {};
      for (const [symbol, value] of Object.entries(json.key)) {
        if (symbol === " ") continue;
        key[symbol] = ingredientId(ingredient(value));
      }
      shaped.push({ p: pattern, k: key, r: result, c: count, t: category, ...group, ...(components ? { x: components } : {}) });
      break;
    }
    case "minecraft:crafting_shapeless": {
      const list = json.ingredients.map((value) => ingredientId(ingredient(value)));
      shapeless.push({ g: list, r: result, c: count, t: category, ...group, ...(components ? { x: components } : {}) });
      break;
    }
    case "minecraft:crafting_transmute": {
      if (!json.material_count) {
        transmute.push({
          i: ingredientId(ingredient(json.input)),
          m: ingredientId(ingredient(json.material)),
          r: result,
        });
      } else {
        skipped++;
      }
      break;
    }
    case "minecraft:crafting_dye": {
      dye.push([ingredientId(ingredient(json.target)), ingredientId(ingredient(json.dye)), result]);
      break;
    }
    case "minecraft:crafting_imbue": {
      imbue.push({
        s: ingredientId(ingredient(json.source)),
        m: ingredientId(ingredient(json.material)),
        r: result,
        c: count,
      });
      break;
    }
    case "minecraft:crafting_decorated_pot": {
      decorated.push(ingredientId(ingredient(json.front)));
      break;
    }
    case "minecraft:smelting":
    case "minecraft:blasting":
    case "minecraft:smoking":
    case "minecraft:campfire_cooking": {
      const kind = { "minecraft:smelting": 0, "minecraft:blasting": 1, "minecraft:smoking": 2, "minecraft:campfire_cooking": 3 }[type];
      cooking.push([kind, ingredientId(ingredient(json.ingredient)), result, count, json.cookingtime ?? 200]);
      break;
    }
    case "minecraft:stonecutting": {
      cutting.push([ingredientId(ingredient(json.ingredient)), result, count]);
      break;
    }
    case "minecraft:smithing_transform": {
      transform.push([
        ingredientId(ingredient(json.template)),
        ingredientId(ingredient(json.base)),
        ingredientId(ingredient(json.addition)),
        result,
      ]);
      break;
    }
    default:
      skipped++;
  }
}

const recipeDir = path.join(data, "recipe");
const files = fs
  .readdirSync(recipeDir, { recursive: true })
  .filter((name) => name.endsWith(".json"))
  .sort();
for (const name of files) collect(path.join(recipeDir, name));

// ---- 染料：DyeColor 的扩散色与烟花色 ----
function read(file) {
  return fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
}
const java = (name) => read(path.join(root, `net/minecraft/${name}`));
const dyeJson = [];
const dyeSource = java("world/item/DyeColor.java");
for (const match of dyeSource.matchAll(/\w+\(\d+, "(\w+)", (\d+), MapColor\.\w+, MapColor\.\w+, (\d+), (\d+)\)/g)) {
  dyeJson.push([match[1], Number(match[3]), Number(match[2])]);
}

// ---- 药水注册顺序 ----
const potions = [];
for (const match of java("world/item/alchemy/PotionIds.java").matchAll(/register\("(\w+)"\)/g)) {
  potions.push(norm(match[1]));
}

// ---- 燃料燃烧时间：Items.java 的 cookingFuel 声明与 ContextIntProviders 注册 ----
const burnTimes = new Map();
for (const match of java("world/level/storage/loot/providers/number/ints/ContextIntProviders.java").matchAll(/register\((COOKING_TIME_\w+), cooking\([^;]*?,\s*(\d+)\)\);/g)) {
  burnTimes.set(match[1], Number(match[2]));
}
const fuels = {};
const itemsSource = java("world/item/Items.java");
for (const chunk of itemsSource.split("public static final Item ")) {
  const fuel = chunk.match(/cookingFuel\(ContextIntProviders\.(COOKING_TIME_\w+)\)/);
  if (!fuel) continue;
  const id = chunk.match(/(?:Block)?ItemIds\.([A-Z0-9_]+)/);
  if (!id) continue;
  const ticks = burnTimes.get(fuel[1]);
  if (ticks) fuels[`minecraft:${id[1].toLowerCase()}`] = ticks;
}

// ---- 旗帜图案：图案物品到图案列表，以及无需物品的基础图案 ----
const banners = {};
for (const chunk of itemsSource.split("public static final Item ")) {
  const item = chunk.match(/ItemIds\.([A-Z0-9_]+),/);
  const pattern = chunk.match(/PATTERN_ITEM_([A-Z0-9_]+)/);
  if (!item || !pattern) continue;
  const file = path.join(data, "tags/banner_pattern/pattern_item", `${pattern[1].toLowerCase()}.json`);
  if (!fs.existsSync(file)) continue;
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  banners[`minecraft:${item[1].toLowerCase()}`] = json.values
    .map((value) => (typeof value === "string" ? value : value.id))
    .map(norm);
}
const basePatterns = JSON.parse(
  fs.readFileSync(path.join(data, "tags/banner_pattern/no_item_required.json"), "utf8")
).values.map((value) => norm(typeof value === "string" ? value : value.id));

const json = {
  items,
  ingredients,
  shaped,
  shapeless,
  transmute,
  dye,
  imbue,
  decorated,
  cooking,
  cutting,
  transform,
  trim,
  brewing,
  map_cloning: mapCloning,
  dyes: dyeJson,
  potions,
  fuels,
  banners,
  base_patterns: basePatterns,
};
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify(json)}\n`);

console.log(`shaped: ${shaped.length}`);
console.log(`shapeless: ${shapeless.length}`);
console.log(`transmute: ${transmute.length}`);
console.log(`dye: ${dye.length}, imbue: ${imbue.length}, pot: ${decorated.length}`);
console.log(`cooking: ${cooking.length}, cutting: ${cutting.length}`);
console.log(`smithing: ${transform.length} transform, ${trim.length} trim`);
console.log(`brewing: ${brewing.length}, map_cloning: ${mapCloning.length}`);
console.log(`potions: ${potions.length}, dyes: ${dyeJson.length}, fuels: ${Object.keys(fuels).length}, banners: ${Object.keys(banners).length}`);
console.log(`items: ${items.length}, ingredients: ${ingredients.length}, skipped: ${skipped}`);
console.log(`size: ${(fs.statSync(out).size / 1024).toFixed(1)} KiB`);
