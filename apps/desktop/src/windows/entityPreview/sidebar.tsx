import type { ChangeEvent, RefObject } from "react";
import { ENTITIES, GROUPS, type EntityId } from "@/entity3d";
import { Button } from "@/ui/components/button";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue
} from "@/ui/components/select";
import { BACKGROUND_OPTIONS, SKIN_OPTIONS } from "./constants";
import { CheckField, Group, PreviewRow, PreviewSelect } from "./fields";

export interface SelectOption {
  value: string;
  label: string;
}

interface DecorOption {
  id: string;
  label: string;
}

interface DecorSlotInfo {
  id: string;
  label: string;
  options: DecorOption[];
}

interface SoundOption {
  key: string;
  label: string;
}

export interface SidebarModel {
  entity: EntityId;
  variant: string;
  baby: boolean;
  skin: string;
  slim: boolean;
  checker: boolean;
  wireframe: boolean;
  hitbox: boolean;
  autoRotate: boolean;
  followMouse: boolean;
  playing: boolean;
  speed: number;
  animation: string;
  animationOptions: SelectOption[];
  variantOptions: SelectOption[];
  supportsBaby: boolean;
  decorSlots: DecorSlotInfo[];
  decorOptions: DecorOption[];
  decorOn: Record<string, boolean>;
  slotChoice: Record<string, string>;
  soundOptions: SoundOption[];
  soundVariantOptions: { id: string; label: string }[];
  activeSoundVariant: string;
  activeSound?: SoundOption;
}

export interface SidebarActions {
  onEntity: (next: EntityId) => void;
  onVariant: (next: string) => void;
  onBaby: (next: boolean) => void;
  onSkin: (next: string) => void;
  onSlim: (next: boolean) => void;
  onSkinFile: (event: ChangeEvent<HTMLInputElement>) => void;
  onChooseSlot: (slotId: string, next: string) => void;
  onDecorToggle: (id: string, next: boolean) => void;
  onAnimation: (next: string) => void;
  onPlayingToggle: () => void;
  onSpeed: (next: number) => void;
  onSoundVariant: (next: string) => void;
  onSoundEvent: (next: string) => void;
  onPlaySound: () => void;
  onResetOrbit: () => void;
  onAutoRotate: (next: boolean) => void;
  onFollowMouse: (next: boolean) => void;
  onChecker: (next: boolean) => void;
  onWireframe: (next: boolean) => void;
  onHitbox: (next: boolean) => void;
  skinInputRef: RefObject<HTMLInputElement | null>;
}

