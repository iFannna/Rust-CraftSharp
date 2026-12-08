// 从仓库资源重建运行时 items 图集坐标（与 26.3 Stitcher 一致），用于附魔光效相位。
// 用法：node tools/minecraft/atlas.mjs [--out <file>]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../..");
const assets = path.join(repo, "assets/minecraft");
const out = path.resolve(
  process.argv.includes("--out")
    ? process.argv[process.argv.indexOf("--out") + 1]
    : path.join(repo, "apps/desktop/src-tauri/src/hud/item/icons/data/atlas.json")
);

// 原版 AtlasManager：items 图集不生成 mipmap，anisotropy 取 1，故 padding 为 1。
const PADDING = 1;
const MAX_SIZE = 16384;

function pngSize(file) {
  const bytes = fs.readFileSync(file);
  return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
}

function walk(dir, rel, out) {
  if (!fs.existsSync(dir)) return;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    const next = rel ? `${rel}/${entry.name}` : entry.name;
    if (entry.isDirectory()) walk(full, next, out);
    else if (entry.name.endsWith(".png")) out.push(next.slice(0, -4));
  }
}

// ---- 图集精灵清单（与 assets/minecraft/atlases/items.json 对应） ----
const atlas = JSON.parse(fs.readFileSync(path.join(assets, "atlases/items.json"), "utf8"));
const sprites = [];
for (const source of atlas.sources) {
  if (source.type === "minecraft:directory") {
    const names = [];
    walk(path.join(assets, "textures", source.source), "", names);
    const prefix = source.prefix ?? "";
    for (const name of names) {
      const [w, h] = pngSize(path.join(assets, "textures", source.source, `${name}.png`));
      sprites.push({ name: `minecraft:${prefix}${name}`, w, h });
    }
  } else if (source.type === "minecraft:paletted_permutations") {
    const separator = source.separator ?? "_";
    for (const raw of source.textures) {
      const id = raw.replace(/^minecraft:/, "");
      const [w, h] = pngSize(path.join(assets, "textures", `${id}.png`));
      for (const suffix of Object.keys(source.permutations)) {
        sprites.push({ name: `minecraft:${id}${separator}${suffix}`, w, h });
      }
    }
  }
}

// ---- Stitcher（26.3 Stitcher.java：Holder 排序 + Region 递归切分 + 2 次幂扩张） ----
class Region {
  constructor(x, y, w, h) {
    this.x = x;
    this.y = y;
    this.w = w;
    this.h = h;
    this.sub = null;
    this.holder = null;
  }
  add(holder) {
    if (this.holder) return false;
    const { w, h } = holder;
    if (w > this.w || h > this.h) return false;
    if (w === this.w && h === this.h) {
      this.holder = holder;
      return true;
    }
    if (!this.sub) {
      this.sub = [new Region(this.x, this.y, w, h)];
      const spareW = this.w - w;
      const spareH = this.h - h;
      if (spareW > 0 && spareH > 0) {
        const right = Math.max(this.h, spareW);
        const bottom = Math.max(this.w, spareH);
        if (right >= bottom) {
          this.sub.push(new Region(this.x, this.y + h, w, spareH));
          this.sub.push(new Region(this.x + w, this.y, spareW, this.h));
        } else {
          this.sub.push(new Region(this.x + w, this.y, spareW, h));
          this.sub.push(new Region(this.x, this.y + h, this.w, spareH));
        }
      } else if (spareW === 0) {
        this.sub.push(new Region(this.x, this.y + h, w, spareH));
      } else if (spareH === 0) {
        this.sub.push(new Region(this.x + w, this.y, spareW, h));
      }
    }
    return this.sub.some((slot) => slot.add(holder));
  }
  walk(result) {
    if (this.holder) result.set(this.holder.name, [this.x, this.y]);
    else if (this.sub) for (const slot of this.sub) slot.walk(result);
  }
}

function pow2(value) {
  let size = 1;
  while (size < value) size <<= 1;
  return size;
}

const holders = sprites.map((sprite) => ({
  name: sprite.name,
  w: sprite.w + PADDING * 2,
  h: sprite.h + PADDING * 2
}));
holders.sort((a, b) => b.h - a.h || b.w - a.w || (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));

const storage = [];
let storageX = 0;
let storageY = 0;

