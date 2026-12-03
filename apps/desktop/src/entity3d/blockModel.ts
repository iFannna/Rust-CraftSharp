// 26.3 方块/物品 JSON 模型渲染：父级合并、纹理变量、面 UV、元素旋转、显示变换
import * as THREE from "three";
import { assetUrl } from "@/lib/assets";
import { makeMaterial, type BuiltModel } from "./model";
import { loadTexture, textures, useFirstFrame } from "./textures";
import { buildTextModel } from "./textModel";

type Json = Record<string, any>;
type TextureValue = string | { sprite?: string; force_translucent?: boolean };

interface Resolved {
  elements: Json[];
  textures: Record<string, TextureValue>;
  display: Record<string, Json>;
  generated: boolean;
}

const chainCache = new Map<string, Promise<Resolved>>();

function stripNs(id: string): string {
  return id.replace(/^minecraft:/, "");
}

async function fetchJson(rel: string): Promise<Json> {
  const response = await fetch(assetUrl(rel));
  if (!response.ok) throw new Error(`模型加载失败：${rel}`);
  return (await response.json()) as Json;
}

interface TextureRef {
  id: string;
  translucent: boolean;
}

function textureRefOf(value: TextureValue): TextureRef | null {
  if (typeof value === "string") return { id: stripNs(value), translucent: false };
  if (value && typeof value.sprite === "string") {
    return { id: stripNs(value.sprite), translucent: !!value.force_translucent };
  }
  return null;
}

function resolveTextureRef(
  map: Record<string, TextureValue>,
  ref: string,
  depth = 0
): TextureRef | null {
  if (depth > 8 || typeof ref !== "string") return null;
  const target = ref.startsWith("#") ? map[ref.slice(1)] : ref;
  if (target === undefined) return null;
  if (typeof target === "string" && target.startsWith("#")) {
    return resolveTextureRef(map, target, depth + 1);
  }
  return textureRefOf(target);
}

async function resolveChain(id: string): Promise<Resolved> {
  const key = stripNs(id);
  const cached = chainCache.get(key);
  if (cached) return cached;
  const pending = (async () => {
    const json = await fetchJson(`minecraft/models/${key}.json`);
    const parentId = json.parent ? stripNs(json.parent) : null;
    const base: Resolved =
      parentId && parentId !== "builtin/generated"
        ? await resolveChain(parentId)
        : { elements: [], textures: {}, display: {}, generated: parentId === "builtin/generated" };
    return {
      elements: json.elements ?? base.elements,
      textures: { ...base.textures, ...(json.textures ?? {}) },
      display: { ...base.display, ...(json.display ?? {}) },
      generated: base.generated
    };
  })();
  chainCache.set(key, pending);
  return pending;
}

async function itemModelId(item: string): Promise<string> {
  const json = await fetchJson(`minecraft/items/${stripNs(item)}.json`);
  const model = json.model;
  if (model?.type === "minecraft:model" && typeof model.model === "string") return model.model;
  throw new Error(`物品 ${item} 不是简单模型`);
}

const FACES = new Set(["down", "up", "north", "south", "west", "east"]);

type Axis = "x" | "y" | "z";

function faceVertices(name: string, from: number[], to: number[]): number[][] {
  const [x1, y1, z1] = from;
  const [x2, y2, z2] = to;
  switch (name) {
    case "down":
      return [[x1, y1, z2], [x1, y1, z1], [x2, y1, z1], [x2, y1, z2]];
    case "up":
      return [[x1, y2, z1], [x1, y2, z2], [x2, y2, z2], [x2, y2, z1]];
    case "north":
      return [[x2, y2, z1], [x2, y1, z1], [x1, y1, z1], [x1, y2, z1]];
    case "south":
      return [[x1, y2, z2], [x1, y1, z2], [x2, y1, z2], [x2, y2, z2]];
    case "west":
      return [[x1, y2, z1], [x1, y1, z1], [x1, y1, z2], [x1, y2, z2]];
    default:
      return [[x2, y2, z2], [x2, y1, z2], [x2, y1, z1], [x2, y2, z1]];
  }
}

function defaultUv(name: string, from: number[], to: number[]): number[] {
  const [x1, y1, z1] = from;
  const [x2, y2, z2] = to;
  switch (name) {
    case "down":
      return [x1, 16 - z2, x2, 16 - z1];
    case "up":
      return [x1, z1, x2, z2];
    case "north":
      return [16 - x2, 16 - y2, 16 - x1, 16 - y1];
    case "south":
      return [x1, 16 - y2, x2, 16 - y1];
    case "west":
      return [z1, 16 - y2, z2, 16 - y1];
    default:
      return [16 - z2, 16 - y2, 16 - z1, 16 - y1];
  }
}

