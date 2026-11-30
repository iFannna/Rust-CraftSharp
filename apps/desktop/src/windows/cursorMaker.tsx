import { useEffect } from "react";
import ReactDOM from "react-dom/client";
import { getConfig } from "@/config/appConfig";
import { tOf } from "@/i18n";
import { emitDialogResult } from "@/lib/dialogWindow";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { useRevealWindow } from "@/lib/windowReveal";
import { applyWindowTitle } from "@/lib/windowTitle";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { CursorMakerEditor } from "@/settings/cursor/maker/editor";
import { ThemeRoot } from "@/ui/theme-root";
import { Toaster } from "@/ui/components/sonner";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);

function CursorMakerWindow() {
  useRevealWindow();
  const t = tOf(getConfig().system.language);
  const initialId = params.get("id");

  useEffect(() => {
    applyWindowTitle(t("cursorMaker.title"));
  }, []);

  const finish = () => emitDialogResult(WINDOW_LABEL.cursorMaker, true);

  return (
    <ThemeRoot>
      <CursorMakerEditor initialId={initialId || null} onClose={finish} />
      <Toaster />
    </ThemeRoot>
  );
}

installLocalHotkeys({ local: false });
ReactDOM.createRoot(document.getElementById("root")!).render(<CursorMakerWindow />);
