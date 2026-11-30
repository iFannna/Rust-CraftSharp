/** 光标预览：静态图或按 .ani 帧间隔循环播放 */

import { useEffect, useState } from "react";
import type { CursorFrame } from "@/settings/cursor/api";
import { CursorIcon } from "@/ui/icons";
import { cn } from "@/ui/lib/utils";

export function CursorPreview({
  frames,
  size = 32,
  className
}: {
  frames: CursorFrame[];
  size?: number;
  className?: string;
}) {
  const [step, setStep] = useState(0);

  useEffect(() => {
    setStep(0);
    if (frames.length <= 1) return;
    let cancelled = false;
    let timer = 0;
    let index = 0;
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
  }, [frames]);

  const frame = frames[Math.min(step, frames.length - 1)];
  return (
    <span
      className={cn("inline-flex flex-none items-center justify-center", className)}
      style={{ width: size, height: size }}
    >
      {frame ? (
        <img
          src={frame.png}
          alt=""
          draggable={false}
          className="max-h-full max-w-full object-contain [image-rendering:pixelated]"
        />
      ) : (
        <CursorIcon size={Math.round(size * 0.75)} className="text-muted-foreground/60" />
      )}
    </span>
  );
}
