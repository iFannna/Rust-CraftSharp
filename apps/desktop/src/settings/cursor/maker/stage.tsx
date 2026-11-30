/** 制作器舞台：预览帧播放、背景与网格、图标与热点拖拽 */

import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { CursorDesign, RenderResult } from "@/settings/cursor/api";
import { sourcePreviewUrl } from "@/settings/cursor/api";
import { CursorIcon } from "@/ui/icons";

type Background = "checker" | "dark" | "light";

interface StageProps {
  design: CursorDesign | null;
  rendered: RenderResult | null;
  play: boolean;
  grid: boolean;
  background: Background;
  hint: string;
  transparentHint: string;
  onPatch: (patch: Partial<CursorDesign>) => void;
}

const BACKGROUNDS: Record<Background, string> = {
  checker:
    "repeating-conic-gradient(rgba(255,255,255,0.055) 0deg 90deg, rgba(0,0,0,0.18) 90deg 180deg)",
  dark: "linear-gradient(#1a1c1f, #1a1c1f)",
  light: "linear-gradient(#d9dde3, #d9dde3)"
};

type Drag =
  | { kind: "icon"; offsetX: number; offsetY: number }
  | { kind: "hotspot" }
  | null;

interface Live {
  x: number;
  y: number;
}

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

export function CursorStage({ design, rendered, play, grid, background, hint, transparentHint, onPatch }: StageProps) {
  const boxRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag>(null);
  const [live, setLive] = useState<Live | null>(null);
  const [step, setStep] = useState(0);

  const frames = rendered?.frames ?? [];

  useEffect(() => {
    setStep(0);
    if (!play || frames.length <= 1) return;
    let cancelled = false;
    let index = 0;
    let timer = 0;
    const schedule = () => {
      const delay = Math.max(30, frames[index]?.delayMs || 80);
      timer = window.setTimeout(() => {
        if (cancelled) return;
        index = (index + 1) % frames.length;
        setStep(index);
        schedule();
      }, delay);
    };
    schedule();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [frames, play]);

  const hotspot = live && drag?.kind === "hotspot"
    ? live
    : { x: design?.hotspotX ?? 0.5, y: design?.hotspotY ?? 0.5 };
  const center = live && drag?.kind === "icon"
    ? live
    : { x: design?.x ?? 0.5, y: design?.y ?? 0.5 };
  const frame = frames[Math.min(step, frames.length - 1)];
  const showSource = drag?.kind === "icon" || (!frame && design !== null);

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!design || !boxRef.current || event.button !== 0) return;
    const rect = boxRef.current.getBoundingClientRect();
    const px = (event.clientX - rect.left) / rect.width;
    const py = (event.clientY - rect.top) / rect.height;
    const distance = Math.hypot((px - design.hotspotX) * rect.width, (py - design.hotspotY) * rect.height);
    if (distance <= 15) {
      setDrag({ kind: "hotspot" });
      setLive({ x: clamp01(px), y: clamp01(py) });
    } else {
      setDrag({ kind: "icon", offsetX: px - design.x, offsetY: py - design.y });
      setLive({ x: design.x, y: design.y });
    }
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!drag || !boxRef.current) return;
    const rect = boxRef.current.getBoundingClientRect();
    const px = clamp01((event.clientX - rect.left) / rect.width);
    const py = clamp01((event.clientY - rect.top) / rect.height);
    if (drag.kind === "icon") {
      setLive({ x: clamp01(px - drag.offsetX), y: clamp01(py - drag.offsetY) });
    } else {
      setLive({ x: px, y: py });
    }
  };

  const finishDrag = (commit: boolean) => {
    if (drag && commit && live) {
      onPatch(drag.kind === "icon" ? { x: live.x, y: live.y } : { hotspotX: live.x, hotspotY: live.y });
    }
    setDrag(null);
    setLive(null);
  };

  return (
    <div className="flex min-w-0 flex-1 flex-col items-center gap-3">
      <div
        ref={boxRef}
        className="relative aspect-square w-full max-w-[340px] touch-none select-none overflow-hidden rounded-lg border shadow-inner"
        style={{ background: BACKGROUNDS[background], backgroundSize: background === "checker" ? "18px 18px" : undefined }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => finishDrag(true)}
        onPointerCancel={() => finishDrag(false)}
        aria-label="cursor stage"
      >
        {grid ? (
          <div
            className="pointer-events-none absolute inset-0"
            style={{
              backgroundImage:
                "linear-gradient(to right, rgba(255,255,255,0.07) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.07) 1px, transparent 1px)",
              backgroundSize: "12.5% 12.5%"
            }}
          />
        ) : null}

        {design === null ? (
          <div className="absolute inset-0 grid place-items-center">
            <div className="flex flex-col items-center gap-2 text-muted-foreground">
              <CursorIcon size={36} strokeWidth={1.5} />
              <span className="text-xs">{hint}</span>
            </div>
          </div>
        ) : showSource ? (
          <img
            src={sourcePreviewUrl(design.source)}
            alt=""
            draggable={false}
            className={`pointer-events-none absolute aspect-square [image-rendering:pixelated] ${
              design.source.kind === "texture" ? "object-cover object-left-top" : "object-contain"
            }`}
            style={{
              left: `${center.x * 100}%`,
              top: `${center.y * 100}%`,
              width: `${design.scale * 100}%`,
              transform: `translate(-50%, -50%) rotate(${design.rotation}deg) scaleX(${design.flipX ? -1 : 1}) scaleY(${design.flipY ? -1 : 1})`
            }}
          />
        ) : frame ? (
          <img
            src={frame.png}
            alt=""
            draggable={false}
            className="pointer-events-none absolute inset-0 h-full w-full object-contain [image-rendering:pixelated]"
          />
        ) : null}

        {design ? (
          <>
            <div
              className="pointer-events-none absolute -translate-x-1/2 -translate-y-1/2"
              style={{ left: `${hotspot.x * 100}%`, top: `${hotspot.y * 100}%` }}
            >
              <div className="relative h-6 w-6">
                <span className="absolute left-0 top-1/2 h-px w-full bg-primary/90" />
                <span className="absolute left-1/2 top-0 h-full w-px bg-primary/90" />
                <span className="absolute inset-1 rounded-full border border-primary/90" />
              </div>
            </div>
          </>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
        <span>
          {Math.round(center.x * 100)}%, {Math.round(center.y * 100)}%
        </span>
        <span>
          {Math.round(hotspot.x * 100)}%, {Math.round(hotspot.y * 100)}%
        </span>
        {rendered && !rendered.hotspotOpaque ? (
          <span className="text-amber-500">{transparentHint}</span>
        ) : null}
      </div>
    </div>
  );
}