function expand(holder) {
  const curX = pow2(storageX);
  const curY = pow2(storageY);
  const nextX = pow2(storageX + holder.w);
  const nextY = pow2(storageY + holder.h);
  const canX = nextX <= MAX_SIZE;
  const canY = nextY <= MAX_SIZE;
  if (!canX && !canY) return false;
  const willX = canX && curX !== nextX;
  const willY = canY && curY !== nextY;
  const growX = willX !== willY ? willX : canX && curX <= curY;
  let slot;
  if (growX) {
    if (storageY === 0) storageY = nextY;
    slot = new Region(storageX, 0, nextX - storageX, storageY);
    storageX = nextX;
  } else {
    slot = new Region(0, storageY, storageX, nextY - storageY);
    storageY = nextY;
  }
  slot.add(holder);
  storage.push(slot);
  return true;
}

for (const holder of holders) {
  if (!storage.some((slot) => slot.add(holder)) && !expand(holder)) {
    throw new Error(`无法放入图集：${holder.name}`);
  }
}
const positions = new Map();
for (const slot of storage) slot.walk(positions);

// ---- 物品模型主层贴图 ----
const modelCache = new Map();
function modelTextures(id) {
  if (modelCache.has(id)) return modelCache.get(id);
  const file = path.join(assets, "models", `${id}.json`);
  const textures = {};
  const chain = [];
  let current = id;
  for (let depth = 0; depth < 16; depth += 1) {
    const pathName = path.join(assets, "models", `${current}.json`);
    if (!fs.existsSync(pathName)) break;
    const json = JSON.parse(fs.readFileSync(pathName, "utf8"));
    chain.push(json);
    current = json.parent?.replace(/^minecraft:/, "") ?? "";
    if (!current) break;
  }
  for (const json of chain.reverse()) Object.assign(textures, json.textures ?? {});
  const resolve = (value, depth = 0) => {
    if (depth > 8 || !value) return null;
    if (typeof value !== "string") return value.sprite ?? null;
    return value.startsWith("#") ? resolve(textures[value.slice(1)], depth + 1) : value;
  };
  const layer = resolve(textures.layer0 ?? textures.texture ?? textures.particle);
  modelCache.set(id, layer?.replace(/^minecraft:/, "") ?? null);
  return modelCache.get(id);
}

function itemModelNode(node) {
  if (!node) return null;
  switch (node.type) {
    case "minecraft:model":
      return node.model?.replace(/^minecraft:/, "") ?? null;
    case "minecraft:select": {
      // 显示上下文选择（如三叉戟）优先 gui 分支，其余回到 fallback（染色护甲等）。
      const gui = node.cases?.find((entry) =>
        Array.isArray(entry.when) ? entry.when.includes("gui") : entry.when === "gui"
      );
      return itemModelNode(gui?.model ?? node.fallback ?? node.cases?.[0]?.model);
    }
    case "minecraft:condition":
      return itemModelNode(node.on_false);
    case "minecraft:range_dispatch":
      return itemModelNode(node.fallback);
    case "minecraft:composite":
      return itemModelNode(node.models?.[0]);
    default:
      return null;
  }
}

// 特殊模型没有普通贴图层，坐标来自既有光效实现。
const special = {
  "minecraft:enchanted_book": "item/enchanted_book",
  "minecraft:end_crystal": "item/end_crystal",
  "minecraft:experience_bottle": "item/experience_bottle",
  "minecraft:enchanted_golden_apple": "item/golden_apple",
  "minecraft:nether_star": "item/nether_star",
  "minecraft:debug_stick": "item/stick"
};

const items = {};
const entries = fs.readdirSync(path.join(assets, "items")).filter((name) => name.endsWith(".json"));
for (const entry of entries) {
  const itemId = `minecraft:${entry.slice(0, -5)}`;
  let sprite = special[itemId];
  if (!sprite) {
    const itemJson = JSON.parse(fs.readFileSync(path.join(assets, "items", entry), "utf8"));
    const model = itemModelNode(itemJson.model);
    if (!model) continue;
    sprite = modelTextures(model);
  }
  const position = sprite ? positions.get(`minecraft:${sprite}`) : null;
  if (position) items[itemId] = position;
}

fs.mkdirSync(path.dirname(out), { recursive: true });
fs.writeFileSync(out, `${JSON.stringify({ width: storageX, height: storageY, items }, null, 0)}\n`);
console.log(`atlas ${storageX}x${storageY}, sprites ${sprites.length}, items ${Object.keys(items).length} -> ${out}`);
