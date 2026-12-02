/** BOSS 血条预览贴图：与 HUD 渲染共用同一批原版贴图 */

import { textureFiles, textureUrl } from "@/lib/assets";

const files = textureFiles.filter((path) => path.startsWith("gui/sprites/hud/boss_bar/"));

function find(name: string): string {
  const path = files.find((value) => value.endsWith(`/${name}`));
  return path ? textureUrl(path) : "";
}

export function bossBarProgress(color: string): string {
  return find(`${color}_progress.png`);
}

export function bossBarNotchProgress(notch: string): string {
  return notch ? find(`${notch}_progress.png`) : "";
}
