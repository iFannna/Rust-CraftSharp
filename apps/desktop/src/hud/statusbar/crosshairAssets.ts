/** 准星与攻击指示器贴图：目前只有原版一套，仅用于设置页预览 */

import { textureFiles, textureUrl } from "@/lib/assets";

const files = textureFiles.filter((path) => path.startsWith("gui/sprites/hud/crosshair/"));

function find(name: string): string {
  const path = files.find((value) => value.endsWith(`/${name}`));
  return path ? textureUrl(path) : "";
}

export const CROSSHAIR_ICON = find("crosshair.png");
export const ATTACK_INDICATOR_ICON = find("crosshair_attack_indicator_full.png");
