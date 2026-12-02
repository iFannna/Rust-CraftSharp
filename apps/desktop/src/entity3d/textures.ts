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
