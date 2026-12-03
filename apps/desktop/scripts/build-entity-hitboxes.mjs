// 从 26.3 导出的实体尺寸（reference/minecraft-26.3/hitboxes.json）生成运行时碰撞箱数据
// 特殊尺寸按游戏代码还原：幼年 0.5、史莱姆体型、硫磺立方体大小、河豚膨胀、画尺寸、展示框、末影龙分体
// 用法：node scripts/build-entity-hitboxes.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const raw = JSON.parse(fs.readFileSync(path.join(root, "reference/minecraft-26.3/hitboxes.json"), "utf8"));
const catalog = JSON.parse(fs.readFileSync(path.join(root, "apps/desktop/src/entity3d/entities.json"), "utf8"));
const paintingDir = path.join(root, "assets/minecraft/data/painting_variant");
const outPath = path.join(root, "apps/desktop/src/entity3d/hitboxes.json");

const types = new Map(Object.entries(raw.types));
const problems = [];

// EnderDragon.aiStep 静止悬停时的分体相对位置，z 轴按本 schema 面向 +z 取反
const DRAGON_PARTS = [
  { width: 1, height: 1, x: 0, y: 0, z: 6.5 },
  { width: 3, height: 3, x: 0, y: 0, z: 5.5 },
  { width: 5, height: 3, x: 0, y: 0, z: 0.5 },
  { width: 2, height: 2, x: 0, y: 1.5, z: -2 },
  { width: 2, height: 2, x: 0, y: 1.5, z: -4 },
  { width: 2, height: 2, x: 0, y: 1.5, z: -6 },
  { width: 4, height: 2, x: 4.5, y: 2, z: 0 },
  { width: 4, height: 2, x: -4.5, y: 2, z: 0 }
];

const PUFFER_SCALE = { small: 0.5, medium: 0.7, big: 1 };

function typeId(entityId, variantId) {
  switch (entityId) {
    case "boat":
      return variantId === "bamboo" ? "bamboo_raft" : `${variantId}_boat`;
    case "chest_boat":
      return variantId === "bamboo" ? "bamboo_chest_raft" : `${variantId}_chest_boat`;
    case "arrow":
      return variantId === "spectral" ? "spectral_arrow" : "arrow";
    case "item_frame":
      return variantId === "glow" ? "glow_item_frame" : "item_frame";
    // 26.3 没有独立 potion 实体类型，普通投掷药水与喷溅药水尺寸相同
    case "thrown_item":
      return variantId === "potion" ? "splash_potion" : variantId;
    default:
      return entityId;
  }
}

function baseSize(entityId, variantId) {
  const id = typeId(entityId, variantId);
  const dims = types.get(`minecraft:${id}`);
  if (!dims) throw new Error(`missing hitbox type ${id}`);
  return { width: dims.width, height: dims.height, eyeHeight: dims.eye, living: dims.living };
}

const scaleSize = (size, factor) => ({
  width: Number((size.width * factor).toFixed(4)),
  height: Number((size.height * factor).toFixed(4)),
  eyeHeight: Number((size.eyeHeight * factor).toFixed(4))
});

const result = {};
for (const entity of catalog.entities) {
  const variants = {};
  for (const variant of entity.variants) {
    let def;
    if (entity.id === "player") {
      const poses = {};
      for (const [name, pose] of Object.entries(raw.playerPoses)) {
        poses[name] = { width: pose.width, height: pose.height, eyeHeight: pose.eye };
      }
      def = { ...poses.STANDING, living: true, poses };
    } else if (entity.id === "painting") {
      const file = path.join(paintingDir, `${variant.painting ?? variant.id}.json`);
      if (!fs.existsSync(file)) {
        problems.push(`${entity.id}/${variant.id}: 缺少画变体数据`);
        continue;
      }
      const data = JSON.parse(fs.readFileSync(file, "utf8"));
      def = {
        width: data.width,
        height: data.height,
        eyeHeight: 0,
        living: false,
        depth: 0.0625,
        anchor: "center"
      };
    } else {
      const size = baseSize(entity.id, variant.id);
      def = { ...size };
      if (entity.id === "item_frame") {
        // 展示框模型挂在方块 +z 面部，0.46875 为方块中心到墙面的距离
        def = { width: 0.75, height: 0.75, eyeHeight: 0, living: false, depth: 0.0625, anchor: "center", offset: [0, 0, 0.46875] };
      } else if (entity.id === "slime" || entity.id === "magma_cube") {
        // AbstractCubeMob.getDefaultDimensions：类型尺寸 × 体型，预览模型 scale 即体型
        Object.assign(def, scaleSize(size, variant.scale ?? 1));
      } else if (entity.id === "sulfur_cube") {
        Object.assign(def, scaleSize(size, variant.id === "small" ? 1 : 2));
      } else if (entity.id === "pufferfish") {
        const factor = PUFFER_SCALE[variant.id];
        if (!factor) problems.push(`${entity.id}/${variant.id}: 未知膨胀状态`);
        else Object.assign(def, scaleSize(size, factor));
      }
      if (variant.babyModel) def.baby = scaleSize(size, 0.5);
      // 方块、物品、画与贴图精灵在预览里以原点为中心渲染，包围盒随之居中
      if (variant.block || variant.item || variant.sprite || variant.painting) def.anchor = "center";
      if (entity.id === "ender_dragon") def.parts = DRAGON_PARTS;
    }
    variants[variant.id] = def;
  }
  result[entity.id] = variants;
}

fs.writeFileSync(outPath, `${JSON.stringify(result, null, 2)}\n`);
console.log(`hitboxes: ${Object.keys(result).length}`);
if (problems.length) {
  console.log("problems:");
  for (const problem of problems) console.log(`  ${problem}`);
  process.exitCode = 1;
}
