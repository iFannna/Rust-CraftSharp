// 3D 方块图标：按原版 gui 显示变换渲染离屏 PNG，供图标选择器与应用图标共用
import * as THREE from "three";
import { loadRenderModel } from "./blockModel";

const SIZE = 256;
const CACHE_LIMIT = 400;

let renderer: THREE.WebGLRenderer | null = null;
let scene: THREE.Scene | null = null;
let camera: THREE.OrthographicCamera | null = null;

function ensureRenderer() {
  if (renderer && scene && camera) return;
  const canvas = document.createElement("canvas");
  renderer = new THREE.WebGLRenderer({
    canvas,
    alpha: true,
    antialias: true,
    preserveDrawingBuffer: true
  });
  renderer.setPixelRatio(1);
  renderer.setSize(SIZE, SIZE, false);
  renderer.setClearColor(0x000000, 0);
  scene = new THREE.Scene();
  camera = new THREE.OrthographicCamera(-8, 8, 8, -8, 0.1, 1000);
}

async function render(item: string): Promise<string> {
  const model = await loadRenderModel({ item, display: "gui", icon: true });
  ensureRenderer();
  const target = scene!;
  const view = camera!;
  const device = renderer!;
  try {
    target.add(model.group);
    const bounds = new THREE.Box3().setFromObject(model.group);
    const size = bounds.getSize(new THREE.Vector3());
    const center = bounds.getCenter(new THREE.Vector3());
    // 留一点边距，投影尺寸取长边
    const half = Math.max(size.x, size.y, 0.01) * 0.54;
    view.left = -half;
    view.right = half;
    view.top = half;
    view.bottom = -half;
    view.position.set(center.x, center.y, 200);
    view.lookAt(center.x, center.y, 0);
    view.updateProjectionMatrix();
    device.clear();
    device.render(target, view);
    const url = device.domElement.toDataURL("image/png");
    return url.slice(url.indexOf(",") + 1);
  } finally {
    target.remove(model.group);
    model.dispose();
  }
}

// 单一 WebGL 上下文串行渲染，避免同时建多个上下文
let tail: Promise<unknown> = Promise.resolve();
function enqueue(task: () => Promise<string>): Promise<string> {
  const run = tail.then(task, task);
  tail = run.then(
    () => undefined,
    () => undefined
  );
  return run;
}

const cache = new Map<string, Promise<string>>();
const order: string[] = [];

function remember(item: string, pending: Promise<string>) {
  cache.set(item, pending);
  order.push(item);
  pending.catch(() => {
    cache.delete(item);
    const index = order.lastIndexOf(item);
    if (index >= 0) order.splice(index, 1);
  });
  while (order.length > CACHE_LIMIT) {
    const oldest = order.shift();
    if (oldest !== undefined) cache.delete(oldest);
  }
}

/** 方块物品 id 渲染为 256 方形 PNG，返回不含前缀的 base64 */
export function blockIconPng(item: string): Promise<string> {
  const cached = cache.get(item);
  if (cached) return cached;
  const pending = enqueue(() => render(item));
  remember(item, pending);
  return pending;
}

export function blockIconDataUrl(item: string): Promise<string> {
  return blockIconPng(item).then((png) => `data:image/png;base64,${png}`);
}

export const BLOCK_ICON_PREFIX = "block3d/";

/** 应用图标 id 形如 block3d/stone，2D 贴图 id 不含此前缀 */
export function isBlockIconId(id: string): boolean {
  return id.startsWith(BLOCK_ICON_PREFIX);
}

export function blockIconItem(id: string): string {
  return id.slice(BLOCK_ICON_PREFIX.length);
}
