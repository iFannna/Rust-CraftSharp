// 由 26.3 版本目录生成合成配方：有序、无序与转化配方，标签展开为物品 id。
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
let skipped = 0;

function hasComponents(result) {
  return result && Object.keys(result).some((key) => key !== "id" && key !== "count");
}

function collect(file) {
  const json = JSON.parse(fs.readFileSync(file, "utf8"));
  if (!json.result || !json.result.id || hasComponents(json.result)) {
    if (json.type.startsWith("minecraft:crafting")) skipped++;
    return;
  }
  const result = itemId(norm(json.result.id));
  const count = json.result.count ?? 1;
  switch (json.type) {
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
      shaped.push({ p: pattern, k: key, r: result, c: count });
      break;
    }
    case "minecraft:crafting_shapeless": {
      const list = json.ingredients.map((value) => ingredientId(ingredient(value)));
      shapeless.push({ g: list, r: result, c: count });
      break;
    }
    case "minecraft:crafting_transmute": {
      if (json.material_count || json.add_material_count_to_result) {
        skipped++;
        break;
      }
      transmute.push({
        i: ingredientId(ingredient(json.input)),
        m: ingredientId(ingredient(json.material)),
        r: result,
      });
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

const json = { items, ingredients, shaped, shapeless, transmute };
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify(json)}\n`);

console.log(`shaped: ${shaped.length}`);
console.log(`shapeless: ${shapeless.length}`);
console.log(`transmute: ${transmute.length}`);
console.log(`items: ${items.length}, ingredients: ${ingredients.length}`);
console.log(`skipped: ${skipped}`);
console.log(`size: ${(fs.statSync(out).size / 1024).toFixed(1)} KiB`);
