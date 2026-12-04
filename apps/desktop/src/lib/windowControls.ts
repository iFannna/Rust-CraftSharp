/** 窗口显隐统一入口，控制页、设置面板、全局热键共用 */

import { invoke } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { getConfig, updateConfig } from "@/config/appConfig";
import { tOf } from "@/i18n";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { isLinux } from "@/lib/runtime";

export type WindowLabel = "settings" | "entity-view" | "entity-preview";

async function windowOf(label: WindowLabel): Promise<WebviewWindow | null> {
  return WebviewWindow.getByLabel(label);
}

async function setVisible(label: WindowLabel, visible: boolean, focus = false) {
  const target = await windowOf(label);
  if (!target) return;

  if (!visible) {
    if (label === WINDOW_LABEL.settings) {
      // 从它打开的展示窗口一起收起
      const picker = await WebviewWindow.getByLabel(WINDOW_LABEL.iconPicker);
      await picker?.close().catch(() => undefined);
    }
    await target.hide().catch(() => undefined);
    return;
  }

  await target.setSkipTaskbar(false).catch(() => undefined);
  await target.show().catch(() => undefined);
  if (await target.isMinimized().catch(() => false)) {
    await target.unminimize().catch(() => undefined);
  }
  if (focus) await target.setFocus().catch(() => undefined);
  if (label === WINDOW_LABEL.settings) {
    void invoke("raise_window", { label }).catch(() => undefined);
  }
}

/** 状态栏由 Rust 原生窗口绘制，显隐走独立命令 */
async function setHudVisible(visible: boolean) {
  await invoke("hud_visible", { visible }).catch(() => undefined);
}

export async function setStatusBarVisible(visible: boolean, persist = true) {
  await setHudVisible(visible);
  if (persist) updateConfig({ statusBar: { visible } });
}

export async function toggleStatusBar() {
  await setStatusBarVisible(!getConfig().statusBar.visible);
}

export async function setInventoryVisible(visible: boolean, persist = true) {
  // 原生物品栏自己管理蒙版与状态栏隐藏
  await invoke("inventory_visible", { visible }).catch(() => undefined);
  if (persist) updateConfig({ inventory: { visible } });
}

/** 创造物品栏是原生窗口，显隐与数据全部在 Rust 侧管理 */
export async function toggleCreativeInventory() {
  await invoke("creative_toggle").catch(() => undefined);
}

export async function toggleInventory() {
  await setInventoryVisible(!getConfig().inventory.visible);
}

export async function setSettingsVisible(visible: boolean) {
  await setVisible("settings", visible, visible);
}

export async function toggleSettings() {
  const target = await windowOf("settings");
  if (!target) return;
  const [visible, minimized] = await Promise.all([target.isVisible(), target.isMinimized()]);
  if (minimized) {
    await setVisible("settings", true, true);
    return;
  }
  await setVisible("settings", !visible, !visible);
}

export async function setCrosshairVisible(visible: boolean) {
  updateConfig({ hudElements: { crosshairVisible: visible } });
}

let overlayRequest: Promise<void> | null = null;

/** 物品栏第一次打开时创建 3D 覆盖层；之后复用，关闭物品栏不销毁 */
export function ensureEntityOverlay(): Promise<void> {
  overlayRequest ??= createEntityOverlay().catch(() => {
    overlayRequest = null;
  });
  return overlayRequest;
}

async function createEntityOverlay() {
  if (await windowOf("entity-view")) return;
  // 透明覆盖层贴住玩家区域，原生侧登记句柄后再显示
  new WebviewWindow(WINDOW_LABEL.entityView, {
    url: "pages/entity-view.html",
    title: "CraftSharp Entity View",
    width: 360,
    height: 360,
    x: -32000,
    y: -32000,
    transparent: true,
    decorations: false,
    skipTaskbar: true,
    // Linux 上 GTK 不允许改不可调整窗口的尺寸，覆盖层要跟随玩家区域缩放
    resizable: isLinux(),
    focus: false,
    visible: false,
    shadow: false
  });
}

export async function toggleEntityPreview() {
  const target = await windowOf("entity-preview");
  if (!target) {
    // 预览窗口按需创建，启动时不加载 three
    const t = tOf(getConfig().system.language);
    const preview = new WebviewWindow(WINDOW_LABEL.entityPreview, {
      url: "pages/entity-preview.html",
      title: t("entityPreview.title"),
      width: 1000,
      height: 680,
      minWidth: 760,
      minHeight: 480,
      center: true,
      // 页面挂载后由 useRevealWindow 显示，避免空白帧
      visible: false,
      transparent: isLinux(),
      decorations: false,
      shadow: true,
      resizable: true,
      focus: true
    });
    // 页面异常时兜底显示，避免预览窗口一直隐藏
    window.setTimeout(() => {
      void preview.show().catch(() => undefined);
    }, 2000);
    return;
  }
  const [visible, minimized] = await Promise.all([target.isVisible(), target.isMinimized()]);
  if (minimized) {
    await setVisible("entity-preview", true, true);
    return;
  }
  await setVisible("entity-preview", !visible, !visible);
}

export async function toggleCrosshair() {
  await setCrosshairVisible(!getConfig().hudElements.crosshairVisible);
}

export type WindowAction = "settings" | "statusBar" | "inventory" | "crosshair";

/** 托盘与热键共用的动作分发 */
export async function applyWindowAction(action: WindowAction) {
  switch (action) {
    case "settings":
      await toggleSettings();
      break;
    case "statusBar":
      await toggleStatusBar();
      break;
    case "inventory":
      await toggleInventory();
      break;
    case "crosshair":
      await toggleCrosshair();
      break;
    default:
      break;
  }
}

/** 启动时按配置恢复各窗口显隐 */
export async function applyConfiguredVisibility() {
  const config = getConfig();
  await setHudVisible(config.statusBar.visible);
  if (config.inventory.visible) {
    await setInventoryVisible(true, false);
  }
}
