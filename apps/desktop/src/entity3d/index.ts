// 实体渲染对外接口：资源按实体懒加载 + EntityView
import * as THREE from "three";
import { buildModel, makeMaterial, type BuiltModel, type ModelDef } from "./model";
import { AnimationPlayer, type AnimationClip } from "./animation";
import { createScene, type SceneKit } from "./scene";
import { createHitboxOverlay, findHitbox, type HitboxDef } from "./hitbox";
import { ENTITIES, GROUPS, PLAYER_SKINS, findEntity, findVariant, type EntityId } from "./catalog";
import { animationFiles, assetUrl, modelFiles } from "@/lib/assets";
import { loadTexture, loadSkinTexture, textures } from "./textures";
import { loadRenderModel } from "./blockModel";

export { loadTexture, loadSkinTexture };
export { entitySoundEvents, entitySoundVariantOptions, playEntitySound, randomVoicePitch, stopEntitySounds } from "./sounds";

export { ENTITIES, GROUPS, PLAYER_SKINS, findEntity };
export type { EntityId };

const modelSet = new Set(
  modelFiles.map((rel) => rel.slice(rel.lastIndexOf("/") + 1, -5))
);
const animationSet = new Map<string, string[]>();
for (const rel of animationFiles) {
  const parts = rel.split("/");
  const name = parts[parts.length - 1].slice(0, -5);
  const entity = parts[parts.length - 2];
  if (!animationSet.has(entity)) animationSet.set(entity, []);
  animationSet.get(entity)!.push(name);
}

const models = new Map<string, ModelDef>();
const modelLoading = new Map<string, Promise<ModelDef>>();
const animations = new Map<string, Map<string, AnimationClip>>();

// 与原版渲染层顺序一致：群系层在前、职业层在后、装备层压在最上
function decorOrder(texture: string): number {
  if (texture.includes("/type/")) return 1;
  if (texture.includes("/profession")) return 2;
  if (texture.includes("/equipment/")) return 3;
  return 2;
}

async function fetchJson<T>(rel: string): Promise<T> {
  const response = await fetch(assetUrl(rel));
  if (!response.ok) throw new Error(`资源加载失败：${rel}`);
  return (await response.json()) as T;
}

function loadModel(id: string): Promise<ModelDef> {
  const cached = models.get(id);
  if (cached) return Promise.resolve(cached);
  let pending = modelLoading.get(id);
  if (!pending) {
    if (!modelSet.has(id)) return Promise.reject(new Error(`unknown model ${id}`));
    pending = fetchJson<ModelDef>(`minecraft/models/entity/${id}.json`).then((def) => {
      models.set(id, def);
      modelLoading.delete(id);
      return def;
    });
    modelLoading.set(id, pending);
  }
  return pending;
}

async function loadAnimations(entity: string): Promise<Map<string, AnimationClip>> {
  const cached = animations.get(entity);
  if (cached) return cached;
  const clips = new Map<string, AnimationClip>();
  animations.set(entity, clips);
  const names = animationSet.get(entity) ?? [];
  await Promise.all(
    names.map(async (name) => {
      clips.set(name, await fetchJson<AnimationClip>(`minecraft/animations/${entity}/${name}.json`));
    })
  );
  return clips;
}

async function loadModelTextures(def: ModelDef, override?: string): Promise<string> {
  const needed = new Set<string>();
  needed.add(override ?? def.texture);
  for (const bone of def.bones) {
    for (const cube of bone.cubes) if (cube.texture) needed.add(cube.texture);
  }
  await Promise.all([...needed].map((name) => loadTexture(name)));
  return override ?? def.texture;
}

export function animationsFor(entity: EntityId): string[] {
  const key = entity === "player" ? "player_wide" : entity;
  const names = [...(animationSet.get(key) ?? [])];
  // 待机排第一，作为默认姿态
  names.sort((a, b) => (a === "idle" ? -1 : b === "idle" ? 1 : a.localeCompare(b)));
  return names;
}

export function skinTextureKey(skin: string, slim: boolean): string {
  return `entity/player/${slim ? "slim" : "wide"}/${skin}.png`;
}

// 玩家碰撞箱按当前动作取姿态，与原版姿势一致
const HITBOX_POSES: Record<string, string> = {
  crouch: "CROUCHING",
  sleep: "SLEEPING",
  swim: "SWIMMING",
  fly: "FALL_FLYING",
  death: "DYING"
};

export class EntityView {
  readonly kit: SceneKit;
  readonly player = new AnimationPlayer();
  model: BuiltModel | null = null;
  entity: EntityId = "player";
  currentAnimation = "";
  private slim = false;
  private baby = false;
  private look = { yaw: 0, pitch: 0, headPitch: 0 };
  private gaze: THREE.Vector3 | null = null;
  private cameraMode: "player" | "fit" = "fit";
  private hitboxDef: HitboxDef | null = null;
  private hitboxVisible = false;
  private hitboxLayer: THREE.Group | null = null;
  private hitboxDispose: (() => void) | null = null;

