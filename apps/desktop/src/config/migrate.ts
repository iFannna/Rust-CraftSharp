// 旧版本配置的迁移。

import { defaultConfig } from "./defaults";
import { mergeConfig } from "./normalize";
import type { AppConfig, HudElementId, PositionConfig } from "./types";
import { CONFIG_VERSION, LEGACY_INVENTORY_KEY } from "./types";

export function migrateLegacyInventory(config: AppConfig): AppConfig {
  try {
    const raw = localStorage.getItem(LEGACY_INVENTORY_KEY);
    if (!raw) return config;
    const legacy = JSON.parse(raw) as Record<string, unknown>;
    return mergeConfig(config, {
      inventory: {
        ...config.inventory,
        style: typeof legacy.style === "string" ? legacy.style : config.inventory.style,
        sharedData: typeof legacy.sharedData === "boolean" ? legacy.sharedData : config.inventory.sharedData,
        clickMode: legacy.clickMode === "double" ? "double" : legacy.clickMode === "single" ? "single" : config.inventory.clickMode,
        hoverEffect: typeof legacy.hoverEffect === "boolean" ? legacy.hoverEffect : config.inventory.hoverEffect,
        showTooltip: typeof legacy.showTooltip === "boolean" ? legacy.showTooltip : config.inventory.showTooltip,
        grayOverlay: typeof legacy.grayOverlay === "boolean" ? legacy.grayOverlay : config.inventory.grayOverlay,
        grayOverlayOpacity: typeof legacy.grayOverlayOpacity === "number" ? legacy.grayOverlayOpacity : config.inventory.grayOverlayOpacity,
        locked: typeof legacy.lockPosition === "boolean" ? legacy.lockPosition : config.inventory.locked,
        rememberPosition: typeof legacy.rememberPosition === "boolean" ? legacy.rememberPosition : config.inventory.rememberPosition,
        position: (legacy.position as PositionConfig | null) ?? config.inventory.position
      }
    });
  } catch {
    return config;
  }
}

/** 旧版内置像素字体已移除，读取时并入系统字体；标签页物品栏已由创造窗口覆盖 */
export function normalizeConfig(config: AppConfig): AppConfig {
  const font = config.appearance.font === "pixel" ? "system" : config.appearance.font;
  let style = config.inventory.style;
  if (style === "tab_inventory.png") {
    style = "inventory.png";
  } else if (style === "creative_inventory/tab_items.png") {
    style = "creative_inventory/tab_inventory.png";
  }
  if (font === config.appearance.font && style === config.inventory.style) return config;
  return {
    ...config,
    appearance: { ...config.appearance, font },
    inventory: { ...config.inventory, style }
  };
}

/** 版本 2 迁移：重置受 HUD 默认值影响的字段 */
export function migrateHudDefaults(config: AppConfig): AppConfig {
  const defaults = defaultConfig();
  const elements = { ...config.hudElements.elements };
  for (const id of Object.keys(elements) as HudElementId[]) {
    const fallback = defaults.hudElements.elements[id];
    elements[id] = {
      ...elements[id],
      visible: fallback.visible,
      customValueEnabled: true,
      currentValue: fallback.currentValue,
      maxValue: fallback.maxValue,
      saturationValue: 0
    };
  }
  return {
    ...config,
    version: CONFIG_VERSION,
    statusBar: { ...config.statusBar, rememberPosition: false },
    hudElements: {
      ...config.hudElements,
      crosshairVisible: false,
      attackIndicatorVisible: false,
      attackIndicator: { ...config.hudElements.attackIndicator, currentValue: 99 },
      elements
    }
  };
}
