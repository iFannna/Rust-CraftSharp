// 3D 图标的面明暗材质与纯色/贴图方块模型。
import * as THREE from "three";
import { makeMaterial, type BuiltModel } from "./model";
import { textures } from "./textures";

type Json = Record<string, any>;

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

export function makeFaceShadeMaterial(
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

export function resolveItemTints(json: Json): (THREE.Color | null)[] {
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

export function quadModel(textureName: string, min: [number, number, number], max: [number, number, number]): BuiltModel {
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

export function buildLightning(): BuiltModel {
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
