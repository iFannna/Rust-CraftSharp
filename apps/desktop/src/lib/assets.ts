import manifest from "virtual:minecraft-assets";
import { isTauri } from "@/lib/runtime";

const WINDOWS = /Windows/i.test(navigator.userAgent);
const ORIGIN = isTauri()
  ? WINDOWS
    ? "http://craftsharp-asset.localhost"
    : "craftsharp-asset://localhost"
  : "";

export function assetUrl(rel: string): string {
  const path = rel.split("/").map(encodeURIComponent).join("/");
  return `${ORIGIN}/assets/${path}`;
}

export function textureUrl(rel: string): string {
  return assetUrl(`minecraft/textures/${rel}`);
}

export const textureFiles = manifest.textures;
export const modelFiles = manifest.models;
export const animationFiles = manifest.animations;