  constructor(canvas: HTMLCanvasElement, kind: "ortho" | "persp") {
    this.kit = createScene(canvas, kind);
  }

  async load(
    entity: EntityId,
    options: { slim?: boolean; skin?: string; skinUrl?: string; variant?: string; baby?: boolean } = {}
  ) {
    if (entity !== "player") {
      const entry = findEntity(entity);
      const variant = findVariant(entry, options.variant);
      if (variant.block || variant.item || variant.painting || variant.sprite || variant.text !== undefined || variant.lightning) {
        const built = await loadRenderModel({
          block: variant.block,
          item: variant.item,
          painting: variant.painting,
          sprite: variant.sprite,
          spriteSize: variant.spriteSize,
          text: variant.text,
          lightning: variant.lightning,
          display: variant.display ?? (variant.item ? "ground" : "none")
        });
        if (variant.overlayItem) {
          const overlay = await loadRenderModel({ item: variant.overlayItem, display: "fixed" });
          overlay.group.position.z = 8.5;
          built.group.add(overlay.group);
          const dispose = built.dispose;
          built.dispose = () => {
            overlay.dispose();
            dispose();
          };
        }
        this.model?.dispose();
        if (this.model) this.kit.scene.remove(this.model.group);
        this.model = built;
        if (variant.scale) built.group.scale.multiplyScalar(variant.scale);
        if (variant.offsetY) built.group.position.y += variant.offsetY;
        built.group.userData.baseScale = built.group.scale.clone();
        this.kit.scene.add(built.group);
        this.entity = entity;
        this.slim = false;
        this.baby = false;
        this.hitboxDef = findHitbox(entity, variant.id) ?? null;
        this.cameraMode = "fit";
        this.currentAnimation = "";
        this.player.play(null);
        this.reframe();
        this.refreshHitbox();
        return;
      }
    }

    const animationKey = entity === "player" ? (options.slim ? "player_slim" : "player_wide") : entity;
    const [def, clips] = await Promise.all([this.resolveModel(entity, options), loadAnimations(animationKey)]);

    let textureKey: string;
    if (entity === "player") {
      if (options.skinUrl) {
        textureKey = await loadSkinTexture(options.skinUrl);
      } else {
        textureKey = skinTextureKey(options.skin ?? "steve", !!options.slim);
        await loadTexture(textureKey);
      }
    } else {
      const entry = findEntity(entity);
      const variant = findVariant(entry, options.variant);
      const baby = !!options.baby && !!variant.babyModel;
      textureKey = await loadModelTextures(def, baby ? variant.babyTexture : variant.texture);
    }

    const resolved: ModelDef = { ...def, texture: textureKey };
    this.model?.dispose();
    if (this.model) this.kit.scene.remove(this.model.group);
    this.model = buildModel(resolved, textures);
    this.model.group.scale.setScalar(def.groupScale ?? 1);
    this.model.group.position.y = def.groupOffsetY ?? 0;
    this.model.group.userData.baseScale = this.model.group.scale.clone();
    this.kit.scene.add(this.model.group);
    this.entity = entity;
    this.slim = !!options.slim;
    this.baby = false;
    if (entity === "player") {
      this.hitboxDef = findHitbox("player", options.slim ? "slim" : "wide") ?? null;
    } else {
      const variant = findVariant(findEntity(entity), options.variant);
      this.baby = !!options.baby && !!variant.babyModel;
      this.hitboxDef = findHitbox(entity, variant.id) ?? null;
    }
    this.cameraMode = entity === "player" ? "player" : "fit";
    const names = animationsFor(entity);
    this.currentAnimation = names[0] ?? "";
    this.player.play(clips.get(names[0] ?? "") ?? null);
    this.player.snap();
    this.reframe();
    this.refreshHitbox();
  }

  private async resolveModel(
    entity: EntityId,
    options: { slim?: boolean; variant?: string; baby?: boolean }
  ): Promise<ModelDef> {
    if (entity === "player") return loadModel(options.slim ? "player_slim" : "player_wide");
    const entry = findEntity(entity);
    const variant = findVariant(entry, options.variant);
    const id = options.baby && variant.babyModel ? variant.babyModel : variant.model;
    if (!id) throw new Error(`entity ${entity} has no model`);
    return { ...(await loadModel(id)), groupScale: variant.scale ?? 1, groupOffsetY: variant.offsetY ?? 0 };
  }

