// 贴图加载与缓存，实体模型与方块/物品模型共用
import * as THREE from "three";
import { textureUrl } from "@/lib/assets";

const loader = new THREE.TextureLoader();
const textures = new Map<string, THREE.Texture>();

function prepare(texture: THREE.Texture) {
  texture.magFilter = THREE.NearestFilter;
  texture.minFilter = THREE.NearestFilter;
  texture.generateMipmaps = false;
  texture.colorSpace = THREE.NoColorSpace;
  return texture;
}

export function cachedTexture(name: string): THREE.Texture | undefined {
  return textures.get(name);
}

/** 竖向动画帧条只取首帧：v 方向截到顶部一段 */
export function useFirstFrame(name: string) {
  const texture = textures.get(name);
  const image = texture?.image as { width: number; height: number } | undefined;
  if (!texture || !image || image.height <= image.width) return;
  const fraction = image.width / image.height;
  texture.repeat.set(1, fraction);
  texture.offset.set(0, 1 - fraction);
}

export async function loadTexture(name: string): Promise<void> {
  if (textures.has(name)) return;
  textures.set(name, prepare(await loader.loadAsync(textureUrl(name))));
}

export async function loadSkinTexture(url: string): Promise<string> {
  const key = `custom:${url}`;
  if (!textures.has(key)) textures.set(key, prepare(await loader.loadAsync(url)));
  return key;
}

export { textures };
