/** 制作器参数面板：外观、热点、效果三页签 */

import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf } from "@/i18n";
import { openDialogWindow } from "@/lib/dialogWindow";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { Accordion } from "@/settings/components/accordion";
import { Button, Card, NumberField, Select, Toggle } from "@/settings/components/controls";
import { cssColorOf, rgbHexOf } from "@/settings/fileNameColor";
import {
  defaultDesign,
  sourcePreviewUrl,
  type CursorDesign,
  type RenderResult
} from "@/settings/cursor/api";
import { Button as UIButton } from "@/ui/components/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/ui/components/tooltip";
import {
  AlignBottomIcon,
  AlignCenterHorizontalIcon,
  AlignCenterVerticalIcon,
  AlignLeftIcon,
  AlignRightIcon,
  AlignTopIcon,
  AutoTipIcon,
  CursorIcon,
  FlipHorizontalIcon,
  FlipVerticalIcon
} from "@/ui/icons";
import { cn } from "@/ui/lib/utils";

interface InspectorProps {
  roleKey: string;
  design: CursorDesign | null;
  rendered: RenderResult | null;
  onPatch: (patch: Partial<CursorDesign>, history?: boolean) => void;
  onChooseIcon: () => void;
  onUpload: () => void;
  onAutoTip: () => void;
}

type InspectorTab = "appearance" | "hotspot" | "effects";

/** 色块底衬，与设置页颜色选择保持一致 */
const CHECKER: CSSProperties = {
  backgroundImage: "repeating-conic-gradient(#cccccc 0% 25%, #ffffff 0% 50%)",
  backgroundSize: "8px 8px"
};

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-3 py-2">
      <span className="text-xs text-muted-foreground">{label}</span>
      <div className="flex items-center gap-2">{children}</div>
    </div>
  );
}