// UVs.getVertexU/V 与 Quadrant.rotateVertexIndex 的官方映射
function faceUv(uv: number[], index: number, shift: number): number[] {
  const i = (index + shift) % 4;
  const u = i === 0 || i === 1 ? uv[0] : uv[2];
  const v = i === 0 || i === 3 ? uv[1] : uv[3];
  return [u / 16, 1 - v / 16];
}

interface FaceSink {
  texture: string;
  positions: number[];
  normals: number[];
  uvs: number[];
  indices: number[];
  shades: number[];
  count: number;
  tint: THREE.Color | null;
  translucent: boolean;
}

function newSink(texture: string, tint: THREE.Color | null, translucent: boolean): FaceSink {
  return {
    texture,
    positions: [],
    normals: [],
    uvs: [],
    indices: [],
    shades: [],
    count: 0,
    tint,
    translucent
  };
}

function pushQuad(
  sink: FaceSink,
  verts: number[][],
  uvs: number[][],
  normal: number[],
  offset: number,
  shade: number
) {
  const base = sink.count;
  for (let i = 0; i < 4; i += 1) {
    sink.positions.push(verts[i][0] - offset, verts[i][1] - offset, verts[i][2] - offset);
    sink.normals.push(normal[0], normal[1], normal[2]);
    sink.uvs.push(uvs[i][0], uvs[i][1]);
    sink.shades.push(shade);
  }
  sink.indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
  sink.count += 4;
}

function faceNormal(name: string): number[] {
  switch (name) {
    case "down": return [0, -1, 0];
    case "up": return [0, 1, 0];
    case "north": return [0, 0, -1];
    case "south": return [0, 0, 1];
    case "west": return [-1, 0, 0];
    default: return [1, 0, 0];
  }
}

// 原版按面方向的固定亮度：顶 1 底 0.5 南北 0.8 东西 0.6
function faceShade(name: string): number {
  switch (name) {
    case "up": return 1;
    case "down": return 0.5;
    case "north":
    case "south": return 0.8;
    default: return 0.6;
  }
}

function elementMatrix(rotation: Json | undefined): THREE.Matrix4 | null {
  if (!rotation) return null;
  const origin = new THREE.Vector3(rotation.origin[0], rotation.origin[1], rotation.origin[2]);
  const axis = rotation.axis as Axis;
  const matrix = new THREE.Matrix4().makeTranslation(origin.x, origin.y, origin.z);
  matrix.multiply(new THREE.Matrix4().makeRotationAxis(
    new THREE.Vector3(axis === "x" ? 1 : 0, axis === "y" ? 1 : 0, axis === "z" ? 1 : 0),
    THREE.MathUtils.degToRad(rotation.angle ?? 0)
  ));
  if (rotation.rescale) {
    const unit = new THREE.Vector3(axis === "x" ? 1 : 0, axis === "y" ? 1 : 0, axis === "z" ? 1 : 0);
    const moved = unit.clone().applyMatrix4(new THREE.Matrix4().makeRotationAxis(unit, THREE.MathUtils.degToRad(rotation.angle ?? 0)));
    const factor = 1 / Math.max(Math.abs(moved.x), Math.abs(moved.y), Math.abs(moved.z));
    matrix.multiply(new THREE.Matrix4().makeScale(
      axis === "y" || axis === "z" ? factor : 1,
      axis === "x" || axis === "z" ? factor : 1,
      axis === "x" || axis === "y" ? factor : 1
    ));
  }
  matrix.multiply(new THREE.Matrix4().makeTranslation(-origin.x, -origin.y, -origin.z));
  return matrix;
}

function sinkKey(texture: TextureRef, tint: THREE.Color | null): string {
  return `${texture.id}|${texture.translucent ? 1 : 0}|${tint ? tint.getHexString() : ""}`;
}