export function Sidebar({ model, actions }: { model: SidebarModel; actions: SidebarActions }) {
  const {
    entity,
    variant,
    baby,
    skin,
    slim,
    checker,
    wireframe,
    hitbox,
    autoRotate,
    followMouse,
    playing,
    speed,
    animation,
    animationOptions,
    variantOptions,
    supportsBaby,
    decorSlots,
    decorOptions,
    decorOn,
    slotChoice,
    soundOptions,
    soundVariantOptions,
    activeSoundVariant,
    activeSound
  } = model;
  const {
    onEntity,
    onVariant,
    onBaby,
    onSkin,
    onSlim,
    onSkinFile,
    onChooseSlot,
    onDecorToggle,
    onAnimation,
    onPlayingToggle,
    onSpeed,
    onSoundVariant,
    onSoundEvent,
    onPlaySound,
    onResetOrbit,
    onAutoRotate,
    onFollowMouse,
    onChecker,
    onWireframe,
    onHitbox,
    skinInputRef
  } = actions;
  return (
          <aside className="ui-scroll-auto flex w-[300px] flex-none flex-col gap-3 overflow-y-auto border-l p-3.5">
            <Group title="实体">
              <PreviewRow label="模型">
                <Select
                  value={entity}
                  onValueChange={(next) => onEntity(next)}
                >
                  <SelectTrigger aria-label="模型" className="h-9 w-auto min-w-0 flex-1">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent position="popper" className="max-h-72 min-w-[var(--radix-select-trigger-width)]">
                    {GROUPS.map((group) => {
                      const items = ENTITIES.filter((item) => item.group === group.id);
                      if (!items.length) return null;
                      return (
                        <SelectGroup key={group.id}>
                          <SelectLabel>{group.label}</SelectLabel>
                          {items.map((item) => (
                            <SelectItem key={item.id} value={item.id}>
                              {item.label}
                            </SelectItem>
                          ))}
                        </SelectGroup>
                      );
                    })}
                  </SelectContent>
                </Select>
              </PreviewRow>
              {variantOptions.length > 1 ? (
                <PreviewRow label="变体">
                  <PreviewSelect
                    value={variant}
                    options={variantOptions}
                    onChange={onVariant}
                    ariaLabel="变体"
                  />
                </PreviewRow>
              ) : null}
              {supportsBaby ? (
                <PreviewRow label="成长">
                  <CheckField
                    checked={baby}
                    onChange={onBaby}
                    label="幼年"
                  />
                </PreviewRow>
              ) : null}
            </Group>

            {entity === "player" ? (
              <Group title="皮肤">
                <PreviewRow label="默认">
                  <PreviewSelect
                    value={skin}
                    options={SKIN_OPTIONS}
                    onChange={onSkin}
                    ariaLabel="默认皮肤"
                  />
                </PreviewRow>
                <PreviewRow label="类型">
                  <CheckField
                    checked={slim}
                    onChange={onSlim}
                    label="slim 细臂"
                  />
                </PreviewRow>
                <PreviewRow label="自定义">
                  <Button
                    type="button"
                    variant="outline"
                    className="px-3"
                    onClick={() => skinInputRef.current?.click()}
                  >
                    选择皮肤文件
                  </Button>
                  <input
                    ref={skinInputRef}
                    type="file"
                    accept="image/png,image/jpeg"
                    className="hidden"
                    onChange={onSkinFile}
                  />
                </PreviewRow>
              </Group>
            ) : null}

            {(decorSlots.length || decorOptions.length) && !baby ? (
              <Group title="外观">
                {decorSlots.map((slot) => (
                  <PreviewRow key={slot.id} label={slot.label}>
                    <PreviewSelect
                      value={slotChoice[slot.id] ?? "none"}
                      options={[{ value: "none", label: "无" }, ...slot.options.map((option) => ({ value: option.id, label: option.label }))]}
                      onChange={(next) => onChooseSlot(slot.id, next)}
                      ariaLabel={slot.label}
                    />
                  </PreviewRow>
                ))}
                {decorOptions.map((item) => (
                  <PreviewRow key={item.id}>
                    <CheckField
                      checked={!!decorOn[item.id]}
                      onChange={(next) => onDecorToggle(item.id, next)}
                      label={item.label}
                    />
                  </PreviewRow>
                ))}
              </Group>
            ) : null}

            {animationOptions.length ? (
            <Group title="动作">
              <PreviewRow label="姿态">
                <PreviewSelect
                  value={animation}
                  options={animationOptions}
                  onChange={onAnimation}
                  ariaLabel="姿态"
                />
              </PreviewRow>
              <PreviewRow label="播放">
                <Button
                  type="button"
                  variant={playing ? "outline" : "secondary"}
                  className="px-3"
                  onClick={onPlayingToggle}
                >
                  {playing ? "暂停" : "播放"}
                </Button>
                <input
                  type="range"
                  min={0.25}
                  max={2}
                  step={0.25}
                  value={speed}
                  aria-label="播放速度"
                  className="min-w-0 flex-1 accent-primary"
                  onChange={(event) => onSpeed(Number(event.target.value))}
                />
                <span className="w-10 flex-none text-right text-xs text-muted-foreground">{speed}x</span>
              </PreviewRow>
            </Group>
            ) : null}

            <Group title="声音">
              {soundOptions.length ? (
                <>
                  {soundVariantOptions.length > 1 ? (
                    <PreviewRow label="声线">
                      <PreviewSelect
                        value={activeSoundVariant}
                        options={soundVariantOptions.map((item) => ({ value: item.id, label: item.label }))}
                        onChange={onSoundVariant}
                        ariaLabel="声音变体"
                      />
                    </PreviewRow>
                  ) : null}
                  <PreviewRow label="事件">
                    <PreviewSelect
                      value={activeSound?.key ?? ""}
                      options={soundOptions.map((item) => ({ value: item.key, label: item.label }))}
                      onChange={onSoundEvent}
                      ariaLabel="声音事件"
                    />
                  </PreviewRow>
                  <PreviewRow>
                    <Button
                      type="button"
                      variant="outline"
                      className="px-3"
                      onClick={onPlaySound}
                    >
                      播放
                    </Button>
                  </PreviewRow>
                </>
              ) : (
                <div className="text-xs text-muted-foreground">该实体没有原版音效</div>
              )}
            </Group>

            <Group title="相机">
              <PreviewRow>
                <Button type="button" variant="outline" className="px-3" onClick={onResetOrbit}>
                  重置视角
                </Button>
                <CheckField
                  checked={autoRotate}
                  onChange={onAutoRotate}
                  label="自动旋转"
                />
              </PreviewRow>
              <PreviewRow>
                <CheckField
                  checked={followMouse}
                  onChange={onFollowMouse}
                  label="鼠标跟随"
                />
              </PreviewRow>
              <div className="text-xs text-muted-foreground">左键拖拽旋转，滚轮缩放</div>
            </Group>

            <Group title="显示">
              <PreviewRow label="背景">
                <PreviewSelect
                  value={checker ? "checker" : "dark"}
                  options={BACKGROUND_OPTIONS}
                  onChange={(next) => onChecker(next === "checker")}
                  ariaLabel="背景"
                />
              </PreviewRow>
              <PreviewRow>
                <CheckField
                  checked={wireframe}
                  onChange={onWireframe}
                  label="线框模式"
                />
              </PreviewRow>
              <PreviewRow>
                <CheckField
                  checked={hitbox}
                  onChange={onHitbox}
                  label="碰撞箱"
                />
              </PreviewRow>
            </Group>
          </aside>
  );
}
