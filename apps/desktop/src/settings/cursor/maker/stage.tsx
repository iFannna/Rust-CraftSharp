/** 制作器舞台：预览帧播放、PS 式变换框、图标与热点拖拽 */

import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { CursorDesign, RenderResult } from "@/settings/cursor/api";
import { sourcePreviewUrl } from "@/settings/cursor/api";
import { CursorIcon } from "@/ui/icons";

type Background = "checker" | "dark" | "light";

interface StageProps {
  roleKey: string;
  design: CursorDesign | null;
  rendered: RenderResult | null;
  renderedFor: CursorDesign | null;
  play: boolean;
  grid: boolean;
  background: Background;
  hint: string;
  transparentHint: string;
  selected: boolean;
  onPreviewSize: (size: number) => void;
  onSelectChange: (selected: boolean) => void;
  onPatch: (patch: Partial<CursorDesign>) => void;
}

const BACKGROUNDS: Record<Background, string> = {
  checker:
    "repeating-conic-gradient(rgba(255,255,255,0.055) 0deg 90deg, rgba(0,0,0,0.18) 90deg 180deg)",
  dark: "linear-gradient(#1a1c1f, #1a1c1f)",
  light: "linear-gradient(#d9dde3, #d9dde3)"
};

const MIN_SCALE = 0.1;
const MAX_SCALE = 1.6;
const HANDLE_HIT = 14;
const ROTATE_HIT = 32;
const MAX_PREVIEW = 512;

interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

type DragState =
  | { kind: "icon"; offsetX: number; offsetY: number }
  | { kind: "hotspot" }
  | { kind: "scale"; startDistance: number; startScale: number }
  | { kind: "rotate"; startAngle: number; startRotation: number };

type Drag = DragState | null;

