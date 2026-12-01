import { emit, listen } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { windowPosition } from "@/lib/appWindow";
import { isLinux, isTauri } from "@/lib/runtime";

const DIALOG_RESULT = "dialog:result";

export function emitDialogResult(label: string, value: unknown): void {
  if (!isTauri()) return;
  void emit(DIALOG_RESULT, { label, value });
}

async function closeWindow(label: string): Promise<void> {
  const target = await WebviewWindow.getByLabel(label).catch(() => null);
  await target?.close().catch(() => undefined);
}

export async function closeDialogWindow(label: string): Promise<void> {
  if (!isTauri()) return;
  await closeWindow(label);
}

interface DialogWindowOptions {
  label: string;
  title?: string;
  page: string;
  params?: Record<string, string>;
  width: number;
  height: number;
  /** dialog 只有关闭键且置顶；display 是可缩放的展示窗口 */
  mode?: "dialog" | "display";
  /** 覆盖默认置顶行为，用于从置顶窗口再打开子窗口 */
  alwaysOnTop?: boolean;
  minWidth?: number;
  minHeight?: number;
  /** 指定后居中于该窗口，否则居中于屏幕 */
  anchor?: string;
}

/** 打开一个独立弹窗，等待它通过 dialog:result 返回结果 */
export async function openDialogWindow<T>({
  label,
  title,
  page,
  params = {},
  width,
  height,
  mode = "dialog",
  alwaysOnTop,
  minWidth,
  minHeight,
  anchor
}: DialogWindowOptions): Promise<T | null> {
  if (!isTauri()) return null;

  await closeWindow(label);
  const { x, y } = await windowPosition(anchor, width, height);

  return new Promise<T | null>((resolve) => {
    let settled = false;
    let unlisten: (() => void) | null = null;

    const finish = (value: T | null) => {
      if (settled) return;
      settled = true;
      unlisten?.();
      void closeWindow(label);
      resolve(value);
    };

    void listen<{ label: string; value: T }>(DIALOG_RESULT, (event) => {
      if (event.payload.label !== label) return;
      finish(event.payload.value);
    }).then((dispose) => {
      if (settled) dispose();
      else unlisten = dispose;
    });

    const display = mode === "display";
    const dialog = new WebviewWindow(label, {
      url: `pages/${page}.html?${new URLSearchParams(params).toString()}`,
      title,
      x,
      y,
      width,
      height,
      minWidth,
      minHeight,
      // 页面挂载后由 useRevealWindow 显示，避免空白帧
      visible: false,
      transparent: true,
      decorations: false,
      shadow: true,
      alwaysOnTop: alwaysOnTop ?? !display,
      skipTaskbar: false,
      // GTK 会把不可调整的窗口撑到最小高度，页面再按内容收缩时就要允许程序改尺寸
      resizable: display || isLinux(),
      focus: true
    });

    // 页面异常时兜底显示，避免窗口一直隐藏
    window.setTimeout(() => {
      void dialog.show().catch(() => undefined);
    }, 2000);

    dialog.once("tauri://error", () => finish(null));
    dialog.once("tauri://destroyed", () => finish(null));
  });
}
