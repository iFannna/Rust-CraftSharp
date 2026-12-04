// 把 DumpSpecialModels.java 生成的 special-models.json 转换为运行时可用的紧凑二进制。
// 用法：node scripts/creative/special.mjs --special <special-models.json> --data <creative.json> --out <special.bin.gz>
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const args = process.argv.slice(2);
function arg(name, fallback) {
  const index = args.indexOf(`--${name}`);
  return index >= 0 ? args[index + 1] : fallback;
}
const specialPath = arg("special");
const dataPath = arg("data");
const outPath = arg("out");
if (!specialPath || !dataPath || !outPath) {
  console.error("需要 --special / --data / --out");
  process.exit(1);
}
const spec = JSON.parse(fs.readFileSync(specialPath, "utf8"));
const data = JSON.parse(fs.readFileSync(dataPath, "utf8"));
const items = new Set(data.items);

// ---------- 4x4 矩阵 ----------
const I = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
function mul(a, b) {
  const out = new Array(16).fill(0);
  for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) {
    let sum = 0;
    for (let k = 0; k < 4; k++) sum += a[r * 4 + k] * b[k * 4 + c];
    out[r * 4 + c] = sum;
  }
  return out;
}
function translate(x, y, z) { const m = I(); m[3] = x; m[7] = y; m[11] = z; return m; }
function scale(x, y, z) { const m = I(); m[0] = x; m[5] = y; m[10] = z; return m; }
function rotX(a) { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, 0, c, -s, 0, 0, s, c, 0, 0, 0, 0, 1]; }
function rotY(a) { const c = Math.cos(a), s = Math.sin(a); return [c, 0, s, 0, 0, 1, 0, 0, -s, 0, c, 0, 0, 0, 0, 1]; }
function rotZ(a) { const c = Math.cos(a), s = Math.sin(a); return [c, -s, 0, 0, s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; }
function transformPoint(m, p) {
  return [
    m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
    m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
    m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11]
  ];
}
function transformNormal(m, n) {
  // 线性部分 + 逆转置
  const a = [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]];
  const det = a[0] * (a[4] * a[8] - a[5] * a[7]) - a[1] * (a[3] * a[8] - a[5] * a[6]) + a[2] * (a[3] * a[7] - a[4] * a[6]);
  if (Math.abs(det) < 1e-12) return [0, 1, 0];
  const inv = 1 / det;
  const i00 = (a[4] * a[8] - a[5] * a[7]) * inv;
  const i01 = -(a[1] * a[8] - a[2] * a[7]) * inv;
  const i02 = (a[1] * a[5] - a[2] * a[4]) * inv;
  const i10 = -(a[3] * a[8] - a[5] * a[6]) * inv;
  const i11 = (a[0] * a[8] - a[2] * a[6]) * inv;
  const i12 = -(a[0] * a[5] - a[2] * a[3]) * inv;
  const i20 = (a[3] * a[7] - a[4] * a[6]) * inv;
  const i21 = -(a[0] * a[7] - a[1] * a[6]) * inv;
  const i22 = (a[0] * a[4] - a[1] * a[3]) * inv;
  const n0 = i00 * n[0] + i10 * n[1] + i20 * n[2];
  const n1 = i01 * n[0] + i11 * n[1] + i21 * n[2];
  const n2 = i02 * n[0] + i12 * n[1] + i22 * n[2];
  const len = Math.hypot(n0, n1, n2) || 1;
  return [n0 / len, n1 / len, n2 / len];
}
function nodeMatrix(pose) {
  const p = pose || {};
  const pos = p.posPx || [0, 0, 0];
  const rot = p.rotRad || [0, 0, 0];
  const s = p.scale || [1, 1, 1];
  let m = translate(pos[0] / 16, pos[1] / 16, pos[2] / 16);
  m = mul(m, rotZ(rot[2] || 0));
  m = mul(m, rotY(rot[1] || 0));
  m = mul(m, rotX(rot[0] || 0));
  m = mul(m, scale(s[0], s[1], s[2]));
  return m;
}

