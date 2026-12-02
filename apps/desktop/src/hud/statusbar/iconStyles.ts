import type { HudElementId } from "@/config/appConfig";
import { textureFiles, textureUrl } from "@/lib/assets";

/** 运行时按稳定路径取图，安装目录里的文件替换后立即生效 */
function under(prefix: string): string[] {
  return textureFiles.filter((path) => path.startsWith(prefix));
}

const heartFiles = under("gui/sprites/hud/heart/");
const foodFiles = under("gui/sprites/hud/food/");
const expFiles = under("gui/sprites/hud/experience_bar/");
const armorFiles = under("gui/sprites/hud/armor/");
const airFiles = under("gui/sprites/hud/air/");

function find(files: string[], name: string): string | undefined {
  const path = files.find((value) => value.endsWith(`/${name}`));
  return path ? textureUrl(path) : undefined;
}

function heart(name: string, fallback: string): string {
  return find(heartFiles, name) ?? find(heartFiles, fallback) ?? "";
}

function food(name: string): string {
  return find(foodFiles, name) ?? find(foodFiles, "food_empty.png") ?? "";
}

export interface RowStyleUrls {
  background: string;
  full: string;
  half: string;
  backgroundFlash: string;
  fullFlash: string;
  halfFlash: string;
}

/** 生命、食物、伤害吸收三行的样式贴图地址 */
export function rowStyleUrls(id: "health" | "food" | "absorbing", style: string): RowStyleUrls {
  if (id === "food") {
    const suffix = style === "hunger" ? "_hunger" : "";
    return {
      background: food(`food_empty${suffix}.png`),
      full: food(`food_full${suffix}.png`),
      half: food(`food_half${suffix}.png`),
      backgroundFlash: food(`food_empty${suffix}.png`),
      fullFlash: food(`food_full${suffix}.png`),
      halfFlash: food(`food_half${suffix}.png`)
    };
  }

  if (id === "absorbing") {
    const prefix = style === "hardcore" ? "absorbing_hardcore" : "absorbing";
    const container = heart("container.png", "container.png");
    return {
      background: container,
      full: heart(`${prefix}_full.png`, "absorbing_full.png"),
      half: heart(`${prefix}_half.png`, "absorbing_half.png"),
      backgroundFlash: heart("container_blinking.png", "container_blinking.png"),
      fullFlash: heart(`${prefix}_full_blinking.png`, "absorbing_full_blinking.png"),
      halfFlash: heart(`${prefix}_half_blinking.png`, "absorbing_half_blinking.png")
    };
  }

  const prefix = style ? `${style}_` : "";
  const hardcore = style.includes("hardcore");
  const container = hardcore
    ? "container_hardcore.png"
    : style === "vehicle"
      ? "container_vehicle.png"
      : "container.png";
  return {
    background: heart(container, "container.png"),
    full: heart(`${prefix}full.png`, "full.png"),
    half: heart(`${prefix}half.png`, "half.png"),
    backgroundFlash: heart(hardcore ? "container_hardcore_blinking.png" : "container_blinking.png", "container_blinking.png"),
    fullFlash: heart(`${prefix}full_blinking.png`, "full_blinking.png"),
    halfFlash: heart(`${prefix}half_blinking.png`, "half_blinking.png")
  };
}

/** 经验条普通与跳跃样式 */
export function expStyleUrls(style: string): { background: string; progress: string } {
  const prefix = style === "jump" ? "jump_bar" : "experience_bar";
  return {
    background: find(expFiles, `${prefix}_background.png`) ?? "",
    progress: find(expFiles, `${prefix}_progress.png`) ?? ""
  };
}

export interface ElementIconUrls {
  /** 底图（心形、饥饿值的空槽），可选 */
  background?: string;
  icon: string;
}

/** 单个元素的完整图标：设置页预览和图标选择窗口共用 */
export function elementIconUrls(id: HudElementId, style: string): ElementIconUrls {
  if (id === "health") {
    const urls = rowStyleUrls("health", style);
    return { background: urls.background, icon: urls.full };
  }
  if (id === "food") {
    const urls = rowStyleUrls("food", style);
    return { background: urls.background, icon: urls.full };
  }
  if (id === "absorbing") {
    const urls = rowStyleUrls("absorbing", style);
    return { background: urls.background, icon: urls.full };
  }
  if (id === "expBar") {
    return { icon: expStyleUrls(style).progress };
  }
  if (id === "armor") {
    return { icon: find(armorFiles, "armor_full.png") ?? "" };
  }
  if (id === "air") {
    return { icon: find(airFiles, "air.png") ?? "" };
  }
  return { icon: "" };
}

/** 设置面板里元素卡片的预览图标 */
export function stylePreviewUrl(id: HudElementId, style: string): string {
  return elementIconUrls(id, style).icon;
}
