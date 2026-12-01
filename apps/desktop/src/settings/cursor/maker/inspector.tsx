/** 制作器参数面板：素材、变换、位置、热点、效果与输出尺寸 */

import type { ReactNode } from "react";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf } from "@/i18n";
import { Button, Card, Check, NumberField, Select, Toggle } from "@/settings/components/controls";
import {
  sourcePreviewUrl,
  type CursorDesign,
  type RenderResult
} from "@/settings/cursor/api";

interface InspectorProps {
  design: CursorDesign | null;
  rendered: RenderResult | null;
  onPatch: (patch: Partial<CursorDesign>, history?: boolean) => void;
  onChooseIcon: () => void;
  onUpload: () => void;
  onAutoTip: () => void;
  onCenter: () => void;
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-3 border-b py-2 last:border-b-0">
      <span className="text-xs text-muted-foreground">{label}</span>
      <div className="flex items-center gap-2">{children}</div>
    </div>
  );
}

function Range({
  value,
  min,
  max,
  step = 1,
  ariaLabel,
  onChange,
  onCommit
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  ariaLabel: string;
  onChange: (value: number) => void;
  onCommit: () => void;
}) {
  return (
    <input
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      aria-label={ariaLabel}
      className="h-1.5 w-24 cursor-pointer appearance-none rounded-full bg-border accent-primary [&::-webkit-slider-thumb]:h-3.5 [&::-webkit-slider-thumb]:w-3.5 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-primary"
      onPointerDown={onCommit}
      onChange={(event) => onChange(Number(event.target.value))}
    />
  );
}

const SIZE_CHOICES = [32, 64, 128, 256];