/** 参数区的纯图标动作按钮，每点一次执行一次，不做开关态 */
function ActionIconButton({
  label,
  onClick,
  disabled = false,
  children
}: {
  label: string;
  onClick: () => void;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <UIButton
          type="button"
          variant="ghost"
          size="icon"
          className="h-8 w-8 transition-transform active:scale-90"
          aria-label={label}
          disabled={disabled}
          onClick={onClick}
        >
          {children}
        </UIButton>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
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

export function CursorInspector({
  roleKey,
  design,
  rendered,
  onPatch,
  onChooseIcon,
  onUpload,
  onAutoTip
}: InspectorProps) {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const [tab, setTab] = useState<InspectorTab>("appearance");
  const [alignX, setAlignX] = useState<"left" | "right">("left");
  const [alignY, setAlignY] = useState<"top" | "bottom">("top");
  const [hotspotAlignX, setHotspotAlignX] = useState<"left" | "right">("left");
  const [hotspotAlignY, setHotspotAlignY] = useState<"top" | "bottom">("top");

  // 切换角色时回到外观页，避免停留在上一个角色的页签
  useEffect(() => {
    setTab("appearance");
  }, [roleKey]);

  const sourceControls = (
    <div className="flex items-center gap-2">
      <Button onClick={onChooseIcon}>{t("cursorMaker.chooseIcon")}</Button>
      <Button onClick={onUpload}>{t("cursorMaker.uploadImage")}</Button>
    </div>
  );

  const tabs: { key: InspectorTab; label: string }[] = [
    { key: "appearance", label: t("cursorMaker.tabAppearance") },
    { key: "hotspot", label: t("cursorMaker.tabHotspot") },
    { key: "effects", label: t("cursorMaker.tabEffects") }
  ];

  // 页签栏始终显示，未选择角色时也能预览面板结构
  const tabBar = (
    <div className="flex h-10 flex-none items-stretch gap-1 px-3" role="tablist">
      {tabs.map((item) => {
        const active = tab === item.key;
        return (
          <button
            key={item.key}
            type="button"
            role="tab"
            aria-selected={active}
            className={cn(
              "relative flex items-center px-2.5 text-xs transition-colors",
              active ? "text-foreground" : "text-muted-foreground hover:text-foreground"
            )}
            onClick={() => setTab(item.key)}
          >
            {item.label}
            {active ? (
              <span className="absolute inset-x-1.5 bottom-0 h-0.5 bg-foreground" aria-hidden="true" />
            ) : null}
          </button>
        );
      })}
    </div>
  );

  // 未选图标时用默认值占位，右侧始终按完整面板展示
  const empty = design === null;
  const view = design ?? defaultDesign();

  const percent = (value: number) => Math.round(value * 100);

  const clampUnit = (value: number) => Math.min(1, Math.max(0, value));

  const pickOutlineColor = async () => {
    const picked = await openDialogWindow<string>({
      label: WINDOW_LABEL.colorPicker,
      title: t("colorPicker.title"),
      page: "color-picker",
      params: { value: view.outlineColor },
      width: 360,
      height: 460,
      anchor: WINDOW_LABEL.cursorMaker
    });
    if (picked) onPatch({ outlineColor: picked.toUpperCase() });
  };

  const toggleAlignX = () => {
    const half = rendered ? rendered.bounds[0] : 0;
    onPatch({ x: clampUnit(alignX === "left" ? half : 1 - half) });
    setAlignX(alignX === "left" ? "right" : "left");
  };

  const toggleAlignY = () => {
    const half = rendered ? rendered.bounds[1] : 0;
    onPatch({ y: clampUnit(alignY === "top" ? half : 1 - half) });
    setAlignY(alignY === "top" ? "bottom" : "top");
  };

  const toggleHotspotAlignX = () => {
    onPatch({ hotspotX: hotspotAlignX === "left" ? 0 : 1 });
    setHotspotAlignX(hotspotAlignX === "left" ? "right" : "left");
  };

  const toggleHotspotAlignY = () => {
    onPatch({ hotspotY: hotspotAlignY === "top" ? 0 : 1 });
    setHotspotAlignY(hotspotAlignY === "top" ? "bottom" : "top");
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {tabBar}

      <div className="ui-scroll min-h-0 flex-1 overflow-y-auto p-3" role="tabpanel">
        {tab === "appearance" ? (
          <div className="flex flex-col gap-4">
            <Card className="px-3">
              <div className="flex items-center justify-between gap-3 py-2">
                {design ? (
                  <img
                    src={sourcePreviewUrl(view.source)}
                    alt=""
                    draggable={false}
                    className={`h-8 w-8 flex-none rounded-sm [image-rendering:pixelated] ${
                      view.source.kind === "texture" ? "object-cover object-left-top" : "object-contain"
                    }`}
                  />
                ) : (
                  <span className="grid h-8 w-8 flex-none place-items-center rounded-sm border text-muted-foreground">
                    <CursorIcon size={16} />
                  </span>
                )}
                {sourceControls}
              </div>
            </Card>

            <div
              inert={empty}
              className={cn("flex min-w-0 flex-col gap-4", empty && "opacity-60")}
            >
            <Card className="px-3">
              <Field label={t("cursorMaker.scale")}>
                <Range
                  value={Math.round(view.scale * 100)}
                  min={10}
                  max={160}
                  ariaLabel={t("cursorMaker.scale")}
                  onCommit={() => onPatch({}, true)}
                  onChange={(value) => onPatch({ scale: value / 100 }, false)}
                />
                <NumberField
                  value={Math.round(view.scale * 100)}
                  min={10}
                  max={160}
                  ariaLabel={t("cursorMaker.scale")}
                  onChange={(value) => onPatch({ scale: value / 100 })}
                />
              </Field>
              <Field label={t("cursorMaker.rotation")}>
                <Range
                  value={view.rotation}
                  min={-360}
                  max={360}
                  ariaLabel={t("cursorMaker.rotation")}
                  onCommit={() => onPatch({}, true)}
                  onChange={(value) => onPatch({ rotation: value }, false)}
                />
                <NumberField
                  value={Math.round(view.rotation)}
                  min={-360}
                  max={360}
                  ariaLabel={t("cursorMaker.rotation")}
                  onChange={(value) => onPatch({ rotation: value })}
                />
              </Field>
              <Field label={t("cursorMaker.flip")}>
                <div className="flex items-center gap-1">
                  <ActionIconButton
                    label={t("cursorMaker.flipX")}
                    onClick={() => onPatch({ flipX: !view.flipX })}
                  >
                    <FlipHorizontalIcon size={16} />
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.flipY")}
                    onClick={() => onPatch({ flipY: !view.flipY })}
                  >
                    <FlipVerticalIcon size={16} />
                  </ActionIconButton>
                </div>
              </Field>
            </Card>

            <Card className="px-3">
              <Field label={t("cursorMaker.positionX")}>
                <NumberField
                  value={percent(view.x)}
                  min={0}
                  max={100}
                  ariaLabel={t("cursorMaker.positionX")}
                  onChange={(value) => onPatch({ x: value / 100 })}
                />
              </Field>
              <Field label={t("cursorMaker.positionY")}>
                <NumberField
                  value={percent(view.y)}
                  min={0}
                  max={100}
                  ariaLabel={t("cursorMaker.positionY")}
                  onChange={(value) => onPatch({ y: value / 100 })}
                />
              </Field>
              <Field label={t("cursorMaker.align")}>
                <div className="flex items-center gap-1">
                  <ActionIconButton
                    label={alignX === "left" ? t("cursorMaker.alignLeft") : t("cursorMaker.alignRight")}
                    disabled={!rendered}
                    onClick={toggleAlignX}
                  >
                    {alignX === "left" ? <AlignLeftIcon size={16} /> : <AlignRightIcon size={16} />}
                  </ActionIconButton>
                  <ActionIconButton
                    label={alignY === "top" ? t("cursorMaker.alignTop") : t("cursorMaker.alignBottom")}
                    disabled={!rendered}
                    onClick={toggleAlignY}
                  >
                    {alignY === "top" ? <AlignTopIcon size={16} /> : <AlignBottomIcon size={16} />}
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.alignCenterX")}
                    onClick={() => onPatch({ x: 0.5 })}
                  >
                    <AlignCenterHorizontalIcon size={16} />
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.alignCenterY")}
                    onClick={() => onPatch({ y: 0.5 })}
                  >
                    <AlignCenterVerticalIcon size={16} />
                  </ActionIconButton>
                </div>
              </Field>
            </Card>
            </div>
          </div>
        ) : null}

        {tab === "hotspot" ? (
          <div
            inert={empty}
            className={cn("flex min-w-0 flex-col gap-4", empty && "opacity-60")}
          >
            <Card className="px-3">
              <Field label={t("cursorMaker.hotspotX")}>
                <NumberField
                  value={percent(view.hotspotX)}
                  min={0}
                  max={100}
                  ariaLabel={t("cursorMaker.hotspotX")}
                  onChange={(value) => onPatch({ hotspotX: value / 100 })}
                />
              </Field>
              <Field label={t("cursorMaker.hotspotY")}>
                <NumberField
                  value={percent(view.hotspotY)}
                  min={0}
                  max={100}
                  ariaLabel={t("cursorMaker.hotspotY")}
                  onChange={(value) => onPatch({ hotspotY: value / 100 })}
                />
              </Field>
              <Field label={t("cursorMaker.align")}>
                <div className="flex items-center gap-1">
                  <ActionIconButton
                    label={
                      hotspotAlignX === "left" ? t("cursorMaker.alignLeft") : t("cursorMaker.alignRight")
                    }
                    onClick={toggleHotspotAlignX}
                  >
                    {hotspotAlignX === "left" ? <AlignLeftIcon size={16} /> : <AlignRightIcon size={16} />}
                  </ActionIconButton>
                  <ActionIconButton
                    label={hotspotAlignY === "top" ? t("cursorMaker.alignTop") : t("cursorMaker.alignBottom")}
                    onClick={toggleHotspotAlignY}
                  >
                    {hotspotAlignY === "top" ? <AlignTopIcon size={16} /> : <AlignBottomIcon size={16} />}
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.alignCenterX")}
                    onClick={() => onPatch({ hotspotX: 0.5 })}
                  >
                    <AlignCenterHorizontalIcon size={16} />
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.alignCenterY")}
                    onClick={() => onPatch({ hotspotY: 0.5 })}
                  >
                    <AlignCenterVerticalIcon size={16} />
                  </ActionIconButton>
                  <ActionIconButton
                    label={t("cursorMaker.autoTip")}
                    disabled={!rendered?.tip}
                    onClick={onAutoTip}
                  >
                    <AutoTipIcon size={16} />
                  </ActionIconButton>
                </div>
              </Field>
            </Card>
          </div>
        ) : null}

        {tab === "effects" ? (
          <div className={cn("flex min-w-0 flex-col", empty && "opacity-60")}>
            <Accordion title={t("cursorMaker.outline")}>
              <div inert={empty}>
                <Field label={t("cursorMaker.outline")}>
                  <Toggle
                    checked={view.outline}
                    label={t("cursorMaker.outline")}
                    onChange={(outline) => onPatch({ outline })}
                  />
                </Field>
                {view.outline ? (
                  <>
                    <Field label={t("cursorMaker.outlineWidth")}>
                      <Select
                        value={String(view.outlineWidth)}
                        ariaLabel={t("cursorMaker.outlineWidth")}
                        options={[1, 2, 3].map((width) => ({ value: String(width), label: String(width) }))}
                        onChange={(value) => onPatch({ outlineWidth: Number(value) })}
                      />
                    </Field>
                    <Field label={t("cursorMaker.outlineColor")}>
                      <UIButton
                        type="button"
                        variant="outline"
                        size="sm"
                        className="h-8 gap-2 px-2"
                        aria-label={t("cursorMaker.outlineColor")}
                        onClick={() => void pickOutlineColor()}
                      >
                        <span
                          className="h-4 w-4 flex-none overflow-hidden rounded-[3px] border border-black/10"
                          style={CHECKER}
                          aria-hidden="true"
                        >
                          <span
                            className="block h-full w-full"
                            style={{ backgroundColor: cssColorOf(view.outlineColor) }}
                          />
                        </span>
                        <span className="tabular-nums">{rgbHexOf(view.outlineColor)}</span>
                      </UIButton>
                    </Field>
                  </>
                ) : null}
              </div>
            </Accordion>

            <Accordion title={t("cursorMaker.glint")}>
              <div inert={empty}>
                <Field label={t("cursorMaker.glint")}>
                  <Toggle
                    checked={view.glint}
                    label={t("cursorMaker.glint")}
                    onChange={(glint) => onPatch({ glint })}
                  />
                </Field>
                {view.glint ? (
                  <>
                    <Field label={t("cursorMaker.glintFrames")}>
                      <NumberField
                        value={view.glintFrames}
                        min={8}
                        max={48}
                        ariaLabel={t("cursorMaker.glintFrames")}
                        onChange={(glintFrames) => onPatch({ glintFrames })}
                      />
                    </Field>
                    <Field label={t("cursorMaker.glintDelay")}>
                      <NumberField
                        value={view.glintDelay}
                        min={16}
                        max={400}
                        ariaLabel={t("cursorMaker.glintDelay")}
                        onChange={(glintDelay) => onPatch({ glintDelay })}
                      />
                    </Field>
                    <Field label={t("cursorMaker.glintSpeed")}>
                      <Range
                        value={Math.round(view.glintSpeed * 100)}
                        min={10}
                        max={100}
                        ariaLabel={t("cursorMaker.glintSpeed")}
                        onCommit={() => onPatch({}, true)}
                        onChange={(value) => onPatch({ glintSpeed: value / 100 }, false)}
                      />
                      <NumberField
                        value={Math.round(view.glintSpeed * 100)}
                        min={10}
                        max={100}
                        ariaLabel={t("cursorMaker.glintSpeed")}
                        onChange={(value) => onPatch({ glintSpeed: value / 100 })}
                      />
                    </Field>
                    <Field label={t("cursorMaker.glintIntensity")}>
                      <Range
                        value={Math.round(view.glintIntensity * 100)}
                        min={0}
                        max={100}
                        ariaLabel={t("cursorMaker.glintIntensity")}
                        onCommit={() => onPatch({}, true)}
                        onChange={(value) => onPatch({ glintIntensity: value / 100 }, false)}
                      />
                      <NumberField
                        value={Math.round(view.glintIntensity * 100)}
                        min={0}
                        max={100}
                        ariaLabel={t("cursorMaker.glintIntensity")}
                        onChange={(value) => onPatch({ glintIntensity: value / 100 })}
                      />
                    </Field>
                  </>
                ) : null}
              </div>
            </Accordion>
          </div>
        ) : null}
      </div>
    </div>
  );
}
