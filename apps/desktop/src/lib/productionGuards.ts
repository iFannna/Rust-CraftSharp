/** 打包后屏蔽 WebView2 自带的右键菜单、刷新与调试快捷键，开发者模式解锁后放行 */

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const blockedSingleKeys = new Set(["F5", "F12", "F7"]);
const blockedCtrlKeys = new Set(["r", "u", "p", "s"]);
const blockedCtrlShiftKeys = new Set(["i", "j", "c", "k"]);

let installed = false;
let devMode = false;

export function setProductionGuardsDevMode(enabled: boolean) {
  devMode = enabled;
}

function isBlockedShortcut(event: KeyboardEvent): boolean {
  if (devMode) return false;
  if (blockedSingleKeys.has(event.key)) return true;
  if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) return true;
  if (!(event.ctrlKey || event.metaKey)) return false;
  const key = event.key.toLowerCase();
  if (event.shiftKey && blockedCtrlShiftKeys.has(key)) return true;
  return blockedCtrlKeys.has(key);
}

export function installProductionGuards() {
  if (installed || import.meta.env.DEV) return;
  if (!("__TAURI_INTERNALS__" in window)) return;
  installed = true;

  // 开发者模式由设置面板广播，所有窗口同步放开或收回
  void invoke<boolean>("dev_mode_state").then(setProductionGuardsDevMode).catch(() => undefined);
  void listen<boolean>("dev-mode-changed", (event) => {
    setProductionGuardsDevMode(event.payload === true);
  });

  // 捕获阶段只拦默认行为，页面自定义右键菜单仍能收到事件
  window.addEventListener(
    "contextmenu",
    (event) => {
      if (!devMode) event.preventDefault();
    },
    true
  );

  window.addEventListener(
    "keydown",
    (event) => {
      if (!isBlockedShortcut(event)) return;
      event.preventDefault();
      event.stopPropagation();
    },
    true
  );
}
