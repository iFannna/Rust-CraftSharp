import { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getConfig } from "@/config/appConfig";
import { emitDialogResult } from "@/lib/dialogWindow";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { useRevealWindow } from "@/lib/windowReveal";
import { isTauri } from "@/lib/runtime";
import { applyWindowTitle } from "@/lib/windowTitle";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { tOf } from "@/i18n";
import { Button } from "@/ui/components/button";
import { Input } from "@/ui/components/input";
import { ThemeRoot } from "@/ui/theme-root";
import { WindowFrame } from "@/ui/window-frame";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);

function RenameDialog() {
  useRevealWindow();
  const t = tOf(getConfig().system.language);
  const title = params.get("title") || t("rename.title");
  const required = params.get("required") === "1";
  const [value, setValue] = useState(() => params.get("name") ?? "");
  const inputRef = useRef<HTMLInputElement>(null);

  const submit = () => emitDialogResult(WINDOW_LABEL.rename, value);
  const cancel = () => emitDialogResult(WINDOW_LABEL.rename, null);

  useEffect(() => {
    applyWindowTitle(title);
    inputRef.current?.focus();
    inputRef.current?.select();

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
          <div className="mt-auto flex justify-end gap-2">
            <Button type="button" variant="outline" onClick={cancel}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={required && !value.trim()}>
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
