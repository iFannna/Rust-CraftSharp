// F3+B 碰撞箱覆盖层：与 26.3 EntityHitboxDebugRenderer 一致
// 白色包围盒 + 白色位置点 + 活体红色眼睛高度薄框 + 蓝色视线箭头 + 末影龙绿色分体框
import * as THREE from "three";
import data from "./hitboxes.json";

export interface HitboxSize {
  width: number;
  height: number;
  eyeHeight: number;
}

export interface HitboxPart {
  width: number;
  height: number;
  x: number;
  y: number;
  z: number;
}

export interface HitboxDef extends HitboxSize {
  living: boolean;
  baby?: HitboxSize;
  poses?: Record<string, HitboxSize>;
  anchor?: "feet" | "center";
  depth?: number;
  offset?: [number, number, number];
  parts?: HitboxPart[];
}

const catalog = data as unknown as Record<string, Record<string, HitboxDef>>;

export function findHitbox(entity: string, variant: string): HitboxDef | undefined {
  return catalog[entity]?.[variant];
}

// 场景单位是贴图像素，1 方块 = 16 像素
export const HITBOX_PX = 16;

export function createHitboxOverlay(def: HitboxDef, size: HitboxSize) {
  const group = new THREE.Group();
  const disposables: { dispose: () => void }[] = [];
  if (def.offset) group.position.set(def.offset[0] * HITBOX_PX, def.offset[1] * HITBOX_PX, def.offset[2] * HITBOX_PX);

  // quad 类（画、贴图精灵）模型中心在原点，包围盒随之中置
  const bottom = def.anchor === "center" ? (-size.height * HITBOX_PX) / 2 : 0;
  const width = size.width * HITBOX_PX;
  const height = size.height * HITBOX_PX;
  const depth = (def.depth ?? size.width) * HITBOX_PX;

  const box = (w: number, h: number, d: number, x: number, y: number, z: number, color: number) => {
    const geometry = new THREE.EdgesGeometry(new THREE.BoxGeometry(w, h, d));
    const material = new THREE.LineBasicMaterial({ color, depthTest: false, depthWrite: false, transparent: true });
    disposables.push(geometry, material);
    const lines = new THREE.LineSegments(geometry, material);
    lines.position.set(x, y, z);
    lines.renderOrder = 1000;
    return lines;
  };

  group.add(box(width, height, depth, 0, bottom + height / 2, 0, 0xffffff));

  const pointGeometry = new THREE.BufferGeometry();
  pointGeometry.setAttribute("position", new THREE.Float32BufferAttribute([0, bottom, 0], 3));
  const pointMaterial = new THREE.PointsMaterial({
    color: 0xffffff,
    size: 2,
    sizeAttenuation: false,
    depthTest: false,
    depthWrite: false,
    transparent: true
  });
  disposables.push(pointGeometry, pointMaterial);
  const point = new THREE.Points(pointGeometry, pointMaterial);
  point.renderOrder = 1000;
  group.add(point);

  const eyeY = bottom + size.eyeHeight * HITBOX_PX;
  if (def.living) group.add(box(width, 0.02 * HITBOX_PX, depth, 0, eyeY, 0, 0xff0000));

  const arrow = new THREE.ArrowHelper(
    new THREE.Vector3(0, 0, 1),
    new THREE.Vector3(0, eyeY, 0),
    2 * HITBOX_PX,
    0x0000ff,
    0.5 * HITBOX_PX,
    0.25 * HITBOX_PX
  );
  const lineMaterial2 = arrow.line.material as THREE.LineBasicMaterial;
  const coneMaterial = arrow.cone.material as THREE.MeshBasicMaterial;
  lineMaterial2.depthTest = false;
  lineMaterial2.transparent = true;
  coneMaterial.depthTest = false;
  coneMaterial.transparent = true;
  arrow.line.renderOrder = 1000;
  arrow.cone.renderOrder = 1000;
  disposables.push(arrow.line.geometry, lineMaterial2, arrow.cone.geometry, coneMaterial);
  group.add(arrow);

  for (const part of def.parts ?? []) {
    group.add(
      box(
        part.width * HITBOX_PX,
        part.height * HITBOX_PX,
        part.width * HITBOX_PX,
        part.x * HITBOX_PX,
        bottom + part.y * HITBOX_PX + (part.height * HITBOX_PX) / 2,
        part.z * HITBOX_PX,
        0x40ff00
      )
    );
  }

  return {
    group,
    dispose: () => {
      for (const item of disposables) item.dispose();
    }
  };
}
