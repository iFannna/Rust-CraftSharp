// 从 26.3 资源 + 官方创造模式分类生成图标选择器目录
// 官方分类来自 scripts/official-tabs.json（26.3 CreativeModeTabs 导出）
// 用法：node scripts/build-icon-catalog.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const mc = path.join(root, "assets/minecraft");
const outFile = path.join(root, "apps/desktop/src/settings/iconCatalog.json");
const official = JSON.parse(
  fs.readFileSync(path.join(root, "apps/desktop/scripts/official-tabs.json"), "utf8")
);

const BLOCK_TABS = [
  "building_block",
  "colored_block",
  "functional_block",
  "natural_block",
  "redstone_block"
];
const ITEM_TABS = ["combat", "food_and_drink", "ingredient", "spawn_egg", "tool_and_utility"];

function stripNs(id) {
  return id.replace(/^minecraft:/, "");
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

const modelCache = new Map();

function readModel(id) {
  const key = stripNs(id);
  if (modelCache.has(key)) return modelCache.get(key);
  const file = path.join(mc, "models", `${key}.json`);
  if (!fs.existsSync(file)) {
    modelCache.set(key, null);
    return null;
  }
  const json = readJson(file);
  const parentId = json.parent ? stripNs(json.parent) : null;
  const base =
    parentId && parentId !== "builtin/generated" ? readModel(parentId) : { elements: [], textures: {} };
  const resolved = {
    elements: json.elements ?? base.elements,
    textures: { ...base.textures, ...(json.textures ?? {}) }
  };
  modelCache.set(key, resolved);
  return resolved;
}

function resolveTexture(map, ref, depth = 0) {
  if (depth > 8 || typeof ref !== "string") return null;
  const target = ref.startsWith("#") ? map[ref.slice(1)] : ref;
  if (target === undefined) return null;
  if (typeof target === "string") {
    return target.startsWith("#") ? resolveTexture(map, target, depth + 1) : stripNs(target);
  }
  if (target && typeof target.sprite === "string") return stripNs(target.sprite);
  return null;
}

// 收集一个模型实际用于绘制的贴图，跳过 particle
function collectModelTextures(modelId, out, depth = 0) {
  if (depth > 16) return;
  const model = readModel(modelId);
  if (!model) return;
  for (const element of model.elements) {
    for (const face of Object.values(element.faces ?? {})) {
      const texture = resolveTexture(model.textures, face.texture);
      if (texture) out.add(texture);
    }
  }
  for (let layer = 0; layer < 8; layer += 1) {
    const ref = model.textures[`layer${layer}`];
    if (ref !== undefined) {
      const texture = resolveTexture(model.textures, `#layer${layer}`);
      if (texture) out.add(texture);
    }
  }
}

// 26.3 物品模型定义可能是 model/composite/select/condition/range_dispatch/special
function collectDefinitionTextures(def, out, depth = 0) {
  if (!def || depth > 8) return;
  switch (def.type) {
    case "minecraft:model":
      collectModelTextures(def.model, out);
      return;
    case "minecraft:composite":
      for (const model of def.models ?? []) collectDefinitionTextures(model, out, depth + 1);
      return;
    case "minecraft:select":
      if (def.fallback) collectDefinitionTextures(def.fallback, out, depth + 1);
      for (const entry of def.cases ?? []) collectDefinitionTextures(entry.model, out, depth + 1);
      return;
    case "minecraft:condition":
      collectDefinitionTextures(def.on_false, out, depth + 1);
      collectDefinitionTextures(def.on_true, out, depth + 1);
      return;
    case "minecraft:range_dispatch":
      if (def.fallback) collectDefinitionTextures(def.fallback, out, depth + 1);
      for (const entry of def.entries ?? []) collectDefinitionTextures(entry.model, out, depth + 1);
      return;
    default:
      // special 走实体渲染，没有可用的平面贴图
      return;
  }
}

const itemIds = fs
  .readdirSync(path.join(mc, "items"))
  .filter((file) => file.endsWith(".json"))
  .map((file) => file.slice(0, -5))
  .sort((a, b) => a.localeCompare(b, "en", { numeric: true }));

const textureItems = new Map();
const blocks = [];

for (const id of itemIds) {
  const json = readJson(path.join(mc, "items", `${id}.json`));
  const def = json.model;
  const tabs = official.tabs[id] ?? [];
  const textures = new Set();
  collectDefinitionTextures(def, textures);
  for (const texture of textures) {
    if (!textureItems.has(texture)) textureItems.set(texture, new Set());
    textureItems.get(texture).add(id);
  }

  if (def?.type === "minecraft:model" && stripNs(def.model).startsWith("block/")) {
    const model = readModel(def.model);
    if (model && model.elements.length) {
      blocks.push({
        id,
        categories: BLOCK_TABS.filter((tab) => tabs.includes(tab))
      });
    }
  }
}

function textureEntries(dir, allowedTabs) {
  const itemsByLength = [...itemIds].sort((a, b) => b.length - a.length);
  return fs
    .readdirSync(path.join(mc, "textures", dir))
    .filter((file) => file.endsWith(".png"))
    .sort((a, b) => a.localeCompare(b, "en", { numeric: true }))
    .map((file) => {
      const base = file.slice(0, -4);
      const categories = new Set();
      for (const id of textureItems.get(`${dir}/${base}`) ?? []) {
        for (const tab of official.tabs[id] ?? []) {
          if (allowedTabs.includes(tab)) categories.add(tab);
        }
      }
      // 方块/物品的变体贴图（门上下半、开启状态等）不在物品模型里，按同名前缀归属
      if (!categories.size) {
        const owner = itemsByLength.find((id) => base === id || base.startsWith(id + "_"));
        for (const tab of official.tabs[owner] ?? []) {
          if (allowedTabs.includes(tab)) categories.add(tab);
        }
      }
      return { file, categories: allowedTabs.filter((tab) => categories.has(tab)) };
    });
}

const blockTextures = textureEntries("block", BLOCK_TABS);
const itemTextures = textureEntries("item", ITEM_TABS);

const uncategorizedBlocks = blockTextures.filter((entry) => !entry.categories.length).length;
const uncategorizedItems = itemTextures.filter((entry) => !entry.categories.length).length;

fs.writeFileSync(
  outFile,
  `${JSON.stringify(
    {
      source: official.source,
      blocks,
      blockTextures,
      itemTextures
    },
    null,
    2
  )}\n`
);

console.log(
  `blocks ${blocks.length}, block textures ${blockTextures.length} (${uncategorizedBlocks} category-less), ` +
    `item textures ${itemTextures.length} (${uncategorizedItems} category-less) -> ${outFile}`
);