function buildSinks(
  resolved: Resolved,
  tintColors?: (THREE.Color | null)[],
  cull?: THREE.Matrix3
): Map<string, FaceSink> {
  const sinks = new Map<string, FaceSink>();
  const normal = new THREE.Vector3();
  for (const element of resolved.elements) {
    const from = element.from as number[];
    const to = element.to as number[];
    // 玻璃等方块模型带一层反向内壳，用于方块内部视角；图标只需要外表面
    if (cull && (from[0] > to[0] || from[1] > to[1] || from[2] > to[2])) continue;
    const matrix = elementMatrix(element.rotation);
    for (const [name, face] of Object.entries(element.faces ?? {}) as [string, Json][]) {
      if (!FACES.has(name)) continue;
      const texture = resolveTextureRef(resolved.textures, face.texture ?? "");
      if (!texture) continue;
      if (cull) {
        normal.set(...(faceNormal(name) as [number, number, number]));
        if (matrix) normal.transformDirection(matrix);
        if (normal.applyMatrix3(cull).z <= 0) continue;
      }
      const tintIndex = face.tintindex;
      const tint =
        typeof tintIndex === "number" && tintColors ? tintColors[tintIndex] ?? null : null;
      const key = sinkKey(texture, tint);
      const sink = sinks.get(key) ?? newSink(texture.id, tint, texture.translucent);
      sinks.set(key, sink);
      const uv = (face.uv as number[] | undefined) ?? defaultUv(name, from, to);
      const shift = Math.round(((face.rotation ?? 0) as number) / 90);
      const verts = faceVertices(name, from, to);
      const uvs: number[][] = [];
      for (let i = 0; i < 4; i += 1) {
        uvs.push(faceUv(uv, i, shift));
        if (matrix) {
          const v = new THREE.Vector3(verts[i][0], verts[i][1], verts[i][2]).applyMatrix4(matrix);
          verts[i] = [v.x, v.y, v.z];
        }
      }
      pushQuad(sink, verts, uvs, faceNormal(name), 8, faceShade(name));
    }
  }
  return sinks;
}

function buildGenerated(
  resolved: Resolved,
  cull?: THREE.Matrix3
): Map<string, FaceSink> {
  const sinks = new Map<string, FaceSink>();
  const normal = new THREE.Vector3();
  const from = [0, 0, 7.5];
  const to = [16, 16, 8.5];
  for (let layer = 0; layer < 5; layer += 1) {
    const texture = resolveTextureRef(resolved.textures, `#layer${layer}`);
    if (!texture) break;
    const key = sinkKey(texture, null);
    const sink = sinks.get(key) ?? newSink(texture.id, null, texture.translucent);
    sinks.set(key, sink);
    for (const [name, uv] of [["south", [0, 0, 16, 16]], ["north", [16, 0, 0, 16]]] as const) {
      if (cull) {
        normal.set(...(faceNormal(name) as [number, number, number]));
        if (normal.applyMatrix3(cull).z <= 0) continue;
      }
      const verts = faceVertices(name, from, to);
      const uvs: number[][] = [];
      for (let i = 0; i < 4; i += 1) uvs.push(faceUv([...uv], i, 0));
      pushQuad(sink, verts, uvs, faceNormal(name), 8, faceShade(name));
    }
  }
  return sinks;
}

function applyDisplay(group: THREE.Group, transform: Json | undefined) {
  if (!transform) return;
  const rotation = transform.rotation ?? [0, 0, 0];
  const translation = transform.translation ?? [0, 0, 0];
  const scale = transform.scale ?? [1, 1, 1];
  group.position.set(translation[0], translation[1], translation[2]);
  group.rotation.set(
    THREE.MathUtils.degToRad(rotation[0]),
    THREE.MathUtils.degToRad(rotation[1]),
    THREE.MathUtils.degToRad(rotation[2])
  );
  group.scale.set(scale[0], scale[1], scale[2]);
}

export interface RenderSpec {
  block?: string;
  item?: string;
  painting?: string;
  sprite?: string;
  spriteSize?: number;
  text?: string;
  lightning?: boolean;
  display?: "gui" | "ground" | "fixed" | "none";
  /** 图标模式：按面烘焙原版固定亮度，供选择器渲染 3D 方块 */
  icon?: boolean;
}

/** 3D 图标固定视角：俯 30°、水平 135°，模型北面朝左 */
export const ICON_PITCH = 30;
export const ICON_YAW = 135;

const ICON_CULL = new THREE.Matrix3().setFromMatrix4(
  new THREE.Matrix4().makeRotationFromEuler(
    new THREE.Euler(
      THREE.MathUtils.degToRad(ICON_PITCH),
      THREE.MathUtils.degToRad(ICON_YAW),
      0,
      "XYZ"
    )
  )
);

