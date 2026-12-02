import { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getConfig } from "@/config/appConfig";
import { emitDialogResult } from "@/lib/dialogWindow";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { isLinux, isTauri } from "@/lib/runtime";
import { applyWindowTitle } from "@/lib/windowTitle";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { tOf } from "@/i18n";
import { Button } from "@/ui/components/button";
import { Checkbox } from "@/ui/components/checkbox";
import { Input } from "@/ui/components/input";
import { ThemeRoot } from "@/ui/theme-root";
import { WindowFrame } from "@/ui/window-frame";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);
const SIZE_CHOICES = [32, 64, 128, 256];
const sizesParam = params.get("sizes");
const showSizes = sizesParam !== null;

function initialSizes(): number[] {
  if (!sizesParam) return [];
  const parsed = sizesParam
    .split(",")
    .map((item) => Number(item))
    .filter((size) => SIZE_CHOICES.includes(size));
  return parsed.length ? parsed : [32, 64, 128];
}

function RenameDialog() {
  const t = tOf(getConfig().system.language);
  const title = params.get("title") || t("rename.title");
  const required = params.get("required") === "1";
  const [value, setValue] = useState(() => params.get("name") ?? "");
  const [sizes, setSizes] = useState<number[]>(initialSizes);
  const inputRef = useRef<HTMLInputElement>(null);
  const formRef = useRef<HTMLFormElement>(null);

  // 先按内容给一个接近的高度再显示，显示后测量真实内容收高
  useEffect(() => {
    if (!isTauri()) return;
    const current = getCurrentWindow();
    const initialHeight = showSizes ? 224 : 164;
    let cancelled = false;

    const reveal = async () => {
      if (isLinux()) {
        await invoke("prepare_dialog_window", { label: current.label }).catch(() => undefined);
      }
      const [scale, inner] = await Promise.all([current.scaleFactor(), current.innerSize()]);
      let width = inner.width / scale;
      if (!(width > 40)) width = window.innerWidth;
      if (!(width > 40)) width = 400;

      await current.setSize(new LogicalSize(width, initialHeight)).catch(() => undefined);
      if (cancelled) return;
      await current.show();
      await current.setFocus();
      inputRef.current?.focus();
      inputRef.current?.select();
      if (isLinux()) void invoke("activate_window", { label: current.label }).catch(() => undefined);

      await new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      });
      if (cancelled) return;

      const form = formRef.current;
      if (!form) return;
      const header = document.querySelector("header")?.offsetHeight || 32;
      const style = getComputedStyle(form);
      const gap = Number.parseFloat(style.rowGap || style.gap) || 0;
      const padding =
        (Number.parseFloat(style.paddingTop) || 0) + (Number.parseFloat(style.paddingBottom) || 0);
      const children = Array.from(form.children) as HTMLElement[];
      let content = padding;
      children.forEach((child, index) => {
        content += child.offsetHeight;
        if (index < children.length - 1) content += gap;
      });
      const height = Math.max(120, Math.ceil(header + content));
      await current.setSize(new LogicalSize(width, height)).catch(() => undefined);
    };

    void reveal().catch(() => {
      void current.show().then(() => current.setFocus()).catch(() => undefined);
    });

    return () => {
      cancelled = true;
    };
  }, []);

  const submit = () =>
    emitDialogResult(WINDOW_LABEL.rename, showSizes ? { name: value, sizes } : value);
  const cancel = () => emitDialogResult(WINDOW_LABEL.rename, null);

  const toggleSize = (size: number) => {
    setSizes((current) => {
      if (current.includes(size)) {
        return current.length === 1 ? current : current.filter((item) => item !== size);
      }
      return [...current, size].sort((a, b) => a - b);
    });
  };

  useEffect(() => {
    applyWindowTitle(title);

    let focused = false;
    const currentWindow = isTauri() ? getCurrentWindow() : null;
    const dispose = currentWindow?.onFocusChanged(({ payload }) => {
      if (payload) focused = true;
      else if (focused) cancel();
    });
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      cancel();
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      void dispose?.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, [title]);

  return (
    <ThemeRoot>
      <WindowFrame title={title} controls="close" onClose={cancel}>
        <form
          ref={formRef}
          className="flex min-h-0 flex-1 flex-col gap-4 p-5"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          <Input
            ref={inputRef}
            value={value}
            onChange={(event) => setValue(event.target.value)}
            spellCheck={false}
            autoComplete="off"
            className="h-9 text-sm"
          />
          {showSizes ? (
            <div className="flex flex-col gap-2">
              <span className="text-xs text-muted-foreground">{t("cursorMaker.sizes")}</span>
              <div className="flex items-center gap-4">
                {SIZE_CHOICES.map((size) => (
                  <label key={size} className="flex cursor-pointer items-center gap-2 text-sm">
                    <Checkbox
                      checked={sizes.includes(size)}
                      onCheckedChange={() => toggleSize(size)}
                    />
                    <span>{size}</span>
                  </label>
                ))}
              </div>
            </div>
          ) : null}
          <div className="mt-auto flex justify-end gap-2">
            <Button type="button" variant="outline" onClick={cancel}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={(required && !value.trim()) || (showSizes && sizes.length === 0)}>
              {t("common.confirm")}
            </Button>
          </div>
        </form>
      </WindowFrame>
    </ThemeRoot>
  );
}

installLocalHotkeys({ local: false });
ReactDOM.createRoot(document.getElementById("root")!).render(<RenameDialog />);
