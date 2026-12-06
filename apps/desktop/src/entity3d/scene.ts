// 场景与相机：透视相机用于实体预览
import * as THREE from "three";
import type { BuiltModel } from "./model";

export interface SceneKit {
  scene: THREE.Scene;
  renderer: THREE.WebGLRenderer;
  camera: THREE.PerspectiveCamera;
  resize: (width: number, height: number) => void;
  frame: (model: BuiltModel) => void;
  dispose: () => void;
}

export function createScene(canvas: HTMLCanvasElement): SceneKit {
  const renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: false });
  renderer.setClearColor(0x000000, 0);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000);

  const resize = (width: number, height: number) => {
    renderer.setSize(width, height, false);
    renderer.setPixelRatio(1);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
  };

  const bounds = new THREE.Box3();
  const center = new THREE.Vector3();
  const size = new THREE.Vector3();

  const frame = (model: BuiltModel) => {
    bounds.setFromObject(model.group);
    bounds.getCenter(center);
    bounds.getSize(size);
    const radius = Math.max(size.x, size.y, size.z) * 0.75 + 8;
    camera.position.set(-radius * 0.7, center.y + radius * 0.35, radius * 0.9);
    camera.lookAt(center);
    camera.updateProjectionMatrix();
  };

  return {
    scene,
    renderer,
    camera,
    resize,
    frame,
    dispose: () => renderer.dispose()
  };
}