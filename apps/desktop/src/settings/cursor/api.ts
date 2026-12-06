/** 光标分区命令与数据类型 */

import { invoke } from "@tauri-apps/api/core";
import { textureUrl } from "@/lib/assets";
import { isLinux } from "@/lib/runtime";

export const CURSOR_ROLES = [
  "arrow",
  "ibeam",
  "hand",
  "wait",
  "sizeNS",
  "sizeWE",
  "sizeNWSE",
  "sizeNESW",
  "sizeAll",
  "help",
  "no",
  "appStarting",
  "upArrow",
  "crosshair",
  "nwpen",
  "pin",
  "person"
] as const;

export type CursorRole = (typeof CURSOR_ROLES)[number];

/** Linux 桌面没有 Pin/Person 的对应光标，界面不展示 */
const LINUX_HIDDEN_ROLES: ReadonlySet<string> = new Set(["pin", "person"]);

export function visibleCursorRoles(roles: readonly string[]): string[] {
  return isLinux() ? roles.filter((role) => !LINUX_HIDDEN_ROLES.has(role)) : [...roles];
}

export const VISIBLE_CURSOR_ROLES = visibleCursorRoles(CURSOR_ROLES) as CursorRole[];

export interface CursorSource {
  kind: "texture";
  path: string;
}

export interface CursorImageSource {
  kind: "image";
  data: string;
}

export interface CursorDesign {
  source: CursorSource | CursorImageSource;
  scale: number;
  rotation: number;
  flipX: boolean;
  flipY: boolean;
  x: number;
  y: number;
  hotspotX: number;
  hotspotY: number;
  outline: boolean;
  outlineWidth: number;
  /** #AARRGGBB */
  outlineColor: string;
  glint: boolean;
  glintFrames: number;
  glintDelay: number;
  glintSpeed: number;
  glintIntensity: number;
  sizes: number[];
}

export interface CustomPack {
  id: string;
  name: string;
  roles: Record<string, CursorDesign>;
}

export interface SavePackRequest {
  id: string | null;
  name: string;
  roles: Record<string, CursorDesign>;
  sources: Record<string, string>;
}

export interface RenderResult {
  frames: CursorFrame[];
  tip: [number, number] | null;
  hotspotOpaque: boolean;
  /** 图标未旋转时的半宽、半高，相对画布边长 */
  bounds: [number, number];
}

export function defaultDesign(): CursorDesign {
  return {
    source: { kind: "texture", path: "" },
    scale: 1,
    rotation: 0,
    flipX: false,
    flipY: false,
    x: 0.5,
    y: 0.5,
    hotspotX: 0.24,
    hotspotY: 0.18,
    outline: false,
    outlineWidth: 1,
    outlineColor: "#FF181412",
    glint: false,
    glintFrames: 48,
    glintDelay: 33,
    glintSpeed: 0.5,
    glintIntensity: 0.75,
    sizes: [32, 64, 128]
  };
}

export function renderDesign(design: CursorDesign, source: string, size = 128) {
  return invoke<RenderResult>("cursor_custom_render", { design, source, size });
}

export function loadCustomPack(id: string) {
  return invoke<CustomPack | null>("cursor_custom_load", { id });
}

export function saveCustomPack(request: SavePackRequest) {
  return invoke<string>("cursor_custom_save", { request });
}

export function exportCustomPack(id: string, title: string) {
  return invoke<string | null>("cursor_custom_export", { id, title });
}

export function exportCustomRole(id: string, role: string, title: string) {
  return invoke<string | null>("cursor_custom_export", { id, role, title });
}

export interface CursorFrame {
  /** data:image/png;base64,... */
  png: string;
  delayMs: number;
}

export interface CursorCandidate {
  key: string;
  frames: CursorFrame[];
}

export interface CursorPack {
  id: string;
  name: string;
  source: "builtin" | "imported" | "custom";
  preview: CursorFrame[];
  roles: Record<string, CursorCandidate>;
}

export interface CursorFile {
  id: string;
  role: string;
  name: string;
  frames: CursorFrame[];
}

export interface CursorCatalog {
  supported: boolean;
  roles: string[];
  packs: CursorPack[];
  files: CursorFile[];
  defaults: Record<string, CursorFrame[]>;
}

export interface CursorRoleState {
  id: string;
  frames: CursorFrame[];
}

export interface ImportFile {
  name: string;
  dataBase64: string;
}

export const readCatalog = () => invoke<CursorCatalog>("cursor_catalog");

export const readCursorDefaults = () => invoke<Record<string, CursorFrame[]>>("cursor_defaults");

export const readState = () => invoke<CursorRoleState[]>("cursor_state");

export const applyCursors = (selection: Record<string, string>) =>
  invoke<void>("cursor_apply", { selection });

export const restoreDefaultCursors = () => invoke<void>("cursor_restore_default");

export const importCursorZip = (name: string, dataBase64: string) =>
  invoke<CursorCatalog>("cursor_import_zip", { name, dataBase64 });

export const importCursorFiles = (name: string, files: ImportFile[]) =>
  invoke<CursorCatalog>("cursor_import_files", { name, files });

export const importCursorFile = (role: string, name: string, dataBase64: string) =>
  invoke<CursorCatalog>("cursor_import_file", { role, name, dataBase64 });

export const deleteCursorSource = (kind: "pack" | "file" | "custom", id: string) =>
  invoke<CursorCatalog>("cursor_delete_source", { kind, id });

export const cursorStoragePath = () => invoke<string>("cursor_storage");

/** 切换方案存储目录并迁移现有数据，返回实际生效的新路径 */
export const migrateCursorStorage = (path: string) =>
  invoke<string>("cursor_migrate_storage", { path });

/** 恢复默认存储目录，返回实际生效的路径 */
export const resetCursorStorage = () => invoke<string>("cursor_reset_storage");

/** 在资源管理器中打开当前存储目录 */
export const openCursorStorage = () => invoke<void>("cursor_open_storage");

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let index = 0; index < bytes.length; index += chunk) {
    binary += String.fromCharCode(...bytes.subarray(index, index + chunk));
  }
  return btoa(binary);
}

export function readFileBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(bytesToBase64(new Uint8Array(reader.result as ArrayBuffer)));
    reader.onerror = () => reject(reader.error ?? new Error("读取文件失败"));
    reader.readAsArrayBuffer(file);
  });
}

const textureCache = new Map<string, Promise<string>>();

/** MC 贴图按稳定路径取字节，结果按路径缓存 */
export function textureBase64(path: string): Promise<string> {
  const cached = textureCache.get(path);
  if (cached) return cached;
  const task = fetch(textureUrl(path))
    .then(async (response) => {
      if (!response.ok) throw new Error(`贴图加载失败：${path}`);
      return bytesToBase64(new Uint8Array(await response.arrayBuffer()));
    })
    .catch((reason: unknown) => {
      textureCache.delete(path);
      throw reason;
    });
  textureCache.set(path, task);
  return task;
}

export function sourceImageData(source: CursorDesign["source"]): Promise<string> {
  return source.kind === "image" ? Promise.resolve(source.data) : textureBase64(source.path);
}

export function sourcePreviewUrl(source: CursorDesign["source"]): string {
  return source.kind === "image" ? source.data : textureUrl(source.path);
}