  async setDecor(id: string, visible: boolean) {
    const model = this.model;
    if (!model) return;
    if (visible && !model.decorMeshes.has(id)) {
      // 附加模型层在构建时已生成隐藏网格，只有复制层需要按贴图现建
      const def = model.decorDefs.get(id);
      if (!def) return;
      await loadTexture(def.texture);
      const texture = textures.get(def.texture);
      if (!texture || this.model !== model) return;
      const meshes: THREE.Mesh[] = [];
      for (const entry of model.baseMeshes) {
        if (entry.decor) continue;
        const material = makeMaterial(texture, false, !!def.translucent);
        const clone = new THREE.Mesh(entry.mesh.geometry, material);
        clone.position.copy(entry.mesh.position);
        clone.quaternion.copy(entry.mesh.quaternion);
        clone.scale.copy(entry.mesh.scale);
        clone.renderOrder = decorOrder(def.texture);
        entry.mesh.parent?.add(clone);
        meshes.push(clone);
        model.track(material);
      }
      model.decorMeshes.set(id, meshes);
    }
    for (const mesh of model.decorMeshes.get(id) ?? []) mesh.visible = visible;
  }

  setAnimation(name: string) {
    const key = this.entity === "player" ? (this.slim ? "player_slim" : "player_wide") : this.entity;
    const clip = animations.get(key)?.get(name);
    this.currentAnimation = clip ? name : "";
    this.player.play(clip ?? null);
    if (this.hitboxDef?.poses) this.refreshHitbox();
  }

  setHitboxVisible(visible: boolean) {
    this.hitboxVisible = visible;
    this.refreshHitbox();
  }

  private refreshHitbox() {
    if (this.hitboxLayer) {
      this.kit.scene.remove(this.hitboxLayer);
      this.hitboxDispose?.();
      this.hitboxLayer = null;
      this.hitboxDispose = null;
    }
    const def = this.hitboxDef;
    if (!this.hitboxVisible || !def) return;
    let size = this.baby && def.baby ? def.baby : def;
    if (def.poses) {
      const pose = HITBOX_POSES[this.currentAnimation] ?? "STANDING";
      size = def.poses[pose] ?? def.poses.STANDING ?? size;
    }
    const overlay = createHitboxOverlay(def, size);
    this.hitboxLayer = overlay.group;
    this.hitboxDispose = overlay.dispose;
    this.kit.scene.add(overlay.group);
  }

  setLook(yaw: number, pitch: number, headPitch: number) {
    this.look = { yaw, pitch, headPitch };
  }

  // 世界空间朝向，实体头部转向该方向
  setGazeDirection(direction: THREE.Vector3 | null) {
    this.gaze = direction;
  }

  reframe() {
    if (this.model) this.kit.frame(this.model, this.cameraMode);
  }

  resize(width: number, height: number) {
    this.kit.resize(width, height);
    this.reframe();
  }

  // 在动画姿态上叠加朝目标方向的角度差；含 center_head 等别名，守卫者眼球按目标角度滑动
  private applyGaze() {
    const model = this.model;
    if (!model || !this.gaze) return;
    const heads: THREE.Object3D[] = [];
    for (const [name, node] of model.bones) {
      if (name === "head" || name.endsWith("_head")) heads.push(node);
    }
    const limit = (value: number, max: number) => Math.max(-max, Math.min(max, value));
    const toParent = new THREE.Quaternion();
    for (const head of heads) {
      if (!head.parent) continue;
      head.parent.getWorldQuaternion(toParent).invert();
      const dir = this.gaze.clone().applyQuaternion(toParent).normalize();
      if (dir.lengthSq() < 1e-6) continue;
      const desiredYaw = Math.atan2(dir.x, dir.z);
      const desiredPitch = Math.asin(THREE.MathUtils.clamp(dir.y, -1, 1));
      const forward = new THREE.Vector3(0, 0, 1)
        .applyEuler(new THREE.Euler(head.rotation.x, head.rotation.y, head.rotation.z, "ZYX"));
      const currentYaw = Math.atan2(forward.x, forward.z);
      const currentPitch = Math.asin(THREE.MathUtils.clamp(forward.y, -1, 1));
      let dYaw = desiredYaw - currentYaw;
      dYaw = Math.atan2(Math.sin(dYaw), Math.cos(dYaw));
      head.rotation.y += limit(dYaw, 1.4);
      head.rotation.x -= limit(desiredPitch - currentPitch, 1.2);
      const eye = model.bones.get("eye");
      if (eye && eye.parent === head) {
        const rest = model.rest.get("eye");
        const yawWrapped = Math.atan2(Math.sin(desiredYaw), Math.cos(desiredYaw));
        eye.position.x = (rest?.position.x ?? 0) + limit(yawWrapped * 3, 2);
        eye.position.y = (rest?.position.y ?? 0) + (desiredPitch < 0 ? -1 : 0);
      }
    }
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
    if (this.gaze) this.applyGaze();
    this.kit.renderer.render(this.kit.scene, this.kit.camera);
  }

  dispose() {
    this.hitboxDispose?.();
    this.model?.dispose();
    this.kit.dispose();
  }
}