// ---------- 类型到纹理 ----------
function fileToTexture(file) {
  if (!file) return null;
  const marker = "assets/minecraft/textures/";
  const index = file.indexOf(marker);
  const relative = index >= 0 ? file.slice(index + marker.length) : file;
  return relative.replace(/\.png$/, "");
}
function spriteTexture(sprite) {
  if (!sprite) return null;
  if (sprite.texture?.file) return fileToTexture(sprite.texture.file);
  return null;
}
function chestTexture(textureName) {
  const sprites = spec.types.chest.extra.sprites;
  const name = String(textureName || "normal").replace("minecraft:", "");
  if (name === "ender") return spriteTexture(sprites.ender);
  if (name === "normal" || name === "trapped" || name === "christmas") return spriteTexture(sprites[name].single);
  if (name.startsWith("copper")) {
    const key = name === "copper" ? "unaffected" : name.replace("copper_", "");
    const entry = sprites.copper[key] || sprites.copper.unaffected;
    return spriteTexture(entry.single || entry);
  }
  return spriteTexture(sprites.normal.single);
}
function shulkerTexture(textureName) {
  const name = String(textureName || "shulker").replace("minecraft:shulker_", "").replace("minecraft:", "");
  const key = name === "shulker" ? "default" : name;
  return spriteTexture(spec.types.shulker_box.extra.sprites[key] || spec.types.shulker_box.extra.sprites.default);
}
function headTexture(kind) {
  const entry = spec.types.head.extra.skins[kind];
  return spriteTexture(entry) || fileToTexture("assets/minecraft/textures/entity/player/slim/steve.png");
}

// ---------- 模型烘焙 ----------
function* walk(node, parent) {
  const matrix = mul(parent, nodeMatrix(node.pose));
  for (const cube of node.cubes || []) {
    for (const faceName of cube.visibleFaces || Object.keys(cube.faces || {})) {
      const face = cube.faces?.[faceName];
      if (!face || !face.corners || face.corners.length < 4) continue;
      const positions = face.corners.map((corner) => transformPoint(matrix, [corner.posPx[0] / 16, corner.posPx[1] / 16, corner.posPx[2] / 16]));
      const uvs = face.corners.map((corner) => corner.uv);
      const normal = transformNormal(matrix, face.normal || [0, 1, 0]);
      yield { positions, uvs, normal, faceName };
    }
  }
  for (const child of Object.values(node.children || {})) yield* walk(child, matrix);
}
function bakeModel(modelName) {
  const models = {};
  for (const [name, model] of Object.entries(spec.types[modelName.type].models || {})) {
    const quads = [...walk(model.root, I())];
    models[name] = { layer: model.layer, textureSize: model.textureSize, quads };
  }
  return models;
}
const modelCache = new Map();
function modelsOf(typeName) {
  if (!modelCache.has(typeName)) modelCache.set(typeName, bakeModel({ type: typeName }));
  return modelCache.get(typeName);
}

// ---------- 每个物品的变体 ----------
const entries = []; // { id, variants: [{matrix, lighting, layers:[{texture,tint,quads}]}] }
function makeLayer(texture, tint, quads) {
  return { texture, tint: tint || 0, quads };
}
const bannerColors = spec.types.banner.extra.colors;
const bannerBody = fileToTexture(spec.types.banner.extra.bodySprite.texture.file);
const bannerFlag = fileToTexture(spec.types.banner.extra.patterns.base.bannerSprite.texture.file);
const potBase = spriteTexture(spec.types.decorated_pot.extra.baseSprite);
const potSide = spriteTexture(spec.types.decorated_pot.extra.sideSprite);
const shieldTexture = spriteTexture(spec.types.shield.extra.baseNoPatternSprite);
const conduitTexture = spriteTexture(spec.types.conduit.extra.shellSprite);

