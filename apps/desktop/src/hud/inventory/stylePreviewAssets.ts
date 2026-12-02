/** 物品栏容器贴图：样式预览窗口按文件名取图 */

import { textureFiles, textureUrl } from "@/lib/assets";

const files = textureFiles.filter((path) => path.startsWith("gui/container/"));

export function containerStyleUrl(file: string): string {
  const path = files.find((value) => value.endsWith(`/${file}`));
  return path ? textureUrl(path) : "";
}
