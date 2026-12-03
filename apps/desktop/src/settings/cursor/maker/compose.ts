/** 浏览器端预览合成，逐像素复刻 Rust 渲染的映射与采样，拖动期间与最终帧一致 */

import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/lib/runtime";
import { sourceImageData, type CursorDesign } from "@/settings/cursor/api";

export interface Sprite {
  width: number;
  height: number;
  data: Uint8ClampedArray;
  longest: number;
}

export interface ComposeTransform {
  scale: number;
  rotation: number;
  x: number;
  y: number;
  flipX: boolean;
  flipY: boolean;
}

const spriteCache = new Map<string, Promise<Sprite>>();

export function spriteSourceKey(source: CursorDesign["source"]): string {
  return source.kind === "texture" ? `t:${source.path}` : `i:${source.data}`;
}

function decode(url: string): Promise<Sprite> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    // 贴图走自定义协议，需以 CORS 方式取图才能读出像素
    image.crossOrigin = "anonymous";
    image.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        const context = canvas.getContext("2d");
        if (!context) {
          reject(new Error("无法创建画布"));
          return;
        }
        context.drawImage(image, 0, 0);
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        resolve({
          width: canvas.width,
          height: canvas.height,
          data,
          longest: Math.max(canvas.width, canvas.height)
        });
      } catch (reason) {
        reject(reason instanceof Error ? reason : new Error(String(reason)));
      }
    };
    image.onerror = () => reject(new Error(`图标加载失败：${url.slice(0, 64)}`));
    image.src = url;
  });
}

interface SpriteView {
  width: number;
  height: number;
  pixels: string;
}

/** 由 Rust 给出与预览渲染完全相同的源图像素，避免裁剪、缩限和 alpha 往返误差 */
async function decodeSource(source: CursorDesign["source"]): Promise<Sprite> {
  const encoded = await sourceImageData(source);
  if (isTauri()) {
    try {
      const view = await invoke<SpriteView>("cursor_custom_sprite", {
        source: encoded,
        texture: source.kind === "texture"
      });
      const binary = atob(view.pixels);
      const data = new Uint8ClampedArray(binary.length);
      for (let index = 0; index < binary.length; index += 1) {
        data[index] = binary.charCodeAt(index);
      }
      return {
        width: view.width,
        height: view.height,
        data,
        longest: Math.max(view.width, view.height)
      };
    } catch {
      // 命令不可用时退回浏览器解码
    }
  }
  const url = encoded.startsWith("data:") ? encoded : `data:image/png;base64,${encoded}`;
  return decode(url);
}

export function loadSprite(source: CursorDesign["source"]): Promise<Sprite> {
  const key = spriteSourceKey(source);
  const cached = spriteCache.get(key);
  if (cached) return cached;
  const task = decodeSource(source);
  spriteCache.set(key, task);
  task.catch(() => spriteCache.delete(key));
  return task;
}

export function parseOutlineColor(value: string): [number, number, number, number] | null {
  const hex = value.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]+$/.test(hex) || (hex.length !== 6 && hex.length !== 8)) return null;
  const channel = (from: number) => parseInt(hex.slice(from, from + 2), 16);
  if (hex.length === 6) return [channel(0), channel(2), channel(4), 255];
  return [channel(2), channel(4), channel(6), channel(0)];
}

const outlineCache = new WeakMap<Sprite, Map<string, Sprite>>();

