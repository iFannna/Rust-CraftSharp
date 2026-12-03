/** 制作器舞台：预览帧播放、PS 式变换框、图标与热点拖拽 */

import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { CursorDesign, RenderResult } from "@/settings/cursor/api";
import {
  composeSprite,
  loadSprite,
  outlineSprite,
  spriteSourceKey,
  type Sprite
} from "@/settings/cursor/maker/compose";
import { RotateIcon } from "@/ui/icons";

interface StageProps {
  roleKey: string;
  design: CursorDesign | null;
  rendered: RenderResult | null;
  renderedFor: CursorDesign | null;
  play: boolean;
  grid: boolean;
  transparentHint: string;
  selected: boolean;
  onPreviewSize: (size: number) => void;
  onSelectChange: (selected: boolean) => void;
  onPatch: (patch: Partial<CursorDesign>) => void;
}

const STAGE_BACKGROUND =
  "repeating-conic-gradient(rgba(255,255,255,0.055) 0deg 90deg, rgba(0,0,0,0.18) 90deg 180deg)";

const MIN_SCALE = 0.1;
const MAX_SCALE = 1.6;
const HANDLE_HIT = 14;
const ROTATE_HIT = 13;
const HOTSPOT_HIT = 12;
const ROTATE_GAP = 28;
// 渲染分辨率上限保持不变，舞台尺寸跟随窗口可用空间
const MAX_PREVIEW = 512;
const MAX_STAGE = 640;

type Drag =
  | { kind: "icon"; offsetX: number; offsetY: number }
  | { kind: "hotspot" }
  | { kind: "scale"; startDistance: number; startScale: number }
  | { kind: "rotate"; startAngle: number; startRotation: number }
  | null;

interface Live {
  x?: number;
  y?: number;
  hotspotX?: number;
  hotspotY?: number;
  scale?: number;
  rotation?: number;
}

