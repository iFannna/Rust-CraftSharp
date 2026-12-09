import type { ReactNode } from "react";
import { toast } from "sonner";
import type { InventoryConfig } from "@/config/appConfig";
import { defaultConfig, updateConfig } from "@/config/appConfig";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf } from "@/i18n";
import { openDialogWindow } from "@/lib/dialogWindow";
import { setInventoryVisible } from "@/lib/windowControls";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { Accordion } from "@/settings/components/accordion";
import { confirmRestoreDefaults } from "@/settings/confirmRestore";
import {
  ActionBar,
  Button,
  Note,
  NumberField,
  Row,
  SectionHead,
  SectionSubhead,
  Select,
  Toggle
} from "@/settings/components/controls";
import { FileNameColorPicker } from "@/settings/components/fileNameColorPicker";
import { clickModeOptions, inventoryStyleOptions } from "@/settings/options";
import { useCardState } from "@/settings/useCardState";

function CardBlock({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  const card = useCardState(id);
  return (
    <Accordion title={title} open={card.open} onOpenChange={card.onChange}>
      {children}
    </Accordion>
  );
}

function InventoryCardContent() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const inventory = config.inventory;
  const patch = (next: Partial<InventoryConfig>) => updateConfig({ inventory: next });
  const styleLabel =
    inventoryStyleOptions(t).find((option) => option.value === inventory.style)?.label ?? inventory.style;

  const openStylePreview = async () => {
    const picked = await openDialogWindow<string>({
      label: WINDOW_LABEL.stylePreview,
      title: t("inventory.stylePreviewTitle"),
      page: "style-preview",
      params: { value: inventory.style },
      width: 500,
      height: 400,
      anchor: WINDOW_LABEL.settings
    });
    if (!picked) return;
    patch({ style: picked });
  };

  return (
    <>
      <Row plain label={t("inventory.styleLabel")} description={t("inventory.styleDesc")}>
        <Button ariaLabel={t("aria.changeStyle")} onClick={() => void openStylePreview()}>
          {styleLabel}
        </Button>
      </Row>
      <Row plain label={t("hud.openAction")} description={t("hud.openActionDesc")}>
        <Select
          value={inventory.clickMode}
          options={clickModeOptions(t)}
          ariaLabel={t("aria.inventoryAction")}
          onChange={(clickMode) => patch({ clickMode })}
        />
      </Row>
      <Row plain label={t("inventory.show")} description={t("inventory.showDesc")}>
        <Toggle
          checked={inventory.visible}
          label={t("inventory.show")}
          onChange={(visible) => {
            // 窗口操作失败不影响配置写入，配置仍是唯一事实来源
            void setInventoryVisible(visible).catch(() => undefined);
          }}
        />
      </Row>
      <Row plain label={t("inventory.locked")} description={t("inventory.lockedDesc")}>
        <Toggle
          checked={inventory.locked}
          label={t("inventory.locked")}
          onChange={(locked) => patch({ locked })}
        />
      </Row>
      <Row plain label={t("inventory.remember")} description={t("inventory.rememberDesc")}>
        <Toggle
          checked={inventory.rememberPosition}
          label={t("inventory.remember")}
          onChange={(rememberPosition) => patch({ rememberPosition })}
        />
      </Row>
      <Row plain label={t("inventory.sharedData")} description={t("inventory.sharedDataDesc")}>
        <Toggle
          checked={inventory.sharedData}
          label={t("inventory.sharedData")}
          onChange={(sharedData) => patch({ sharedData })}
        />
      </Row>
      <Row plain label={t("inventory.hover")} description={t("inventory.hoverDesc")}>
        <Toggle
          checked={inventory.hoverEffect}
          label={t("inventory.hover")}
          onChange={(hoverEffect) => patch({ hoverEffect })}
        />
      </Row>
      <Row plain label={t("inventory.grayOverlay")} description={t("inventory.grayOverlayDesc")}>
        <Toggle
          checked={inventory.grayOverlay}
          label={t("inventory.grayOverlay")}
          onChange={(grayOverlay) => patch({ grayOverlay })}
        />
      </Row>
      {inventory.grayOverlay ? (
        <Row plain label={t("inventory.opacity")} description={t("inventory.opacityDesc")}>
          <div className="flex items-center gap-2">
            <NumberField
              value={inventory.grayOverlayOpacity}
              min={0}
              max={100}
              emptyValue={50}
              ariaLabel={t("aria.grayOpacity")}
              onChange={(grayOverlayOpacity) => patch({ grayOverlayOpacity })}
            />
            <span className="text-xs text-muted-foreground">{t("inventory.percentMax")}</span>
          </div>
        </Row>
      ) : null}
      <Row plain label={t("inventory.hideStatusBar")} description={t("inventory.hideStatusBarDesc")}>
        <Toggle
          checked={inventory.hideStatusBar}
          label={t("inventory.hideStatusBar")}
          onChange={(hideStatusBar) => patch({ hideStatusBar })}
        />
      </Row>
    </>
  );
}