/** 与 Rust outline_sprite 一致：向外扩 pad 像素，保持 longest 不变 */
export function outlineSprite(sprite: Sprite, width: number, color: string): Sprite {
  const pad = Math.min(3, Math.max(0, Math.floor(width)));
  if (pad === 0) return sprite;
  const key = `${pad}:${color}`;
  const cached = outlineCache.get(sprite)?.get(key);
  if (cached) return cached;

  const rgba = parseOutlineColor(color) ?? [0x18, 0x14, 0x12, 0xff];
  const src = sprite.data;
  const srcWidth = sprite.width;
  const srcHeight = sprite.height;
  const outWidth = srcWidth + pad * 2;
  const outHeight = srcHeight + pad * 2;
  const data = new Uint8ClampedArray(outWidth * outHeight * 4);

  const opaque = (x: number, y: number): boolean =>
    x >= 0 && y >= 0 && x < srcWidth && y < srcHeight && src[(y * srcWidth + x) * 4 + 3] > 0;

  for (let y = 0; y < outHeight; y += 1) {
    for (let x = 0; x < outWidth; x += 1) {
      const sx = x - pad;
      const sy = y - pad;
      const target = (y * outWidth + x) * 4;
      if (opaque(sx, sy)) {
        const from = (sy * srcWidth + sx) * 4;
        data[target] = src[from];
        data[target + 1] = src[from + 1];
        data[target + 2] = src[from + 2];
        data[target + 3] = src[from + 3];
        continue;
      }
      let edge = false;
      for (let oy = -pad; oy <= pad && !edge; oy += 1) {
        for (let ox = -pad; ox <= pad; ox += 1) {
          if (opaque(sx + ox, sy + oy)) {
            edge = true;
            break;
          }
        }
      }
      if (edge) {
        data[target] = rgba[0];
        data[target + 1] = rgba[1];
        data[target + 2] = rgba[2];
        data[target + 3] = rgba[3];
      }
    }
  }

  const result: Sprite = { width: outWidth, height: outHeight, data, longest: sprite.longest };
  const entries = outlineCache.get(sprite) ?? new Map<string, Sprite>();
  entries.set(key, result);
  outlineCache.set(sprite, entries);
  return result;
}

// 拖动期间每帧复用同一块像素缓冲，避免高频分配
const imageDataCache = new Map<number, ImageData>();

function imageDataFor(size: number): ImageData {
  const cached = imageDataCache.get(size);
  if (cached) {
    cached.data.fill(0);
    return cached;
  }
  const created = new ImageData(size, size);
  imageDataCache.set(size, created);
  return created;
}

function clamp(value: number, min: number, max: number): number {
  return Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : min;
}

function roundTo(value: number, digits: number): number {
  const factor = 10 ** digits;
  return (Math.sign(value) * Math.round(Math.abs(value) * factor)) / factor;
}

/** 与 Rust Design::normalized 一致：先夹取再取整，保证和最终帧同一输入 */
function normalize(value: number, min: number, max: number, digits: number): number {
  return roundTo(clamp(value, min, max), digits);
}

/** 与 Rust compose 一致：目标像素反算源贴图坐标，最近邻采样 */
export function composeSprite(sprite: Sprite, transform: ComposeTransform, size: number): ImageData {
  const image = imageDataFor(size);
  const data = image.data;
  const raw = sprite.data;
  const spriteWidth = sprite.width;
  const spriteHeight = sprite.height;
  const scaleValue = normalize(transform.scale, 0.1, 1.6, 2);
  const rotationValue = normalize(transform.rotation, -360, 360, 1);
  const xValue = normalize(transform.x, 0, 1, 3);
  const yValue = normalize(transform.y, 0, 1, 3);
  const factor = (scaleValue * size) / Math.max(1, sprite.longest);
  const scale = factor <= 0 ? Number.EPSILON : factor;
  const rad = (rotationValue * Math.PI) / 180;
  const sin = Math.sin(rad);
  const cos = Math.cos(rad);
  const centerX = xValue * size;
  const centerY = yValue * size;
  const halfWidth = spriteWidth / 2;
  const halfHeight = spriteHeight / 2;

  for (let dy = 0; dy < size; dy += 1) {
    const v = (dy + 0.5 - centerY) / scale;
    for (let dx = 0; dx < size; dx += 1) {
      const u = (dx + 0.5 - centerX) / scale;
      let ru = u * cos + v * sin;
      let rv = -u * sin + v * cos;
      if (transform.flipX) ru = -ru;
      if (transform.flipY) rv = -rv;
      const sx = Math.floor(ru + halfWidth);
      const sy = Math.floor(rv + halfHeight);
      if (sx < 0 || sy < 0 || sx >= spriteWidth || sy >= spriteHeight) continue;
      const from = (sy * spriteWidth + sx) * 4;
      if (raw[from + 3] === 0) continue;
      const target = (dy * size + dx) * 4;
      data[target] = raw[from];
      data[target + 1] = raw[from + 1];
      data[target + 2] = raw[from + 2];
      data[target + 3] = raw[from + 3];
    }
  }

  return image;
}