/** 未旋转坐标旋转到舞台坐标 */
function rotate(x: number, y: number, rotation: number, u: number, v: number) {
  const rad = (rotation * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  return { x: x + u * cos - v * sin, y: y + u * sin + v * cos };
}

/** 舞台坐标反算回图标未旋转坐标 */
function unrotate(x: number, y: number, rotation: number, px: number, py: number) {
  const rad = (rotation * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  const dx = px - x;
  const dy = py - y;
  return { u: dx * cos + dy * sin, v: -dx * sin + dy * cos };
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function CursorStage({
  roleKey,
  design,
  rendered,
  renderedFor,
  play,
  grid,
  transparentHint,
  selected,
  onPreviewSize,
  onSelectChange,
  onPatch
}: StageProps) {
  const boxRef = useRef<HTMLDivElement>(null);
  const areaRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag>(null);
  const [live, setLive] = useState<Live | null>(null);
  const pendingLive = useRef<Live | null>(null);
  const rafRef = useRef(0);
  const [step, setStep] = useState(0);
  const stepRef = useRef(0);
  const [cursor, setCursor] = useState("default");
  const [side, setSide] = useState(320);
  const [device, setDevice] = useState(256);
  const [sprite, setSprite] = useState<Sprite | null>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const frames = rendered?.frames ?? [];
  // 当前帧对应的设计；命中几何以它为基准
  const reference = renderedFor ?? design;

  useEffect(() => {
    setDrag(null);
    setLive(null);
    stepRef.current = 0;
    setStep(0);
    if (rafRef.current) {
      window.cancelAnimationFrame(rafRef.current);
      rafRef.current = 0;
    }
    pendingLive.current = null;
  }, [roleKey]);

  useEffect(
    () => () => {
      if (rafRef.current) window.cancelAnimationFrame(rafRef.current);
    },
    []
  );

  // 点击预览区域以外的任何位置都取消选中
  useEffect(() => {
    if (!selected) return;
    const onOutside = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (target && boxRef.current?.contains(target)) return;
      onSelectChange(false);
    };
    const onBlur = () => onSelectChange(false);
    document.addEventListener("pointerdown", onOutside, true);
    window.addEventListener("blur", onBlur);
    return () => {
      document.removeEventListener("pointerdown", onOutside, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [selected, onSelectChange]);

  // 舞台跟随可用区域缩放，渲染分辨率仍按上限控制
  useEffect(() => {
    const element = areaRef.current;
    if (!element) return;
    const update = () => {
      const rect = element.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const css = Math.max(180, Math.min(MAX_STAGE, Math.floor(Math.min(rect.width, rect.height))));
      const pixels = Math.max(64, Math.min(MAX_PREVIEW, Math.round(css * dpr)));
      setSide(css);
      setDevice(pixels);
      onPreviewSize(pixels);
    };
    update();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    observer?.observe(element);
    window.addEventListener("resize", update);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", update);
    };
  }, [onPreviewSize]);

  useEffect(() => {
    if (!play || frames.length <= 1) return;
    let cancelled = false;
    let index = stepRef.current % frames.length;
    let timer = 0;
    const schedule = () => {
      const delay = Math.max(8, frames[index]?.delayMs || 80);
      timer = window.setTimeout(() => {
        if (cancelled) return;
        index = (index + 1) % frames.length;
        stepRef.current = index;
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

  const x = live?.x ?? design?.x ?? 0.5;
  const y = live?.y ?? design?.y ?? 0.5;
  const scale = live?.scale ?? design?.scale ?? 1;
  const rotation = live?.rotation ?? design?.rotation ?? 0;
  const hotspotX = live?.hotspotX ?? design?.hotspotX ?? 0.5;
  const hotspotY = live?.hotspotY ?? design?.hotspotY ?? 0.5;

  // 半宽半高由渲染结果给出，缩放拖拽按比例外推
  const half = useMemo(() => {
    const ratio = reference ? scale / Math.max(0.05, reference.scale) : 1;
    if (rendered) return { w: rendered.bounds[0] * ratio, h: rendered.bounds[1] * ratio };
    return { w: scale / 2, h: scale / 2 };
  }, [rendered, reference, scale]);

  const box = useMemo(() => {
    if (!design) return null;
    const gap = ROTATE_GAP / side;
    return {
      topLeft: rotate(x, y, rotation, -half.w, -half.h),
      topRight: rotate(x, y, rotation, half.w, -half.h),
      bottomRight: rotate(x, y, rotation, half.w, half.h),
      bottomLeft: rotate(x, y, rotation, -half.w, half.h),
      handle: rotate(x, y, rotation, 0, half.h + gap)
    };
  }, [design, x, y, rotation, half.w, half.h, side]);

  const frame = frames.length ? frames[step % frames.length] : undefined;
  const sourceKey = design ? spriteSourceKey(design.source) : "";

  useEffect(() => {
    if (!design) {
      setSprite(null);
      return;
    }
    let alive = true;
    loadSprite(design.source)
      .then((next) => {
        if (alive) setSprite(next);
      })
      .catch(() => {
        if (alive) setSprite(null);
      });
    return () => {
      alive = false;
    };
  }, [sourceKey]);

  // 几何变化或参数尚未渲染时，用浏览器逐像素合成，避免旧帧裁剪与采样差异；
  // 热点、附魔参数变化不改变图标像素，继续显示带附魔动画的帧
  const liveGeometry =
    live !== null &&
    (live.x !== undefined || live.y !== undefined || live.scale !== undefined || live.rotation !== undefined);
  const rasterStale =
    design === null
      ? false
      : renderedFor === null ||
        design.x !== renderedFor.x ||
        design.y !== renderedFor.y ||
        design.scale !== renderedFor.scale ||
        design.rotation !== renderedFor.rotation ||
        design.flipX !== renderedFor.flipX ||
        design.flipY !== renderedFor.flipY ||
        design.outline !== renderedFor.outline ||
        design.outlineWidth !== renderedFor.outlineWidth ||
        design.outlineColor !== renderedFor.outlineColor ||
        spriteSourceKey(design.source) !== spriteSourceKey(renderedFor.source);
  const showLive = design !== null && (rasterStale || liveGeometry);

  useEffect(() => {
    if (!showLive || !design || !sprite) return;
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (!canvas || !context) return;
    if (canvas.width !== device || canvas.height !== device) {
      canvas.width = device;
      canvas.height = device;
    }
    const widened = design.outline
      ? outlineSprite(sprite, design.outlineWidth, design.outlineColor)
      : sprite;
    const image = composeSprite(
      widened,
      { scale, rotation, x, y, flipX: design.flipX, flipY: design.flipY },
      device
    );
    context.putImageData(image, 0, 0);
  }, [showLive, design, sprite, scale, rotation, x, y, device]);

  const pointerAt = (event: ReactPointerEvent<HTMLDivElement>) => {
    const rect = boxRef.current?.getBoundingClientRect();
    if (!rect) return null;
    return {
      rect,
      x: (event.clientX - rect.left) / rect.width,
      y: (event.clientY - rect.top) / rect.height
    };
  };

  const distance = (rect: DOMRect, px: number, py: number, target: { x: number; y: number }) =>
    Math.hypot((px - target.x) * rect.width, (py - target.y) * rect.height);

  const contains = (px: number, py: number) => {
    const local = unrotate(x, y, rotation, px, py);
    return Math.abs(local.u) <= half.w && Math.abs(local.v) <= half.h;
  };

  // 指针事件按屏幕刷新率合并，避免高频 move 触发过多重绘
  const queueLive = (next: Live) => {
    pendingLive.current = next;
    if (rafRef.current) return;
    rafRef.current = window.requestAnimationFrame(() => {
      rafRef.current = 0;
      const value = pendingLive.current;
      pendingLive.current = null;
      if (value) setLive(value);
    });
  };

  const flushLive = () => {
    if (rafRef.current) {
      window.cancelAnimationFrame(rafRef.current);
      rafRef.current = 0;
    }
    const value = pendingLive.current ?? live;
    pendingLive.current = null;
    return value;
  };

  const snapToPixel = (value: number) => {
    const device = Math.max(1, Math.round(side * (window.devicePixelRatio || 1)));
    return Math.round(value * device) / device;
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!design || event.button !== 0) return;
    if (rafRef.current) {
      window.cancelAnimationFrame(rafRef.current);
      rafRef.current = 0;
    }
    pendingLive.current = null;
    const point = pointerAt(event);
    if (!point) return;
    const { rect, x: px, y: py } = point;
    const inside = contains(px, py);

    // 热点层始终最上，且不依赖图标是否选中
    if (distance(rect, px, py, { x: hotspotX, y: hotspotY }) <= HOTSPOT_HIT) {
      setDrag({ kind: "hotspot" });
      setLive({ hotspotX: px, hotspotY: py });
      setCursor("grabbing");
      event.currentTarget.setPointerCapture(event.pointerId);
      return;
    }

    if (selected && box) {
      if (distance(rect, px, py, box.handle) <= ROTATE_HIT) {
        const startAngle = Math.atan2((py - y) * rect.height, (px - x) * rect.width);
        setDrag({ kind: "rotate", startAngle, startRotation: rotation });
        setLive({ rotation });
        setCursor("grabbing");
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
      const corners = [box.topLeft, box.topRight, box.bottomRight, box.bottomLeft];
      for (let index = 0; index < corners.length; index += 1) {
        if (distance(rect, px, py, corners[index]) > HANDLE_HIT) continue;
        const startDistance = Math.max(1, distance(rect, px, py, { x, y }));
        setDrag({ kind: "scale", startDistance, startScale: scale });
        setLive({ scale });
        setCursor(index % 2 === 0 ? "nwse-resize" : "nesw-resize");
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
      if (!inside) {
        onSelectChange(false);
        return;
      }
    } else if (!selected) {
      if (!inside) return;
      onSelectChange(true);
    }

    setDrag({ kind: "icon", offsetX: px - x, offsetY: py - y });
    setLive({ x, y });
    setCursor("grabbing");
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const point = pointerAt(event);
    if (!point) return;
    const { rect, x: px, y: py } = point;

    if (!drag) {
      if (!design) return;
      const inside = contains(px, py);
      if (distance(rect, px, py, { x: hotspotX, y: hotspotY }) <= HOTSPOT_HIT) {
        setCursor("pointer");
        return;
      }
      if (!selected) {
        setCursor(inside ? "pointer" : "default");
        return;
      }
      if (box) {
        if (distance(rect, px, py, box.handle) <= ROTATE_HIT) {
          setCursor("grab");
          return;
        }
        const corners = [box.topLeft, box.topRight, box.bottomRight, box.bottomLeft];
        for (let index = 0; index < corners.length; index += 1) {
          if (distance(rect, px, py, corners[index]) <= HANDLE_HIT) {
            setCursor(index % 2 === 0 ? "nwse-resize" : "nesw-resize");
            return;
          }
        }
      }
      setCursor(inside ? "move" : "default");
      return;
    }

    if (drag.kind === "icon") {
      queueLive({
        x: snapToPixel(clamp(px - drag.offsetX, 0, 1)),
        y: snapToPixel(clamp(py - drag.offsetY, 0, 1))
      });
      return;
    }
    if (drag.kind === "hotspot") {
      queueLive({ hotspotX: snapToPixel(clamp(px, 0, 1)), hotspotY: snapToPixel(clamp(py, 0, 1)) });
      return;
    }
    if (drag.kind === "scale") {
      const away = distance(rect, px, py, { x, y });
      const next = clamp((drag.startScale * away) / drag.startDistance, MIN_SCALE, MAX_SCALE);
      queueLive({ scale: Math.round(next * 100) / 100 });
      return;
    }
    const angle = Math.atan2((py - y) * rect.height, (px - x) * rect.width);
    let next = drag.startRotation + ((angle - drag.startAngle) * 180) / Math.PI;
    if (event.shiftKey) next = Math.round(next / 15) * 15;
    next = ((next % 360) + 360) % 360;
    queueLive({ rotation: Math.round(next) });
  };

  const finishDrag = (commit: boolean) => {
    if (!drag) return;
    const value = flushLive();
    setDrag(null);
    setLive(null);
    setCursor("default");
    if (!commit || !value || !design) return;
    if (drag.kind === "icon") {
      if (value.x === undefined || value.y === undefined) return;
      if (value.x !== design.x || value.y !== design.y) onPatch({ x: value.x, y: value.y });
      return;
    }
    if (drag.kind === "hotspot") {
      if (value.hotspotX === undefined || value.hotspotY === undefined) return;
      if (value.hotspotX !== design.hotspotX || value.hotspotY !== design.hotspotY) {
        onPatch({ hotspotX: value.hotspotX, hotspotY: value.hotspotY });
      }
      return;
    }
    if (drag.kind === "scale") {
      if (value.scale !== undefined && value.scale !== design.scale) onPatch({ scale: value.scale });
      return;
    }
    if (value.rotation !== undefined && value.rotation !== design.rotation) {
      onPatch({ rotation: value.rotation });
    }
  };

  const halfWidth = half.w * 100;
  const halfHeight = half.h * 100;
  const centerX = x * 100;
  const centerY = y * 100;
  // 警告行始终占位，出现或消失都不改变预览区高度
  const hotspotWarn = rendered !== null && !rendered.hotspotOpaque;

  return (
    <div className="flex min-w-0 flex-1 flex-col items-center gap-3 self-stretch">
      <div ref={areaRef} className="flex min-h-0 w-full flex-1 items-center justify-center">
      <div
        ref={boxRef}
        className="relative touch-none select-none overflow-hidden shadow-inner"
        style={{
          width: side,
          height: side,
          background: STAGE_BACKGROUND,
          backgroundSize: "18px 18px",
          cursor
        }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => finishDrag(true)}
        onPointerCancel={() => finishDrag(false)}
        onPointerLeave={() => {
          if (!drag) setCursor("default");
        }}
        aria-label="cursor stage"
      >
        <div className="pointer-events-none absolute inset-0 z-10 border border-border/60" aria-hidden="true" />
        {grid ? (
          <div
            className="pointer-events-none absolute inset-0 z-10"
            style={{
              backgroundImage:
                "linear-gradient(to right, rgba(255,255,255,0.07) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.07) 1px, transparent 1px)",
              backgroundSize: "12.5% 12.5%"
            }}
          />
        ) : null}

        {design === null ? null : frame && !showLive ? (
          <img
            src={frame.png}
            alt=""
            draggable={false}
            className="pointer-events-none absolute inset-0 z-10 h-full w-full object-contain [image-rendering:pixelated]"
            style={{ imageRendering: "pixelated" }}
          />
        ) : null}

        <canvas
          ref={canvasRef}
          aria-hidden="true"
          className={`pointer-events-none absolute inset-0 z-10 h-full w-full [image-rendering:pixelated] ${
            showLive ? "" : "hidden"
          }`}
          style={{ imageRendering: "pixelated" }}
        />

        {selected && box && design ? (
          <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="pointer-events-none absolute inset-0 z-20 h-full w-full"
            aria-hidden="true"
          >
            <g transform={`rotate(${rotation} ${centerX} ${centerY})`}>
              <rect
                x={centerX - halfWidth}
                y={centerY - halfHeight}
                width={halfWidth * 2}
                height={halfHeight * 2}
                fill="none"
                stroke="white"
                strokeOpacity={0.92}
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
              <line
                x1={centerX - halfWidth}
                y1={centerY - halfHeight}
                x2={centerX + halfWidth}
                y2={centerY + halfHeight}
                stroke="white"
                strokeOpacity={0.55}
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
              <line
                x1={centerX + halfWidth}
                y1={centerY - halfHeight}
                x2={centerX - halfWidth}
                y2={centerY + halfHeight}
                stroke="white"
                strokeOpacity={0.55}
                strokeWidth={1}
                vectorEffect="non-scaling-stroke"
              />
              {[
                [centerX - halfWidth, centerY - halfHeight],
                [centerX + halfWidth, centerY - halfHeight],
                [centerX + halfWidth, centerY + halfHeight],
                [centerX - halfWidth, centerY + halfHeight]
              ].map(([cornerX, cornerY], index) => (
                <rect
                  key={index}
                  x={cornerX - 1.2}
                  y={cornerY - 1.2}
                  width={2.4}
                  height={2.4}
                  fill="white"
                  stroke="black"
                  strokeOpacity={0.65}
                  strokeWidth={0.5}
                  vectorEffect="non-scaling-stroke"
                />
              ))}
            </g>
          </svg>
        ) : null}

        {selected && box && design ? (
          <div
            className="pointer-events-none absolute z-30 grid h-[22px] w-[22px] -translate-x-1/2 -translate-y-1/2 place-items-center rounded-full border bg-background/90 text-foreground shadow"
            style={{ left: `${box.handle.x * 100}%`, top: `${box.handle.y * 100}%` }}
            aria-hidden="true"
          >
            <RotateIcon size={12} />
          </div>
        ) : null}

        {design ? (
          <div
            className="pointer-events-none absolute z-40 -translate-x-1/2 -translate-y-1/2"
            style={{ left: `${hotspotX * 100}%`, top: `${hotspotY * 100}%` }}
          >
            <div className="relative h-6 w-6">
              <span className="absolute left-0 top-1/2 h-px w-full bg-primary/90" />
              <span className="absolute left-1/2 top-0 h-full w-px bg-primary/90" />
              <span className="absolute inset-1 rounded-full border border-primary/90" />
            </div>
          </div>
        ) : null}
      </div>
      </div>

      <div className="flex flex-col items-center gap-1 text-[11px] text-muted-foreground">
        <div className="flex items-center gap-3">
          <span>
            {Math.round(x * 100)}%, {Math.round(y * 100)}%
          </span>
          <span>
            {Math.round(hotspotX * 100)}%, {Math.round(hotspotY * 100)}%
          </span>
        </div>
        <span aria-hidden={!hotspotWarn} className={`text-amber-500 ${hotspotWarn ? "" : "invisible"}`}>
          {transparentHint}
        </span>
      </div>
    </div>
  );
}
