// 文本展示实体：解析 26.3 默认字体的 ascii 位图 provider，生成字形四边形
import * as THREE from "three";
import { assetUrl } from "@/lib/assets";
import { makeMaterial, type BuiltModel } from "./model";
import { loadTexture, textures } from "./textures";

type Json = Record<string, any>;

interface Glyph {
  u0: number;
  v0: number;
  u1: number;
  v1: number;
  advance: number;
}

const PIXEL = 0.4; // 原版 0.025 方块/字体像素，本项目 16px = 1 方块
const LINE_HEIGHT = 10;
const CELL = 8;

let glyphPromise: Promise<Map<number, Glyph>> | null = null;

async function fetchJson(rel: string): Promise<Json> {
  const response = await fetch(assetUrl(rel));
  if (!response.ok) throw new Error(`字体加载失败：${rel}`);
  return (await response.json()) as Json;
}

async function glyphs(): Promise<Map<number, Glyph>> {
  glyphPromise ??= (async () => {
    const font = await fetchJson("minecraft/font/include/default.json");
    const provider = (font.providers as Json[]).find((item) => String(item.file ?? "").includes("ascii.png"));
    if (!provider) throw new Error("ascii 字体 provider 缺失");
    await loadTexture("font/ascii.png");
    const texture = textures.get("font/ascii.png");
    const image = texture?.image as HTMLImageElement | undefined;
    if (!image) throw new Error("ascii 字体贴图未加载");
    const columns = Math.round(image.width / CELL);
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const ctx = canvas.getContext("2d")!;
    ctx.drawImage(image, 0, 0);
    const data = ctx.getImageData(0, 0, image.width, image.height).data;
    const result = new Map<number, Glyph>();
    for (let code = 0; code < columns * columns; code += 1) {
      const col = code % columns;
      const row = Math.floor(code / columns);
      let width = 0;
      for (let x = CELL - 1; x >= 0 && !width; x -= 1) {
        for (let y = 0; y < CELL; y += 1) {
          const alpha = data[((row * CELL + y) * image.width + col * CELL + x) * 4 + 3];
          if (alpha > 0) {
            width = x + 1;
            break;
          }
        }
      }
      const advance = code === 32 ? 4 : width === 0 ? 0 : width + 1;
      result.set(code, {
        u0: (col * CELL) / image.width,
        u1: ((col + 1) * CELL) / image.width,
        v0: 1 - (row * CELL) / image.height,
        v1: 1 - ((row + 1) * CELL) / image.height,
        advance
      });
    }
    return result;
  })();
  return glyphPromise;
}

function lineWidth(map: Map<number, Glyph>, line: string): number {
  let width = 0;
  for (const ch of line) width += map.get(ch.codePointAt(0) ?? 32)?.advance ?? 0;
  return Math.max(0, width - 1);
}

export async function buildTextModel(text: string): Promise<BuiltModel> {
  const map = await glyphs();
  const texture = textures.get("font/ascii.png")!;
  const lines = text.split("\n");
  const widths = lines.map((line) => lineWidth(map, line));
  const width = Math.max(0, ...widths);
  const height = lines.length * LINE_HEIGHT - 1;
  const group = new THREE.Group();
  const disposables: Array<{ dispose: () => void }> = [];

  const background = new THREE.Mesh(
    new THREE.PlaneGeometry((width + 2) * PIXEL, (height + 2) * PIXEL),
    new THREE.MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.25, depthWrite: false, side: THREE.DoubleSide })
  );
  background.position.set(0, 0, -0.05);
  group.add(background);
  disposables.push(background.geometry, background.material as THREE.Material);

  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  let count = 0;
  const top = (height * PIXEL) / 2;

  lines.forEach((line, index) => {
    let x = -(widths[index] * PIXEL) / 2;
    const y0 = top - index * LINE_HEIGHT * PIXEL;
    for (const ch of line) {
      const glyph = map.get(ch.codePointAt(0) ?? 32);
      if (!glyph) continue;
      const glyphWidth = Math.max(0, glyph.advance - 1);
      if (glyphWidth > 0) {
        const w = glyphWidth * PIXEL;
        const h = CELL * PIXEL;
        const base = count;
        positions.push(x, y0, 0, x + w, y0, 0, x + w, y0 - h, 0, x, y0 - h, 0);
        uvs.push(glyph.u0, glyph.v0, glyph.u1, glyph.v0, glyph.u1, glyph.v1, glyph.u0, glyph.v1);
        indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
        count += 4;
      }
      x += glyph.advance * PIXEL;
    }
  });

  if (count) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
    geometry.setAttribute("normal", new THREE.Float32BufferAttribute(new Array(count * 3).fill(0).map((_, i) => (i % 3 === 2 ? 1 : 0)), 3));
    geometry.setIndex(indices);
    const material = makeMaterial(texture, true);
    group.add(new THREE.Mesh(geometry, material));
    disposables.push(geometry, material);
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