// 原版 GUI 物品渲染逐面亮度；display 变换后再用法线算会失真，图标模式直接烘焙到顶点
const FLAT_SHADE_VERT = /* glsl */ `
attribute float faceShade;
varying vec2 vUv;
varying float vShade;
void main() {
  vUv = uv;
  vShade = faceShade;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;

const FLAT_SHADE_FRAG = /* glsl */ `
uniform sampler2D map;
uniform vec3 tint;
varying vec2 vUv;
varying float vShade;
void main() {
  vec4 tex = texture2D(map, vUv);
  if (tex.a < 0.1) discard;
  gl_FragColor = vec4(tex.rgb * vShade * tint, tex.a);
}
`;

function makeFaceShadeMaterial(
  texture: THREE.Texture,
  translucent: boolean,
  tint: THREE.Color | null
): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: {
      map: { value: texture },
      tint: { value: (tint ?? new THREE.Color(1, 1, 1)).clone() }
    },
    vertexShader: FLAT_SHADE_VERT,
    fragmentShader: FLAT_SHADE_FRAG,
    side: THREE.DoubleSide,
    transparent: translucent,
    depthWrite: !translucent
  });
}

function colorFromArgb(value: number): THREE.Color {
  const argb = value >>> 0;
  return new THREE.Color(
    ((argb >> 16) & 255) / 255,
    ((argb >> 8) & 255) / 255,
    (argb & 255) / 255
  );
}

// 26.3 物品染色来源：常量色与草地色；草地/树叶默认取原版温湿度 (0.5, 1.0) 的颜色
function resolveItemTints(json: Json): (THREE.Color | null)[] {
  const list = Array.isArray(json.model?.tints)
    ? json.model.tints
    : Array.isArray(json.tints)
      ? json.tints
      : [];
  return list.map((entry: Json | null) => {
    if (!entry) return null;
    if (typeof entry.default === "number") return colorFromArgb(entry.default);
    switch (entry.type) {
      case "minecraft:constant":
        return typeof entry.value === "number" ? colorFromArgb(entry.value) : null;
      case "minecraft:grass":
        return colorFromArgb(0x91bd59);
      case "minecraft:foliage":
        return colorFromArgb(0x48b518);
      case "minecraft:water":
        return colorFromArgb(0x3f76e4);
      default:
        return null;
    }
  });
}

function quadModel(textureName: string, min: [number, number, number], max: [number, number, number]): BuiltModel {
  const [x1, y1, z1] = min;
  const [x2, y2, z2] = max;
  const geometry = new THREE.BufferGeometry();
  const vertices = [
    x1, y1, z1, x2, y1, z1, x2, y2, z1, x1, y2, z1,
    x2, y1, z2, x1, y1, z2, x1, y2, z2, x2, y2, z2
  ];
  const uvs = [0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 1, 0, 1, 1, 0, 1];
  const normals = [0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1];
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(vertices, 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3));
  geometry.setIndex([0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
  const tex = textures.get(textureName);
  const mat = makeMaterial(tex ?? new THREE.Texture(), false);
  const mesh = new THREE.Mesh(geometry, mat);
  const group = new THREE.Group();
  group.add(mesh);
  return {
    group,
    bones: new Map(),
    rest: new Map(),
    decorMeshes: new Map(),
    decorDefs: new Map(),
    baseMeshes: [],
    track: () => {},
    dispose: () => {
      geometry.dispose();
      mat.dispose();
    }
  };
}

function buildLightning(): BuiltModel {
  let seed = 0x5eed;
  const random = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  const group = new THREE.Group();
  const segments = 8;
  const step = 16;
  let x = 0;
  let z = 0;
  const points: number[][] = [];
  for (let i = 0; i <= segments; i += 1) {
    points.push([x, -i * step, z]);
    x += (random() - 0.5) * 10;
    z += (random() - 0.5) * 10;
  }
  const build = (width: number, opacity: number) => {
    const positions: number[] = [];
    const indices: number[] = [];
    const colors: number[] = [];
    for (let i = 0; i < points.length - 1; i += 1) {
      const a = points[i];
      const b = points[i + 1];
      const base = i * 4;
      const w = width;
      positions.push(a[0] - w, a[1], a[2], a[0] + w, a[1], a[2], b[0] + w, b[1], b[2], b[0] - w, b[1], b[2]);
      indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
      for (let k = 0; k < 4; k += 1) colors.push(0.55, 0.72, 1);
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
    const material = new THREE.MeshBasicMaterial({
      vertexColors: true,
      transparent: true,
      opacity,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      side: THREE.DoubleSide
    });
    group.add(new THREE.Mesh(geometry, material));
    return [geometry, material] as const;
  };
  const disposables: THREE.BufferGeometry[] = [];
  const mats: THREE.Material[] = [];
  for (const [width, opacity] of [[6, 0.15], [2, 0.45], [0.7, 1]] as const) {
    const [g, m] = build(width, opacity);
    disposables.push(g);
    mats.push(m);
  }
  group.position.y = 8 * 16;
  return {
    group,
    bones: new Map(),
    rest: new Map(),
    decorMeshes: new Map(),
    decorDefs: new Map(),
    baseMeshes: [],
    track: () => {},
    dispose: () => {
      for (const g of disposables) g.dispose();
      for (const m of mats) m.dispose();
    }
  };
}

export async function loadRenderModel(spec: RenderSpec): Promise<BuiltModel> {
  if (spec.text !== undefined) return buildTextModel(spec.text);
  if (spec.lightning) return buildLightning();
  if (spec.painting) {
    const data = await fetchJson(`minecraft/data/painting_variant/${stripNs(spec.painting)}.json`);
    const asset = stripNs(data.asset_id as string);
    const textureName = `painting/${asset}.png`;
    await loadTexture(textureName);
    const width = (data.width as number) * 16;
    const height = (data.height as number) * 16;
    return quadModel(textureName, [-width / 2, -height / 2, 0], [width / 2, height / 2, 0]);
  }
  if (spec.sprite) {
    const textureName = spec.sprite.endsWith(".png") ? spec.sprite : `${spec.sprite}.png`;
    await loadTexture(textureName);
    const size = spec.spriteSize ?? 16;
    return quadModel(textureName, [-size / 2, -size / 2, 0], [size / 2, size / 2, 0]);
  }
  let modelId: string;
  let tintColors: (THREE.Color | null)[] | undefined;
  if (spec.block) {
    modelId = spec.block;
  } else if (spec.item) {
    const itemJson = await fetchJson(`minecraft/items/${stripNs(spec.item)}.json`);
    modelId = await itemModelId(spec.item);
    tintColors = resolveItemTints(itemJson);
  } else {
    throw new Error("缺少 block/item 模型引用");
  }

  const resolved = await resolveChain(stripNs(modelId));
  // 固定视角下只保留朝向相机的面，半透明方块也不会透出背面
  const iconCull = spec.icon ? ICON_CULL : undefined;
  const sinks = resolved.generated || resolved.elements.length === 0
    ? buildGenerated(resolved, iconCull)
    : buildSinks(resolved, tintColors, iconCull);

  const textureNames = new Set([...sinks.values()].map((sink) => sink.texture));
  await Promise.all([...textureNames].map((name) => loadTexture(`${name}.png`)));
  if (spec.icon) {
    for (const name of textureNames) useFirstFrame(`${name}.png`);
  }

  const group = new THREE.Group();
  const disposables: Array<{ dispose: () => void }> = [];
  for (const sink of sinks.values()) {
    if (!sink.count) continue;
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(sink.positions, 3));
    geometry.setAttribute("normal", new THREE.Float32BufferAttribute(sink.normals, 3));
    geometry.setAttribute("uv", new THREE.Float32BufferAttribute(sink.uvs, 2));
    if (spec.icon) {
      geometry.setAttribute("faceShade", new THREE.Float32BufferAttribute(sink.shades, 1));
    }
    geometry.setIndex(sink.indices);
    const texture = textures.get(`${sink.texture}.png`);
    if (!texture) continue;
    const material = spec.icon
      ? makeFaceShadeMaterial(texture, sink.translucent, sink.tint)
      : makeMaterial(texture, false, sink.translucent, sink.tint ?? undefined);
    const mesh = new THREE.Mesh(geometry, material);
    group.add(mesh);
    disposables.push(geometry, material);
  }
  if (spec.display !== "none") {
    applyDisplay(group, resolved.display[spec.display ?? "ground"]);
  }
  return {
    group,
    bones: new Map(),
    rest: new Map(),
    decorMeshes: new Map(),
    decorDefs: new Map(),
    baseMeshes: [],
    track: () => {},
    dispose: () => {
      for (const item of disposables) item.dispose();
    }
  };
}