function TooltipCardContent() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const inventory = config.inventory;
  const patch = (next: Partial<InventoryConfig>) => updateConfig({ inventory: next });

  return (
    <>
      <Row plain label={t("hud.fileNameColor")} description={t("hud.fileNameColorDesc")}>
        <FileNameColorPicker
          value={inventory.fileNameColor}
          label={t("aria.inventoryFileNameColor")}
          onChange={(fileNameColor) => patch({ fileNameColor })}
        />
      </Row>
      <Row plain label={t("inventory.tooltip")} description={t("inventory.tooltipDesc")}>
        <Toggle
          checked={inventory.showTooltip}
          label={t("inventory.tooltip")}
          onChange={(showTooltip) => patch({ showTooltip })}
        />
      </Row>
      <Row plain label={t("inventory.tooltipFileName")} description={t("inventory.tooltipFileNameDesc")}>
        <Toggle
          checked={inventory.tooltipShowFileName}
          label={t("inventory.tooltipFileName")}
          onChange={(tooltipShowFileName) => patch({ tooltipShowFileName })}
        />
      </Row>
      <Row plain label={t("inventory.tooltipOriginalName")} description={t("inventory.tooltipOriginalNameDesc")}>
        <Toggle
          checked={inventory.tooltipShowOriginalName}
          label={t("inventory.tooltipOriginalName")}
          onChange={(tooltipShowOriginalName) => patch({ tooltipShowOriginalName })}
        />
      </Row>
      <Row plain label={t("inventory.tooltipFilePath")} description={t("inventory.tooltipFilePathDesc")}>
        <Toggle
          checked={inventory.tooltipShowFilePath}
          label={t("inventory.tooltipFilePath")}
          onChange={(tooltipShowFilePath) => patch({ tooltipShowFilePath })}
        />
      </Row>
      <Row plain label={t("inventory.tooltipFileType")} description={t("inventory.tooltipFileTypeDesc")}>
        <Toggle
          checked={inventory.tooltipShowFileType}
          label={t("inventory.tooltipFileType")}
          onChange={(tooltipShowFileType) => patch({ tooltipShowFileType })}
        />
      </Row>
    </>
  );
}

function SoundRows({
  sound,
  volume,
  onChange,
  forceVolume = false
}: {
  sound: boolean;
  volume: number;
  onChange: (next: { sound?: boolean; volume?: number }) => void;
  forceVolume?: boolean;
}) {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  return (
    <>
      <Row plain label={t("inventory.sound")} description={t("inventory.soundDesc")}>
        <Toggle
          checked={sound}
          label={t("inventory.sound")}
          onChange={(value) => onChange({ sound: value })}
        />
      </Row>
      {sound || forceVolume ? (
        <Row plain label={t("inventory.soundVolume")} description={t("inventory.soundVolumeDesc")}>
          <div className="flex items-center gap-2">
            <NumberField
              value={volume}
              min={0}
              max={100}
              emptyValue={100}
              ariaLabel={t("aria.soundVolume")}
              onChange={(value) => onChange({ volume: value })}
            />
            <span className="text-xs text-muted-foreground">{t("inventory.percentMax")}</span>
          </div>
        </Row>
      ) : null}
    </>
  );
}

function EnchantmentTableCardContent() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const inventory = config.inventory;
  const patch = (next: Partial<InventoryConfig>) => updateConfig({ inventory: next });

  return (
    <>
      <Row plain label={t("inventory.bookshelfCount")} description={t("inventory.bookshelfCountDesc")}>
        <NumberField
          value={inventory.bookshelfCount}
          min={0}
          max={15}
          emptyValue={15}
          ariaLabel={t("aria.bookshelfCount")}
          onChange={(bookshelfCount) => patch({ bookshelfCount })}
        />
      </Row>
      <SoundRows
        sound={inventory.enchantSound}
        volume={inventory.enchantVolume}
        onChange={(next) =>
          patch({
            enchantSound: next.sound ?? inventory.enchantSound,
            enchantVolume: next.volume ?? inventory.enchantVolume
          })
        }
      />
    </>
  );
}

function AnvilCardContent() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const inventory = config.inventory;
  return (
    <>
      <SoundRows
        sound={inventory.anvilSound}
        volume={inventory.anvilVolume}
        forceVolume={inventory.anvilOpenSound}
        onChange={(next) =>
          updateConfig({
            inventory: {
              anvilSound: next.sound ?? inventory.anvilSound,
              anvilVolume: next.volume ?? inventory.anvilVolume
            }
          })
        }
      />
      <Row
        plain
        label={t("inventory.anvilOpenSound")}
        description={t("inventory.anvilOpenSoundDesc")}
      >
        <Toggle
          checked={inventory.anvilOpenSound}
          label={t("inventory.anvilOpenSound")}
          onChange={(anvilOpenSound) => updateConfig({ inventory: { anvilOpenSound } })}
        />
      </Row>
    </>
  );
}

