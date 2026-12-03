// 从 26.3 客户端游戏代码导出的模型层（reference/minecraft-26.3/layers.json）转换为本项目 schema
// 导出数据为 Java 模型空间原始值：y 向下、正面 -z、骨骼位姿相对父级、立方体原点相对骨骼位姿
// 本 schema：y 向上脚底 0、正面 +z，绕 X 轴翻转 (x, -y, -z)
// 用法：node scripts/build-entity-models.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const layersPath = path.join(root, "reference/minecraft-26.3/layers.json");
const catalogPath = path.join(root, "apps/desktop/src/entity3d/entities.json");
const outDir = path.join(root, "assets/minecraft/models/entity");
const textureDir = path.join(root, "assets/minecraft/textures");

const DEG = 180 / Math.PI;
const layers = JSON.parse(fs.readFileSync(layersPath, "utf8")).layers;
const catalog = JSON.parse(fs.readFileSync(catalogPath, "utf8"));

// box UV 展开为六面矩形，Java ModelPart.Cube 的官方布局；texScale 参与 UV 归一化
function expandUv(u, v, w, h, d, slice) {
  const ux = u / slice.u;
  const vy = v / slice.v;
  const ww = w / slice.u;
  const hh = h / slice.v;
  const dd = d / slice.u;
  return {
    top: [ux + dd, vy, ww, dd],
    bottom: [ux + dd + ww, vy, ww, dd],
    right: [ux, vy + dd, dd, hh],
    front: [ux + dd, vy + dd, ww, hh],
    left: [ux + dd + ww, vy + dd, dd, hh],
    back: [ux + dd + ww + dd, vy + dd, ww, hh]
  };
}

const compact = (value) => {
  if (typeof value === "number") return Math.abs(value - Math.round(value)) < 1e-6 ? Math.round(value) : Number(value.toFixed(4));
  if (Array.isArray(value)) return value.map(compact);
  return value;
};

function convertCube(cube) {
  const [x, y, z] = cube.origin;
  const [w, h, d] = cube.size;
  const slice = { u: cube.texScale?.[0] || 1, v: cube.texScale?.[1] || 1 };
  const grow = cube.grow || [0, 0, 0];
  const uniform = grow[0] === grow[1] && grow[1] === grow[2];
  const result = {
    origin: [x, -(y + h), -(z + d)],
    size: [w, h, d],
    inflate: uniform ? grow[0] : [...grow],
    mirror: !!cube.mirror,
    uv: expandUv(cube.uv[0], cube.uv[1], w, h, d, slice)
  };
  if (cube.faces && cube.faces.length < 6) result.faces = cube.faces;
  return result;
}

// 部分非生物模型以实体位置为中心绘制，渲染器自己没有垂直平移；本 schema 以脚底 0 为基准，需要整体下移
// 数值来自渲染器：投掷物无平移，潜影贝导弹/羊驼口水在起点上方 0.15 格
const MODEL_SHIFT = new Map([
  ["arrow", -24],
  ["trident", -24],
  ["wind_charge", -24],
  ["leash_knot", -24],
  ["shulker_bullet", -21.6],
  ["llama_spit", -21.6],
  // BoatRenderer 与 AbstractMinecartRenderer 在实体位置上方 0.375 格绘制
  ["minecart", -18],
  // 软垫渲染时绕 X 轴翻转并下移 0.25 格，落到脚底平面上
  ["cushion", -20]
]);

function modelShift(modelId) {
  if (modelId.startsWith("boat_") || modelId.startsWith("chest_boat_")) return -18;
  return MODEL_SHIFT.get(modelId) ?? 0;
}

// LayerDefinition 的 MeshTransformer.scaling 记录在层根节点，烘焙时不会拆进骨骼，需在转换顶层骨骼时应用
function layerRoot(layer, shift = 0) {
  const pose = layer.root.pose;
  return { scale: pose.xScale ?? 1, y: pose.y ?? 0, shift };
}

