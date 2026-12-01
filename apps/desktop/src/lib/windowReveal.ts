import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isLinux, isTauri } from "@/lib/runtime";

/**
 * 弹窗以隐藏状态创建，组件挂载后再显示，避免窗口先于首帧出现导致的空白闪烁。
 * 隐藏窗口创建时的 focus 不生效，显示后补发。
 */
export function useRevealWindow(): void {
  useEffect(() => {
    if (!isTauri()) return;
    const current = getCurrentWindow();
    // 物品栏可见时先归到菜单类窗口，再显示，避免被 3D 覆盖层压住
    const prepare = isLinux()
      ? invoke("prepare_dialog_window", { label: current.label }).catch(() => undefined)
      : Promise.resolve();
    void prepare
      .then(() => current.show())
      .then(() => current.setFocus())
      .then(() => {
        // 活动窗口在物品栏上时，普通窗口只设焦点不会提到它前面
        if (isLinux()) void invoke("activate_window", { label: current.label }).catch(() => undefined);
      })
      .catch(() => undefined);
  }, []);
}