function GrindstoneCardContent() {
  const config = useAppConfig();
  const inventory = config.inventory;
  return (
    <SoundRows
      sound={inventory.grindstoneSound}
      volume={inventory.grindstoneVolume}
      onChange={(next) =>
        updateConfig({
          inventory: {
            grindstoneSound: next.sound ?? inventory.grindstoneSound,
            grindstoneVolume: next.volume ?? inventory.grindstoneVolume
          }
        })
      }
    />
  );
}

export function InventorySection() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const inventory = config.inventory;
  const empty = <Note>{t("inventory.emptyCard")}</Note>;

  const restoreDefaults = async () => {
    if (!(await confirmRestoreDefaults(t))) return;
    updateConfig({ inventory: defaultConfig().inventory });
    toast.success(t("common.restoreDone"));
  };

  return (
    <>
      <SectionHead title={t("inventory.title")} />

      <SectionSubhead>{t("inventory.section")}</SectionSubhead>
      <CardBlock id="InventoryTitle" title={t("inventory.card")}>
        <InventoryCardContent />
      </CardBlock>
      <CardBlock id="TooltipTitle" title={t("inventory.tooltip")}>
        <TooltipCardContent />
      </CardBlock>

      <SectionSubhead>{t("inventory.sectionPlayerInventory")}</SectionSubhead>
      <CardBlock id="SurvivalInventoryTitle" title={t("inventory.cardSurvival")}>
        <Row plain label={t("inventory.showModel")} description={t("inventory.showModelDesc")}>
          <Toggle
            checked={inventory.showModel}
            label={t("inventory.showModel")}
            onChange={(showModel) => updateConfig({ inventory: { showModel } })}
          />
        </Row>
        <Row plain label={t("inventory.recipeBook")} description={t("inventory.recipeBookDesc")}>
          <Toggle
            checked={inventory.recipeBookSurvival}
            label={t("inventory.recipeBook")}
            onChange={(recipeBookSurvival) => updateConfig({ inventory: { recipeBookSurvival } })}
          />
        </Row>
      </CardBlock>
      <CardBlock id="CreativeInventoryTitle" title={t("inventory.cardCreative")}>
        {empty}
      </CardBlock>

      <SectionSubhead>{t("inventory.sectionContainer")}</SectionSubhead>
      <CardBlock id="ChestTitle" title={t("inventory.cardChest")}>
        {empty}
      </CardBlock>
      <CardBlock id="LargeChestTitle" title={t("inventory.cardLargeChest")}>
        {empty}
      </CardBlock>

      <SectionSubhead>{t("inventory.sectionFunctionalBlock")}</SectionSubhead>
      <CardBlock id="CraftingTableTitle" title={t("inventory.cardCraftingTable")}>
        <Row plain label={t("inventory.recipeBook")} description={t("inventory.recipeBookDesc")}>
          <Toggle
            checked={inventory.recipeBookCrafting}
            label={t("inventory.recipeBook")}
            onChange={(recipeBookCrafting) => updateConfig({ inventory: { recipeBookCrafting } })}
          />
        </Row>
      </CardBlock>
      <CardBlock id="EnchantmentTableTitle" title={t("inventory.cardEnchantingTable")}>
        <EnchantmentTableCardContent />
      </CardBlock>
      <CardBlock id="BeaconTitle" title={t("inventory.cardBeacon")}>
        {empty}
      </CardBlock>
      <CardBlock id="AnvilTitle" title={t("inventory.cardAnvil")}>
        <AnvilCardContent />
      </CardBlock>
      <CardBlock id="GrindstoneTitle" title={t("inventory.cardGrindstone")}>
        <GrindstoneCardContent />
      </CardBlock>
      <CardBlock id="CartographyTableTitle" title={t("inventory.cardCartographyTable")}>
        {empty}
      </CardBlock>
      <CardBlock id="StonecutterTitle" title={t("inventory.cardStonecutter")}>
        {empty}
      </CardBlock>
      <CardBlock id="LoomTitle" title={t("inventory.cardLoom")}>
        {empty}
      </CardBlock>
      <CardBlock id="SmithingTableTitle" title={t("inventory.cardSmithingTable")}>
        {empty}
      </CardBlock>

      <SectionSubhead>{t("inventory.sectionCreature")}</SectionSubhead>
      <CardBlock id="VillagerTitle" title={t("inventory.cardVillager")}>
        {empty}
      </CardBlock>
      <CardBlock id="HorseTitle" title={t("inventory.cardHorse")}>
        {empty}
      </CardBlock>
      <CardBlock id="DonkeyTitle" title={t("inventory.cardDonkey")}>
        {empty}
      </CardBlock>
      <CardBlock id="CamelTitle" title={t("inventory.cardCamel")}>
        {empty}
      </CardBlock>
      <CardBlock id="LlamaTitle" title={t("inventory.cardLlama")}>
        {empty}
      </CardBlock>
      <CardBlock id="NautilusTitle" title={t("inventory.cardNautilus")}>
        {empty}
      </CardBlock>

      <ActionBar>
        <Button onClick={() => void restoreDefaults()}>{t("common.restoreDefaults")}</Button>
      </ActionBar>
    </>
  );
}