export function CursorInspector({
  design,
  rendered,
  onPatch,
  onChooseIcon,
  onUpload,
  onAutoTip,
  onCenter
}: InspectorProps) {
  const config = useAppConfig();
  const t = tOf(config.system.language);

  const sourceControls = (
    <div className="flex items-center gap-2">
      <Button onClick={onChooseIcon}>{t("cursorMaker.chooseIcon")}</Button>
      <Button onClick={onUpload}>{t("cursorMaker.uploadImage")}</Button>
    </div>
  );

  if (!design) {
    return (
      <div className="flex h-full flex-col gap-3">
        <p className="text-xs leading-relaxed text-muted-foreground">{t("cursorMaker.roleUnsetHint")}</p>
        {sourceControls}
      </div>
    );
  }

  const percent = (value: number) => Math.round(value * 100);
  const toggleSize = (size: number) => {
    const has = design.sizes.includes(size);
    if (has && design.sizes.length === 1) return;
    const sizes = has ? design.sizes.filter((item) => item !== size) : [...design.sizes, size].sort((a, b) => a - b);
    onPatch({ sizes });
  };

  return (
    <div className="flex flex-col gap-4">
      <Card className="px-3">
        <Field label={t("cursorMaker.assets")}>
          <div className="flex items-center gap-2">
            <img
              src={sourcePreviewUrl(design.source)}
              alt=""
              draggable={false}
              className={`h-8 w-8 rounded-sm [image-rendering:pixelated] ${
                design.source.kind === "texture" ? "object-cover object-left-top" : "object-contain"
              }`}
            />
            <span className="text-xs text-muted-foreground">
              {design.source.kind === "image" ? t("cursorMaker.sourceImage") : t("cursorMaker.sourceTexture")}
            </span>
          </div>
        </Field>
        <div className="py-2">{sourceControls}</div>
      </Card>

      <Card className="px-3">
        <Field label={t("cursorMaker.scale")}>
          <Range
            value={Math.round(design.scale * 100)}
            min={10}
            max={160}
            ariaLabel={t("cursorMaker.scale")}
            onCommit={() => onPatch({}, true)}
            onChange={(value) => onPatch({ scale: value / 100 }, false)}
          />
          <NumberField
            value={Math.round(design.scale * 100)}
            min={10}
            max={160}
            ariaLabel={t("cursorMaker.scale")}
            onChange={(value) => onPatch({ scale: value / 100 })}
          />
        </Field>
        <Field label={t("cursorMaker.rotation")}>
          <Range
            value={design.rotation}
            min={0}
            max={360}
            ariaLabel={t("cursorMaker.rotation")}
            onCommit={() => onPatch({}, true)}
            onChange={(value) => onPatch({ rotation: value }, false)}
          />
          <NumberField
            value={Math.round(design.rotation)}
            min={0}
            max={360}
            ariaLabel={t("cursorMaker.rotation")}
            onChange={(value) => onPatch({ rotation: value })}
          />
        </Field>
        <Field label={t("cursorMaker.flip")}>
          <div className="flex items-center gap-3">
            <label className="flex items-center gap-1.5 text-xs">
              <Toggle
                checked={design.flipX}
                label={t("cursorMaker.flipX")}
                onChange={(flipX) => onPatch({ flipX })}
              />
              X
            </label>
            <label className="flex items-center gap-1.5 text-xs">
              <Toggle
                checked={design.flipY}
                label={t("cursorMaker.flipY")}
                onChange={(flipY) => onPatch({ flipY })}
              />
              Y
            </label>
          </div>
        </Field>
      </Card>

      <Card className="px-3">
        <Field label={t("cursorMaker.positionX")}>
          <NumberField
            value={percent(design.x)}
            min={0}
            max={100}
            ariaLabel={t("cursorMaker.positionX")}
            onChange={(value) => onPatch({ x: value / 100 })}
          />
        </Field>
        <Field label={t("cursorMaker.positionY")}>
          <NumberField
            value={percent(design.y)}
            min={0}
            max={100}
            ariaLabel={t("cursorMaker.positionY")}
            onChange={(value) => onPatch({ y: value / 100 })}
          />
        </Field>
        <div className="py-2">
          <Button onClick={onCenter}>{t("cursorMaker.center")}</Button>
        </div>
      </Card>

      <Card className="px-3">
        <Field label={t("cursorMaker.hotspotX")}>
          <NumberField
            value={percent(design.hotspotX)}
            min={0}
            max={100}
            ariaLabel={t("cursorMaker.hotspotX")}
            onChange={(value) => onPatch({ hotspotX: value / 100 })}
          />
        </Field>
        <Field label={t("cursorMaker.hotspotY")}>
          <NumberField
            value={percent(design.hotspotY)}
            min={0}
            max={100}
            ariaLabel={t("cursorMaker.hotspotY")}
            onChange={(value) => onPatch({ hotspotY: value / 100 })}
          />
        </Field>
        <div className="flex flex-wrap items-center gap-2 py-2">
          <Button onClick={onAutoTip} disabled={!rendered?.tip}>
            {t("cursorMaker.autoTip")}
          </Button>
          <Button
            onClick={() =>
              onPatch({ hotspotX: 0.5, hotspotY: 0.5 })
            }
          >
            {t("cursorMaker.hotspotCenter")}
          </Button>
        </div>
        {rendered && !rendered.hotspotOpaque ? (
          <p className="pb-2 text-[11px] text-amber-500">{t("cursorMaker.hotspotTransparent")}</p>
        ) : null}
      </Card>

      <Card className="px-3">
        <Field label={t("cursorMaker.outline")}>
          <Toggle
            checked={design.outline}
            label={t("cursorMaker.outline")}
            onChange={(outline) => onPatch({ outline })}
          />
        </Field>
        {design.outline ? (
          <Field label={t("cursorMaker.outlineWidth")}>
            <Select
              value={String(design.outlineWidth)}
              ariaLabel={t("cursorMaker.outlineWidth")}
              options={[1, 2, 3].map((width) => ({ value: String(width), label: String(width) }))}
              onChange={(value) => onPatch({ outlineWidth: Number(value) })}
            />
          </Field>
        ) : null}
        <Field label={t("cursorMaker.glint")}>
          <Toggle
            checked={design.glint}
            label={t("cursorMaker.glint")}
            onChange={(glint) => onPatch({ glint })}
          />
        </Field>
        {design.glint ? (
          <>
            <Field label={t("cursorMaker.glintFrames")}>
              <NumberField
                value={design.glintFrames}
                min={8}
                max={48}
                ariaLabel={t("cursorMaker.glintFrames")}
                onChange={(glintFrames) => onPatch({ glintFrames })}
              />
            </Field>
            <Field label={t("cursorMaker.glintDelay")}>
              <NumberField
                value={design.glintDelay}
                min={16}
                max={400}
                ariaLabel={t("cursorMaker.glintDelay")}
                onChange={(glintDelay) => onPatch({ glintDelay })}
              />
            </Field>
            <Field label={t("cursorMaker.glintSpeed")}>
              <Range
                value={Math.round(design.glintSpeed * 100)}
                min={10}
                max={100}
                ariaLabel={t("cursorMaker.glintSpeed")}
                onCommit={() => onPatch({}, true)}
                onChange={(value) => onPatch({ glintSpeed: value / 100 }, false)}
              />
              <NumberField
                value={Math.round(design.glintSpeed * 100)}
                min={10}
                max={100}
                ariaLabel={t("cursorMaker.glintSpeed")}
                onChange={(value) => onPatch({ glintSpeed: value / 100 })}
              />
            </Field>
            <Field label={t("cursorMaker.glintIntensity")}>
              <Range
                value={Math.round(design.glintIntensity * 100)}
                min={0}
                max={100}
                ariaLabel={t("cursorMaker.glintIntensity")}
                onCommit={() => onPatch({}, true)}
                onChange={(value) => onPatch({ glintIntensity: value / 100 }, false)}
              />
              <NumberField
                value={Math.round(design.glintIntensity * 100)}
                min={0}
                max={100}
                ariaLabel={t("cursorMaker.glintIntensity")}
                onChange={(value) => onPatch({ glintIntensity: value / 100 })}
              />
            </Field>
          </>
        ) : null}
      </Card>

      <Card className="px-3">
        <Field label={t("cursorMaker.sizes")}>
          <div className="flex items-center gap-3">
            {SIZE_CHOICES.map((size) => (
              <Check
                key={size}
                checked={design.sizes.includes(size)}
                label={String(size)}
                onChange={() => toggleSize(size)}
              />
            ))}
          </div>
        </Field>
        <p className="py-2 text-[11px] leading-relaxed text-muted-foreground">{t("cursorMaker.outputHint")}</p>
      </Card>
    </div>
  );
}