function convertPart(part, parent, isTop, path, root) {
  const pose = part.pose;
  const s = isTop ? root.scale : 1;
  // 根缩放等价于绕脚底缩放：竖直方向同时扣掉根节点的平移
  const pivot = isTop
    ? [pose.x * s, 24 - root.y - pose.y * s + root.shift, -pose.z * s]
    : [pose.x, -pose.y, -pose.z];
  const bone = {
    name: part.name,
    parent,
    pivot: compact(pivot),
    rotation: compact([pose.xRot * DEG, -pose.yRot * DEG, -pose.zRot * DEG])
  };
  if (pose.xScale * s !== 1 || pose.yScale * s !== 1 || pose.zScale * s !== 1) {
    bone.scale = compact([pose.xScale * s, pose.yScale * s, pose.zScale * s]);
  }
  bone.cubes = part.cubes.map((cube) => compact(convertCube(cube)));
  const bones = [{ bone, path }];
  for (const child of Object.values(part.children)) {
    bones.push(...convertPart(child, part.name, false, `${path}/${child.name}`, root));
  }
  return bones;
}

function buildModel(modelId, layerKey, texture, extraLayers = [], extras = [], decor = []) {
  const layer = layers[layerKey];
  if (!layer) throw new Error(`missing layer ${layerKey} for ${modelId}`);
  const shift = modelShift(modelId);
  const root = layerRoot(layer, shift);
  const entries = [];
  for (const child of Object.values(layer.root.children)) {
    entries.push(...convertPart(child, null, true, child.name, root));
  }
  const bones = entries.map((entry) => entry.bone);
  const byPath = new Map(entries.map((entry) => [entry.path, entry.bone]));
  for (const extraKey of extraLayers) {
    const extra = layers[extraKey];
    if (!extra) throw new Error(`missing extra layer ${extraKey} for ${modelId}`);
    const extraRoot = layerRoot(extra, shift);
    for (const child of Object.values(extra.root.children)) {
      for (const entry of convertPart(child, null, true, child.name, extraRoot)) {
        const target = bones.find((item) => item.name === entry.bone.name);
        if (target) target.cubes.push(...entry.bone.cubes);
        else bones.push(entry.bone);
      }
    }
  }
  const decorDefs = [];
  for (const item of decor) {
    if (item.duplicate) {
      decorDefs.push({
        id: item.id,
        label: item.label,
        texture: item.texture,
        ...(item.translucent ? { translucent: true } : {})
      });
      continue;
    }
    for (const spec of item.layers) {
      const decoLayer = layers[spec.layer];
      if (!decoLayer) throw new Error(`missing decor layer ${spec.layer} for ${modelId}`);
      const decoRoot = layerRoot(decoLayer, shift);
      for (const child of Object.values(decoLayer.root.children)) {
        for (const entry of convertPart(child, null, true, child.name, decoRoot)) {
          const cubes = entry.bone.cubes.map((cube) => ({
            ...cube,
            decor: item.id,
            texture: spec.texture ?? texture,
            textureWidth: decoLayer.texW,
            textureHeight: decoLayer.texH,
            ...(spec.translucent ? { translucent: true } : {})
          }));
          let target = byPath.get(entry.path);
          if (!target) {
            const segments = entry.path.split("/");
            let ancestor = null;
            let cut = segments.length - 1;
            while (cut > 0 && !ancestor) {
              ancestor = byPath.get(segments.slice(0, cut).join("/"));
              if (!ancestor) cut -= 1;
            }
            const offset = [0, 0, 0];
            const start = ancestor ? cut : 0;
            let node = { children: decoLayer.root.children, pose: { x: 0, y: 0, z: 0, xRot: 0, yRot: 0, zRot: 0 } };
            for (let i = 0; i < start; i += 1) node = node.children[segments[i]];
            for (let i = start; i < segments.length; i += 1) {
              node = node.children[segments[i]];
              offset[0] += node.pose.x;
              offset[1] += node.pose.y;
              offset[2] += node.pose.z;
            }
            target = {
              name: `${item.id}_${entry.bone.name}`,
              parent: ancestor ? ancestor.name : null,
              pivot: compact(ancestor
                ? [offset[0], -offset[1], -offset[2]]
                : [offset[0] * decoRoot.scale, 24 - decoRoot.y - offset[1] * decoRoot.scale + decoRoot.shift, -offset[2] * decoRoot.scale]),
              rotation: entry.bone.rotation,
              ...(ancestor || decoRoot.scale === 1 ? {} : { scale: [decoRoot.scale, decoRoot.scale, decoRoot.scale] }),
              cubes: []
            };
            bones.push(target);
          }
          target.cubes.push(...cubes);
        }
      }
    }
  }
  for (const extra of extras) {
    if (extra.duplicate) {
      for (const bone of bones) {
        const source = bone.cubes.slice();
        bone.cubes.push(
          ...source.map((cube) => ({
            ...cube,
            texture: extra.texture,
            emissive: !!extra.emissive,
            ...(extra.translucent ? { translucent: true } : {})
          }))
        );
      }
      continue;
    }
    if (extra.emissiveAll) {
      for (const bone of bones) for (const cube of bone.cubes) cube.emissive = true;
      continue;
    }
    const extraLayer = layers[extra.layer];
    if (!extraLayer) throw new Error(`missing overlay layer ${extra.layer} for ${modelId}`);
    const overlayRoot = layerRoot(extraLayer, shift);
    for (const child of Object.values(extraLayer.root.children)) {
      for (const entry of convertPart(child, null, true, child.name, overlayRoot)) {
        const target = byPath.get(entry.path);
        if (!target) throw new Error(`overlay ${extra.layer} path ${entry.path} not in ${layerKey}`);
        for (const cube of entry.bone.cubes) {
          target.cubes.push({
            ...cube,
            texture: extra.texture,
            textureWidth: extraLayer.texW,
            textureHeight: extraLayer.texH,
            ...(extra.emissive ? { emissive: true } : {}),
            ...(extra.translucent ? { translucent: true } : {})
          });
        }
      }
    }
  }
  const names = new Set();
  for (const bone of bones) {
    if (names.has(bone.name)) throw new Error(`duplicate bone ${bone.name} in ${layerKey}`);
    names.add(bone.name);
  }
  return {
    name: modelId,
    texture,
    textureWidth: layer.texW,
    textureHeight: layer.texH,
    bones,
    ...(decorDefs.length ? { decorDefs } : {})
  };
}