for (const [id, item] of Object.entries(spec.items)) {
  if (!items.has(`minecraft:${id}`)) continue;
  const variants = [];
  for (const variant of item.guiVariants || []) {
    const params = variant.params || {};
    const matrix = variant.guiMatrix.matrix;
    const lighting = item.guiLight === "side" ? 1 : 0;
    const layers = [];
    switch (variant.specialType) {
      case "minecraft:banner": {
        const model = modelsOf("banner");
        const colorName = String(params.color || "white").replace("minecraft:", "");
        const color = bannerColors[colorName]?.diffuseRgb || [255, 255, 255];
        layers.push(makeLayer(bannerBody, 0, model.body_standing.quads));
        layers.push(makeLayer(bannerFlag, (color[0] << 16) | (color[1] << 8) | color[2], model.flag_standing.quads));
        break;
      }
      case "minecraft:shulker_box": {
        const model = modelsOf("shulker_box").box;
        layers.push(makeLayer(shulkerTexture(params.texture), 0, model.quads));
        break;
      }
      case "minecraft:chest": {
        const model = modelsOf("chest").single;
        layers.push(makeLayer(chestTexture(params.texture), 0, model.quads));
        break;
      }
      case "minecraft:head": {
        const kind = String(params.kind || "skeleton").replace("minecraft:", "");
        const model = modelsOf("head")[kind] || modelsOf("head").skeleton;
        layers.push(makeLayer(headTexture(kind), 0, model.quads));
        break;
      }
      case "minecraft:player_head": {
        const model = modelsOf("player_head").head;
        layers.push(makeLayer(headTexture("player"), 0, model.quads));
        break;
      }
      case "minecraft:conduit": {
        const model = modelsOf("conduit").shell;
        layers.push(makeLayer(conduitTexture, 0, model.quads));
        break;
      }
      case "minecraft:decorated_pot": {
        const models = modelsOf("decorated_pot");
        layers.push(makeLayer(potBase, 0, models.base.quads));
        // 默认陶罐没有纹样，侧面使用 sideSprite（若有）保持渲染器行为
        if (potSide) layers.push(makeLayer(potSide, 0, models.sides.quads));
        break;
      }
      case "minecraft:shield": {
        const model = modelsOf("shield").shield;
        layers.push(makeLayer(shieldTexture, 0, model.quads));
        break;
      }
      case "minecraft:copper_golem_statue": {
        const pose = String(params.pose || "standing");
        const models = modelsOf("copper_golem_statue");
        const model = models[pose] || models.standing;
        const texture = fileToTexture(String(params.texture || "").replace("minecraft:textures/", "assets/minecraft/textures/"));
        layers.push(makeLayer(texture || "entity/copper_golem/copper_golem", 0, model.quads));
        break;
      }
      default:
        continue;
    }
    const kind = params.texture === "minecraft:christmas" ? 1 : 0;
    const selector = variant.specialType === "minecraft:copper_golem_statue" ? String(params.pose || "standing") : "";
    variants.push({ matrix, lighting, layers, kind, selector });
  }
  if (variants.length) entries.push({ id, variants });
}

// ---------- 输出二进制 ----------
const chunks = [];
function u8(v) { chunks.push(Buffer.from([v & 0xff])); }
function u16(v) { const b = Buffer.alloc(2); b.writeUInt16LE(v); chunks.push(b); }
function u32(v) { const b = Buffer.alloc(4); b.writeUInt32LE(v >>> 0); chunks.push(b); }
function f32(v) { const b = Buffer.alloc(4); b.writeFloatLE(v); chunks.push(b); }
function str(s) { const b = Buffer.from(s, "utf8"); u16(b.length); chunks.push(b); }
chunks.push(Buffer.from("CSSP"));
u8(1);
u32(entries.length);
for (const entry of entries) {
  str(entry.id.replace("minecraft:", ""));
  u16(entry.variants.length);
  for (const variant of entry.variants) {
    for (const value of variant.matrix.flat()) f32(value);
    u8(variant.lighting);
    u8(variant.kind);
    str(variant.selector || "");
    u8(variant.layers.length);
    for (const layer of variant.layers) {
      str(layer.texture);
      u8(layer.tint ? 1 : 0);
      u32(layer.tint);
      u16(layer.quads.length);
      for (const quad of layer.quads) {
        for (const position of quad.positions) { f32(position[0]); f32(position[1]); f32(position[2]); }
        for (const uv of quad.uvs) { f32(uv[0]); f32(uv[1]); }
        f32(quad.normal[0]); f32(quad.normal[1]); f32(quad.normal[2]);
      }
    }
  }
}
const binary = Buffer.concat(chunks);
fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, zlib.gzipSync(binary, { level: 9 }));
console.log(`special entries=${entries.length} quads=${entries.reduce((sum, e) => sum + e.variants.reduce((s, v) => s + v.layers.reduce((q, l) => q + l.quads.length, 0), 0), 0)} -> ${outPath} (${(fs.statSync(outPath).size / 1024).toFixed(0)} KB)`);
// 调试：输出每个物品用到的纹理与 quad 数
const debug = entries.map((entry) => ({
  id: entry.id,
  variants: entry.variants.map((variant) => ({
    kind: variant.kind,
    lighting: variant.lighting,
    layers: variant.layers.map((layer) => ({ texture: layer.texture, tint: layer.tint, quads: layer.quads.length }))
  }))
}));
if (process.env.CREATIVE_SPECIAL_DEBUG) fs.writeFileSync(outPath + ".debug.json", JSON.stringify(debug, null, 1));