interface Live {
  x?: number;
  y?: number;
  hotspotX?: number;
  hotspotY?: number;
  scale?: number;
  rotation?: number;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function corners(box: Box): [number, number][] {
  return [
    [box.x0, box.y0],
    [box.x1, box.y0],
    [box.x1, box.y1],
    [box.x0, box.y1]
  ];
}

export function CursorStage({
  roleKey,
  design,
  rendered,
  renderedFor,
  play,
  grid,
  background,
  hint,
  transparentHint,
  selected,
  onPreviewSize,
  onSelectChange,
  onPatch
}: StageProps) {
  const boxRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag>(null);
  // 松手后继续用旧帧做 CSS 变换，等新帧到达再撤掉，避免回跳
  const [settle, setSettle] = useState<DragState | null>(null);
  const [base, setBase] = useState<CursorDesign | null>(null);
  const [live, setLive] = useState<Live | null>(null);
  const pendingLive = useRef<Live | null>(null);
  const rafRef = useRef(0);
  const [step, setStep] = useState(0);
  const stepRef = useRef(0);
  const [bbox, setBbox] = useState<Box | null>(null);
  const [bboxFrame, setBboxFrame] = useState("");
  const [cursor, setCursor] = useState("default");
  const [side, setSide] = useState(320);
  const frames = rendered?.frames ?? [];

  useEffect(() => {
    setDrag(null);
    setSettle(null);
    setBase(null);
    setLive(null);
    stepRef.current = 0;
    setStep(0);
    setBboxFrame("");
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

  // 渲染尺寸与屏幕设备像素一一对应，避免浏览器二次缩放
  useEffect(() => {
    const update = () => {
      const dpr = window.devicePixelRatio || 1;
      const css = Math.max(240, Math.min(340, Math.floor(MAX_PREVIEW / dpr)));
      const device = Math.min(MAX_PREVIEW, Math.round(css * dpr));
      setSide(device / dpr);
      onPreviewSize(device);
    };
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, [onPreviewSize]);

  useEffect(() => {
    if (!play || frames.length <= 1) return;
    let cancelled = false;
    let index = frames.length ? stepRef.current % frames.length : 0;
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

  const firstFrame = frames[0]?.png ?? "";
  useEffect(() => {
    // 新帧和新外框都就绪后再撤掉拖拽变换
    if (!settle || renderedFor !== design || bboxFrame !== firstFrame) return;
    setSettle(null);
    setBase(null);
    setLive(null);
  }, [settle, renderedFor, design, bboxFrame, firstFrame]);

  useEffect(() => {
    if (!firstFrame) {
      setBbox(null);
      setBboxFrame("");
      return;
    }
    let cancelled = false;
    const image = new Image();
    image.onload = () => {
      if (cancelled) return;
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      if (!context) return;
      context.drawImage(image, 0, 0);
      const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
      let x0 = canvas.width;
      let y0 = canvas.height;
      let x1 = -1;
      let y1 = -1;
      for (let y = 0; y < canvas.height; y += 1) {
        for (let x = 0; x < canvas.width; x += 1) {
          if (data[(y * canvas.width + x) * 4 + 3] <= 8) continue;
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
      }
      if (x1 < 0) {
        setBbox(null);
        setBboxFrame(firstFrame);
        return;
      }
      setBbox({
        x0: x0 / canvas.width,
        y0: y0 / canvas.height,
        x1: (x1 + 1) / canvas.width,
        y1: (y1 + 1) / canvas.height
      });
      setBboxFrame(firstFrame);
    };
    image.src = firstFrame;
    return () => {
      cancelled = true;
    };
  }, [firstFrame]);

  const scale = live?.scale ?? design?.scale ?? 0.65;
  const rotation = live?.rotation ?? design?.rotation ?? 0;
  const center = { x: live?.x ?? design?.x ?? 0.5, y: live?.y ?? design?.y ?? 0.5 };
  const hotspot = {
    x: live?.hotspotX ?? design?.hotspotX ?? 0.5,
    y: live?.hotspotY ?? design?.hotspotY ?? 0.5
  };

  // 新一帧到达时立即停止变换，避免新帧再叠一次偏移
  const settling = settle && renderedFor !== design ? settle : null;
  const activeDrag = drag ?? settling;
  // 外框要等新帧和新外接框都就绪后再切回静态值
  const boxSettling = settle && (renderedFor !== design || bboxFrame !== firstFrame) ? settle : null;
  const boxDrag = drag ?? boxSettling;
  const reference = base ?? design;

  const box = useMemo<Box | null>(() => {
    if (!design || !bbox || !reference) return null;
    if (boxDrag?.kind === "icon") {
      return {
        x0: bbox.x0 + center.x - reference.x,
        y0: bbox.y0 + center.y - reference.y,
        x1: bbox.x1 + center.x - reference.x,
        y1: bbox.y1 + center.y - reference.y
      };
    }
    if (boxDrag?.kind !== "scale" && boxDrag?.kind !== "rotate") return bbox;
    const ratio = scale / Math.max(0.05, reference.scale);
    const halfWidth = ((bbox.x1 - bbox.x0) * ratio) / 2;
    const halfHeight = ((bbox.y1 - bbox.y0) * ratio) / 2;
    return {
      x0: center.x - halfWidth,
      y0: center.y - halfHeight,
      x1: center.x + halfWidth,
      y1: center.y + halfHeight
    };
  }, [bbox, design, reference, boxDrag?.kind, scale, center.x, center.y]);

  const frame = frames[Math.min(step, frames.length - 1)];

  // 拖拽期间对已渲染帧做 CSS 变换，附魔动画继续播放，松手后重渲染校正
  const dragStyle = useMemo(() => {
    if (!frame || !reference || !activeDrag) return undefined;
    const dx = (center.x - reference.x) * side;
    const dy = (center.y - reference.y) * side;
    const extraScale = activeDrag.kind === "scale" ? Math.max(0.01, scale / Math.max(0.01, reference.scale)) : 1;
    const extraRotate = activeDrag.kind === "rotate" ? rotation - reference.rotation : 0;
    return {
      transformOrigin: `${reference.x * 100}% ${reference.y * 100}%`,
      transform: `translate(${dx}px, ${dy}px) rotate(${extraRotate}deg) scale(${extraScale})`
    };
  }, [frame, reference, activeDrag, center.x, center.y, scale, rotation, side]);

  const pointerAt = (event: ReactPointerEvent<HTMLDivElement>) => {
    const rect = boxRef.current?.getBoundingClientRect();
    if (!rect) return null;
    return {
      rect,
      x: clamp((event.clientX - rect.left) / rect.width, 0, 1),
      y: clamp((event.clientY - rect.top) / rect.height, 0, 1)
    };
  };

  const distance = (rect: DOMRect, x: number, y: number, cx: number, cy: number) =>
    Math.hypot((x - cx) * rect.width, (y - cy) * rect.height);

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
    if (value && value !== live) setLive(value);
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
    // 新帧未到时沿用旧帧的参考位置，连续拖拽才不会回跳
    const startBase = renderedFor === design ? design : base ?? design;
    const point = pointerAt(event);
    if (!point) return;
    const { rect, x, y } = point;
    const insideBox = box ? x >= box.x0 && x <= box.x1 && y >= box.y0 && y <= box.y1 : false;

    if (!selected) {
      if (!insideBox) return;
      onSelectChange(true);
    } else {
      if (distance(rect, x, y, hotspot.x, hotspot.y) <= 12) {
        setBase(startBase);
        setSettle(null);
        setDrag({ kind: "hotspot" });
        setLive({ hotspotX: x, hotspotY: y });
        setCursor("grabbing");
        event.currentTarget.setPointerCapture(event.pointerId);
        return;
      }
      if (box) {
        const outside = x < box.x0 || x > box.x1 || y < box.y0 || y > box.y1;
        const points = corners(box);
        for (let index = 0; index < points.length; index += 1) {
          const [cornerX, cornerY] = points[index];
          const away = distance(rect, x, y, cornerX, cornerY);
          if (away <= HANDLE_HIT) {
            const startDistance = Math.max(1, distance(rect, x, y, center.x, center.y));
            setBase(startBase);
            setSettle(null);
            setDrag({ kind: "scale", startDistance, startScale: scale });
            setLive({ scale });
            setCursor(index % 2 === 0 ? "nwse-resize" : "nesw-resize");
            event.currentTarget.setPointerCapture(event.pointerId);
            return;
          }
          if (away <= ROTATE_HIT && outside) {
            const startAngle = Math.atan2((y - center.y) * rect.height, (x - center.x) * rect.width);
            setBase(startBase);
            setSettle(null);
            setDrag({ kind: "rotate", startAngle, startRotation: rotation });
            setLive({ rotation });
            setCursor("grabbing");
            event.currentTarget.setPointerCapture(event.pointerId);
            return;
          }
        }
      }
      if (!insideBox) {
        onSelectChange(false);
        return;
      }
    }

    setBase(startBase);
    setSettle(null);
    setDrag({ kind: "icon", offsetX: x - center.x, offsetY: y - center.y });
    setLive({ x: center.x, y: center.y });
    setCursor("grabbing");
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const point = pointerAt(event);
    if (!point) return;
    const { rect, x, y } = point;

    if (!drag) {
      if (!design) return;
      const insideBox = box ? x >= box.x0 && x <= box.x1 && y >= box.y0 && y <= box.y1 : false;
      if (!selected) {
        setCursor(insideBox ? "pointer" : "default");
        return;
      }
      if (distance(rect, x, y, hotspot.x, hotspot.y) <= 12) {
        setCursor("pointer");
        return;
      }
      if (box) {
        const outside = x < box.x0 || x > box.x1 || y < box.y0 || y > box.y1;
        for (const [index, [cornerX, cornerY]] of corners(box).entries()) {
          const away = distance(rect, x, y, cornerX, cornerY);
          if (away <= HANDLE_HIT) {
            setCursor(index % 2 === 0 ? "nwse-resize" : "nesw-resize");
            return;
          }
          if (away <= ROTATE_HIT && outside) {
            setCursor("grab");
            return;
          }
        }
      }
      setCursor(insideBox ? "move" : "default");
      return;
    }

    if (drag.kind === "icon") {
      queueLive({
        x: snapToPixel(clamp(x - drag.offsetX, 0, 1)),
        y: snapToPixel(clamp(y - drag.offsetY, 0, 1))
      });
      return;
    }
    if (drag.kind === "hotspot") {
      queueLive({ hotspotX: snapToPixel(x), hotspotY: snapToPixel(y) });
      return;
    }
    if (drag.kind === "scale") {
      const away = distance(rect, x, y, center.x, center.y);
      const next = clamp((drag.startScale * away) / drag.startDistance, MIN_SCALE, MAX_SCALE);
      queueLive({ scale: Math.round(next * 100) / 100 });
      return;
    }
    const angle = Math.atan2((y - center.y) * rect.height, (x - center.x) * rect.width);
    let delta = ((angle - drag.startAngle) * 180) / Math.PI;
    delta = (((delta + 180) % 360) + 360) % 360 - 180;
    const next = (((drag.startRotation + delta) % 360) + 360) % 360;
    queueLive({ rotation: Math.round(next) });
  };

  const finishDrag = (commit: boolean) => {
    if (!drag) return;
    const current = flushLive();
    let patched = false;
    if (drag && commit) {
      if (drag.kind === "icon" && current?.x !== undefined && current.y !== undefined) {
        onPatch({ x: current.x, y: current.y });
        patched = true;
      } else if (drag.kind === "hotspot" && current?.hotspotX !== undefined && current.hotspotY !== undefined) {
        onPatch({ hotspotX: current.hotspotX, hotspotY: current.hotspotY });
        patched = true;
      } else if (drag.kind === "scale" && current?.scale !== undefined) {
        onPatch({ scale: current.scale });
        patched = true;
      } else if (drag.kind === "rotate" && current?.rotation !== undefined) {
        onPatch({ rotation: current.rotation });
        patched = true;
      }
    }
    if (patched) {
      // 保留当前帧的变换直到设计重渲染完成
      setSettle(drag);
    } else {
      setSettle(null);
      setBase(null);
      setLive(null);
    }
    setDrag(null);
    setCursor("default");
  };

  return (
    <div className="flex min-w-0 flex-1 flex-col items-center gap-3">
      <div
        ref={boxRef}
        className="relative touch-none select-none overflow-hidden shadow-inner"
        style={{
          width: side,
          height: side,
          background: BACKGROUNDS[background],
          backgroundSize: background === "checker" ? "18px 18px" : undefined,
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
        <div className="pointer-events-none absolute inset-0 border border-border/60" aria-hidden="true" />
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
        ) : frame ? (
          <img
            src={frame.png}
            alt=""
            draggable={false}
            className="pointer-events-none absolute inset-0 h-full w-full object-contain [image-rendering:pixelated]"
            style={{ imageRendering: "pixelated", ...dragStyle }}
          />
        ) : (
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
              width: `${scale * 100}%`,
              transform: `translate(-50%, -50%) rotate(${rotation}deg) scaleX(${design.flipX ? -1 : 1}) scaleY(${design.flipY ? -1 : 1})`
            }}
          />
        )}

        {selected && box && design ? (
          <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            className="pointer-events-none absolute inset-0 h-full w-full"
            aria-hidden="true"
          >
            <rect
              x={box.x0 * 100}
              y={box.y0 * 100}
              width={(box.x1 - box.x0) * 100}
              height={(box.y1 - box.y0) * 100}
              fill="none"
              stroke="white"
              strokeOpacity={0.92}
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
            <line
              x1={box.x0 * 100}
              y1={box.y0 * 100}
              x2={box.x1 * 100}
              y2={box.y1 * 100}
              stroke="white"
              strokeOpacity={0.55}
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
            <line
              x1={box.x1 * 100}
              y1={box.y0 * 100}
              x2={box.x0 * 100}
              y2={box.y1 * 100}
              stroke="white"
              strokeOpacity={0.55}
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
            {corners(box).map(([cornerX, cornerY], index) => (
              <rect
                key={index}
                x={cornerX * 100 - 1.4}
                y={cornerY * 100 - 1.4}
                width={2.8}
                height={2.8}
                fill="white"
                stroke="black"
                strokeOpacity={0.65}
                strokeWidth={0.5}
                vectorEffect="non-scaling-stroke"
              />
            ))}
          </svg>
        ) : null}

        {design ? (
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