const written = new Set();
const problems = [];
for (const entity of catalog.entities) {
  for (const variant of entity.variants) {
    if (!variant.model) continue;
    const targets = [
      { model: variant.model, texture: variant.texture, extras: variant.extras, layers: variant.extraLayers, decor: variant.decor },
      ...(variant.babyModel
        ? [{ model: variant.babyModel, texture: variant.babyTexture, extras: variant.babyExtras, layers: variant.babyExtraLayers }]
        : [])
    ];
    for (const target of targets) {
      if (!fs.existsSync(path.join(textureDir, target.texture))) {
        problems.push(`${entity.id}/${variant.id}: 贴图 ${target.texture} 不存在`);
      }
      for (const extra of target.extras ?? []) {
        if (extra.texture && !fs.existsSync(path.join(textureDir, extra.texture))) {
          problems.push(`${entity.id}/${variant.id}: 装饰贴图 ${extra.texture} 不存在`);
        }
      }
      if (variant.keep || written.has(target.model)) continue;
      const layerKey = variant.layer ?? `minecraft:${target.model}#main`;
      if (!layers[layerKey]) {
        problems.push(`${entity.id}/${variant.id}: layer ${layerKey} 不存在`);
        continue;
      }
      const model = buildModel(target.model, layerKey, target.texture, target.layers, target.extras, target.decor);
      fs.writeFileSync(path.join(outDir, `${target.model}.json`), JSON.stringify(model));
      written.add(target.model);
    }
  }
}

console.log(`models: ${written.size}`);
if (problems.length) {
  console.log("problems:");
  for (const problem of problems) console.log(`  ${problem}`);
  process.exitCode = 1;
}
