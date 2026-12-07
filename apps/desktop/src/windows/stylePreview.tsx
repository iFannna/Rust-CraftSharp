import { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { getConfig } from "@/config/appConfig";
import { containerStyleUrl } from "@/hud/inventory/stylePreviewAssets";
import { CONTAINER_STYLES } from "@/hud/inventory/styles";
import { tOf } from "@/i18n";
import { emitDialogResult } from "@/lib/dialogWindow";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { useRevealWindow } from "@/lib/windowReveal";
import { applyWindowTitle } from "@/lib/windowTitle";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { ChevronLeftIcon, ChevronRightIcon } from "@/ui/icons";
import { ThemeRoot } from "@/ui/theme-root";
import { WindowFrame } from "@/ui/window-frame";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);

const thumbnails = new Map<string, Promise<HTMLCanvasElement | null>>();

/** 原版容器贴图是 256x256 画布，按不透明边界裁出有效窗口 */
function trimToContent(image: HTMLImageElement): HTMLCanvasElement {
  const width = image.naturalWidth;
  const height = image.naturalHeight;
  const source = document.createElement("canvas");
  source.width = width;
  source.height = height;
  const context = source.getContext("2d", { willReadFrequently: true });
  if (!context) return source;
  context.drawImage(image, 0, 0);
  const { data } = context.getImageData(0, 0, width, height);
  let left = width;
  let top = height;
  let right = 0;
  let bottom = 0;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      if (data[(y * width + x) * 4 + 3] === 0) continue;
      left = Math.min(left, x);
      right = Math.max(right, x + 1);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y + 1);
    }
  }
  if (right <= left || bottom <= top) return source;
  const out = document.createElement("canvas");
  out.width = right - left;
  out.height = bottom - top;
  out
    .getContext("2d")
    ?.drawImage(source, left, top, out.width, out.height, 0, 0, out.width, out.height);
  return out;
}

function loadThumbnail(src: string): Promise<HTMLCanvasElement | null> {
  const cached = thumbnails.get(src);
  if (cached) return cached;
  const load = (cross: boolean) =>
    new Promise<HTMLImageElement>((resolve, reject) => {
      const image = new Image();
      if (cross) image.crossOrigin = "anonymous";
      image.onload = () => resolve(image);
      image.onerror = () => reject(new Error(src));
      image.src = src;
    });
  const full = (image: HTMLImageElement) => {
    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    canvas.getContext("2d")?.drawImage(image, 0, 0);
    return canvas;
  };
  // 资产走独立源，能读像素才裁剪；读不到时退回整图，至少保持可见
  const entry = load(true)
    .then(trimToContent)
    .catch(() => load(false).then(full))
    .catch(() => null);
  thumbnails.set(src, entry);
  return entry;
}

function StyleThumbnail({ src }: { src: string }) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let alive = true;
    let observer: ResizeObserver | undefined;
    loadThumbnail(src).then((image) => {
      const target = canvas.current;
      const frame = box.current;
      if (!alive || !target || !frame || !image) return;
      target.width = image.width;
      target.height = image.height;
      target.getContext("2d")?.drawImage(image, 0, 0);
      const fit = () => {
        const scale = Math.min(
          frame.clientWidth / image.width,
          frame.clientHeight / image.height
        );
        target.style.width = `${image.width * scale}px`;
        target.style.height = `${image.height * scale}px`;
      };
      fit();
      observer = new ResizeObserver(fit);
      observer.observe(frame);
    });
    return () => {
      alive = false;
      observer?.disconnect();
    };
  }, [src]);
  return (
    <div ref={box} className="absolute inset-2 flex items-center justify-center">
      <canvas
        ref={canvas}
        width={1}
        height={1}
        aria-hidden="true"
        className="[image-rendering:pixelated]"
      />
    </div>
  );
}

function StylePreview() {
  useRevealWindow();
  const t = tOf(getConfig().system.language);
  const initial = Math.max(
    0,
    CONTAINER_STYLES.findIndex((style) => style.file === (params.get("value") ?? ""))
  );
  const [index, setIndex] = useState(initial);
  const current = CONTAINER_STYLES[index];

  const finish = (file: string | null) => emitDialogResult(WINDOW_LABEL.stylePreview, file);

  useEffect(() => {
    applyWindowTitle(t("inventory.stylePreviewTitle"));
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        finish(null);
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        setIndex((value) => Math.max(0, value - 1));
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        setIndex((value) => Math.min(CONTAINER_STYLES.length - 1, value + 1));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <ThemeRoot>
      <WindowFrame title={t("inventory.stylePreviewTitle")} controls="close" onClose={() => finish(null)}>
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="flex min-h-0 flex-1 items-stretch gap-2 px-4 pt-3">
            <button
              type="button"
              className="grid h-8 w-8 flex-none self-center place-items-center rounded-sm text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-40"
              aria-label={t("aria.stylePreviewPrev")}
              disabled={index === 0}
              onClick={() => setIndex((value) => Math.max(0, value - 1))}
            >
              <ChevronLeftIcon size={16} />
            </button>

            <button
              type="button"
              className="relative min-h-0 min-w-0 flex-1 overflow-hidden rounded-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              aria-label={t("aria.stylePreviewUse")}
              autoFocus
              onClick={() => finish(current.file)}
            >
              <StyleThumbnail src={containerStyleUrl(current.file)} />
            </button>

            <button
              type="button"
              className="grid h-8 w-8 flex-none self-center place-items-center rounded-sm text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:opacity-40"
              aria-label={t("aria.stylePreviewNext")}
              disabled={index === CONTAINER_STYLES.length - 1}
              onClick={() => setIndex((value) => Math.min(CONTAINER_STYLES.length - 1, value + 1))}
            >
              <ChevronRightIcon size={16} />
            </button>
          </div>

          <div className="flex-none py-2 text-center text-sm font-medium">{t(current.nameKey)}</div>
          <div className="flex-none pb-4 text-center text-xs text-muted-foreground">
            {index + 1} / {CONTAINER_STYLES.length}
          </div>
        </div>
      </WindowFrame>
    </ThemeRoot>
  );
}

installLocalHotkeys({ local: false });
ReactDOM.createRoot(document.getElementById("root")!).render(<StylePreview />);
