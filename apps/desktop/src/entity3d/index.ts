// 实体渲染对外接口：资源注册表 + EntityView
import * as THREE from "three";
import { buildModel, type BuiltModel, type ModelDef } from "./model";
import { AnimationPlayer, type AnimationClip } from "./animation";
import { createScene, type SceneKit } from "./scene";
import { ENTITIES, PLAYER_SKINS, type EntityId } from "./catalog";
import { animationFiles, assetUrl, modelFiles, textureUrl } from "@/lib/assets";

export { ENTITIES, PLAYER_SKINS };
export type { EntityId };

const models = new Map<string, ModelDef>();
const animations = new Map<string, Map<string, AnimationClip>>();
let loading: Promise<void> | null = null;

async function fetchJson<T>(rel: string): Promise<T> {
  const response = await fetch(assetUrl(rel));
  if (!response.ok) throw new Error(`资源加载失败：${rel}`);
  return (await response.json()) as T;
}

/** 模型与动作按需从安装目录读取，首次渲染前完成一次 */
export function ensureAssets(): Promise<void> {
  loading ??= Promise.all([
    Promise.all(
      modelFiles.map(async (rel) => {
        const name = rel.slice(rel.lastIndexOf("/") + 1, -5);
        models.set(name, await fetchJson<ModelDef>(`minecraft/models/${rel}`));
      })
    ),
    Promise.all(
      animationFiles.map(async (rel) => {
        const parts = rel.split("/");
        const name = parts[parts.length - 1].slice(0, -5);
        const entity = parts[parts.length - 2];
        const clip = await fetchJson<AnimationClip>(`minecraft/animations/${rel}`);
        if (!animations.has(entity)) animations.set(entity, new Map());
        animations.get(entity)!.set(name, clip);
      })
    )
  ]).then(() => undefined);
  return loading;
}

const loader = new THREE.TextureLoader();
const textures = new Map<string, THREE.Texture>();

function prepare(texture: THREE.Texture) {
  texture.magFilter = THREE.NearestFilter;
  texture.minFilter = THREE.NearestFilter;
  texture.generateMipmaps = false;
  texture.colorSpace = THREE.NoColorSpace;
  return texture;
}

export async function loadTexture(name: string): Promise<void> {
  if (textures.has(name)) return;
  textures.set(name, prepare(await loader.loadAsync(textureUrl(name))));
}

// 只加载已注册模型引用的贴图，其余贴图留在磁盘按需读取
export async function loadTextures(): Promise<void> {
  const needed = new Set<string>();
  for (const def of models.values()) {
    needed.add(def.texture);
    for (const bone of def.bones) {
      for (const cube of bone.cubes) if (cube.texture) needed.add(cube.texture);
    }
  }
  await Promise.all([...needed].map((name) => loadTexture(name)));
}

export async function loadSkinTexture(url: string): Promise<string> {
  const key = `custom:${url}`;
  if (!textures.has(key)) textures.set(key, prepare(await loader.loadAsync(url)));
  return key;
}

export function modelIdFor(entity: EntityId, slim: boolean): string {
  return entity === "player" ? (slim ? "player_slim" : "player_wide") : entity;
}

export function animationsFor(entity: EntityId): string[] {
  const key = entity === "player" ? "player_wide" : entity;
  const names = animationFiles
    .filter((path) => path.startsWith(`${key}/`))
    .map((path) => path.slice(path.lastIndexOf("/") + 1, -5));
  // 待机排第一，作为默认姿态
  names.sort((a, b) => (a === "idle" ? -1 : b === "idle" ? 1 : a.localeCompare(b)));
  return names;
}

export function skinTextureKey(skin: string, slim: boolean): string {
  return `entity/player/${slim ? "slim" : "wide"}/${skin}.png`;
}

export class EntityView {
  readonly kit: SceneKit;
  readonly player = new AnimationPlayer();
  model: BuiltModel | null = null;
  entity: EntityId = "player";
  currentAnimation = "";
  private slim = false;
  private look = { yaw: 0, pitch: 0, headPitch: 0 };
  private cameraMode: "player" | "fit" = "fit";

  constructor(canvas: HTMLCanvasElement, kind: "ortho" | "persp") {
    this.kit = createScene(canvas, kind);
  }

  async load(entity: EntityId, options: { slim?: boolean; skin?: string; skinUrl?: string } = {}) {
    await ensureAssets();
    const id = modelIdFor(entity, !!options.slim);
    const def = models.get(id);
    if (!def) throw new Error(`unknown model ${id}`);
    let textureKey = def.texture;
    if (entity === "player") {
      if (options.skinUrl) {
        textureKey = await loadSkinTexture(options.skinUrl);
      } else {
        textureKey = skinTextureKey(options.skin ?? "steve", !!options.slim);
        await loadTexture(textureKey);
      }
    }
    const resolved: ModelDef = { ...def, texture: textureKey };
    this.model?.dispose();
    if (this.model) this.kit.scene.remove(this.model.group);
    this.model = buildModel(resolved, textures);
    this.kit.scene.add(this.model.group);
    this.entity = entity;
    this.slim = !!options.slim;
    this.cameraMode = entity === "player" ? "player" : "fit";
    const names = animationsFor(entity);
    this.currentAnimation = names[0] ?? "";
    this.player.play(animations.get(id)?.get(names[0]) ?? null);
    this.reframe();
  }

  setAnimation(name: string) {
    const id = modelIdFor(this.entity, this.slim);
    const clip = animations.get(id)?.get(name);
    this.currentAnimation = clip ? name : "";
    this.player.play(clip ?? null);
  }

  setLook(yaw: number, pitch: number, headPitch: number) {
    this.look = { yaw, pitch, headPitch };
  }

  reframe() {
    if (this.model) this.kit.frame(this.model, this.cameraMode);
  }

  resize(width: number, height: number) {
    this.kit.resize(width, height);
    this.reframe();
  }

  render(dt: number) {
    if (!this.model) return;
    this.player.update(dt);
    this.player.apply(this.model);
    // 注视作用于整个模型组，头部再绕脖子额外俯仰
    this.model.group.rotation.set(
      THREE.MathUtils.degToRad(this.look.pitch),
      THREE.MathUtils.degToRad(this.look.yaw),
      0
    );
    const head = this.model.bones.get("head");
    if (head) head.rotation.x += THREE.MathUtils.degToRad(this.look.headPitch);
    this.kit.renderer.render(this.kit.scene, this.kit.camera);
  }

  dispose() {
    this.model?.dispose();
    this.kit.dispose();
  }
}