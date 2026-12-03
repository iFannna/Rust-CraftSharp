import { useEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { getConfig } from "@/config/appConfig";
import { emitDialogResult } from "@/lib/dialogWindow";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { useRevealWindow } from "@/lib/windowReveal";
import { applyWindowTitle } from "@/lib/windowTitle";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { tOf } from "@/i18n";
import { appIconUrl } from "@/settings/appIcons";
import {
  appIconGroups,
  type AppIconCategory,
  type AppIconEntry,
  type AppIconGroup,
  type AppIconMode
} from "@/settings/appIconCatalog";
import { ThemeRoot } from "@/ui/theme-root";
import { WindowFrame } from "@/ui/window-frame";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/ui/components/tooltip";
import { ChevronDownIcon } from "@/ui/icons";
import { cn } from "@/ui/lib/utils";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);

const INITIAL_MODE: AppIconMode = (params.get("value") ?? "").startsWith("block3d/") ? "3d" : "2d";

const ICON_BUTTON =
  "grid h-20 w-20 flex-none place-items-center overflow-hidden rounded-sm bg-secondary/60 transition-colors hover:bg-accent";
const ICON_SELECTED = "bg-accent ring-1 ring-inset ring-ring";

function displayName(file: string): string {
  return file.replace(/\.[^.]+$/, "");
}

function findCategory(groups: AppIconGroup[], active: string): AppIconCategory | null {
  for (const group of groups) {
    for (const category of group.categories) {
      if (active === `${group.id}:${category.id}`) return category;
    }
  }
  return null;
}

function firstCategoryKey(groups: AppIconGroup[]): string {
  const group = groups[0];
  return `${group.id}:${group.categories[0].id}`;
}

function LazyIcon({ entry, selected }: { entry: AppIconEntry; selected: boolean }) {
  const [src, setSrc] = useState("");
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let alive = true;
    setSrc("");
    setFailed(false);
    void import("@/entity3d/blockIcon")
      .then(({ blockIconDataUrl }) => blockIconDataUrl(entry.model ?? "", 128))
      .then((url) => {
        if (alive) setSrc(url);
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
    };
  }, [entry.model]);

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          className={cn(ICON_BUTTON, selected && ICON_SELECTED)}
          aria-label={entry.file}
          onClick={() => emitDialogResult(WINDOW_LABEL.iconPicker, entry.id)}
        >
          {src ? (
            <img
              src={src}
              alt=""
              draggable={false}
              className="h-full w-full object-contain"
            />
          ) : (
            <span className="text-xs text-muted-foreground">{failed ? "?" : ""}</span>
          )}
        </button>
      </TooltipTrigger>
      <TooltipContent>{displayName(entry.file)}</TooltipContent>
    </Tooltip>
  );
}

function LazyTile({ entry, selected }: { entry: AppIconEntry; selected: boolean }) {
  const holder = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const node = holder.current;
    if (!node || visible) return;
    if (typeof IntersectionObserver === "undefined") {
      setVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      (items) => {
        if (items.some((item) => item.isIntersecting)) {
          observer.disconnect();
          setVisible(true);
        }
      },
      { root: node.closest(".ui-scroll"), rootMargin: "160px" }
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [visible]);

  return (
    <div ref={holder} className="h-20 w-20">
      {visible ? <LazyIcon entry={entry} selected={selected} /> : null}
    </div>
  );
}

function IconPicker() {
  useRevealWindow();
  const t = tOf(getConfig().system.language);
  const value = params.get("value") ?? "";
  const [mode, setMode] = useState<AppIconMode>(INITIAL_MODE);
  const [active, setActive] = useState(() => firstCategoryKey(appIconGroups(INITIAL_MODE)));
  const [expanded, setExpanded] = useState<Record<string, boolean>>(() => ({
    block: true,
    item: true
  }));

  const finish = (icon: string | null) => emitDialogResult(WINDOW_LABEL.iconPicker, icon);

  useEffect(() => {
    applyWindowTitle(t("iconPicker.title"));
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      finish(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const groups = appIconGroups(mode);
  const category = findCategory(groups, active) ?? groups[0].categories[0];
  const itemSelected = active.startsWith("item:");

  const selectMode = (next: AppIconMode) => {
    if (next === mode) return;
    setMode(next);
  };

  const toggle = (key: string, fallback: boolean) =>
    setExpanded((current) => ({ ...current, [key]: !(current[key] ?? fallback) }));

  const leaf = (key: string, entry: AppIconCategory) => (
    <button
      key={key}
      type="button"
      className={cn(
        "ml-4 flex h-8 w-[calc(100%-1rem)] items-center rounded px-2 text-left text-sm transition-colors hover:bg-accent",
        key === active && "bg-secondary text-secondary-foreground"
      )}
      aria-current={key === active ? "true" : undefined}
      onClick={() => {
        setActive(key);
        if (key.startsWith("item:")) setMode("2d");
      }}
    >
      {t(entry.labelKey)}
    </button>
  );

  return (
    <ThemeRoot>
      <WindowFrame title="" resizable onClose={() => finish(null)}>
        <div className="flex flex-none items-center justify-center pb-3 pt-1">
          <div
            role="tablist"
            aria-label={t("iconPicker.title")}
            className="inline-flex items-center gap-1 rounded-md bg-secondary/60 p-1"
          >
            {(["2d", "3d"] as const).map((item) => {
              const disabled = item === "3d" && itemSelected;
              return (
                <button
                  key={item}
                  type="button"
                  role="tab"
                  aria-selected={mode === item}
                  disabled={disabled}
                  className={cn(
                    "h-7 rounded px-4 text-sm transition-colors",
                    mode === item
                      ? "bg-background text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground",
                    disabled && "cursor-not-allowed opacity-50 hover:text-muted-foreground"
                  )}
                  onClick={() => selectMode(item)}
                >
                  {t(item === "2d" ? "iconPicker.block2d" : "iconPicker.block3d")}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex min-h-0 flex-1">
          <nav
            className="ui-scroll-auto flex w-[180px] flex-none flex-col gap-1 overflow-y-auto border-r p-2"
            aria-label={t("iconPicker.title")}
          >
            {groups.map((group) => {
              const open = expanded[group.id] ?? true;
              return (
                <div key={group.id} className="flex flex-col gap-1">
                  <button
                    type="button"
                    className="flex h-8 w-full items-center gap-1 rounded px-1 text-left text-sm transition-colors hover:bg-accent"
                    aria-expanded={open}
                    onClick={() => toggle(group.id, true)}
                  >
                    <ChevronDownIcon
                      size={16}
                      className={cn(
                        "flex-none text-muted-foreground transition-transform",
                        !open && "-rotate-90"
                      )}
                    />
                    <span>{t(group.labelKey)}</span>
                  </button>
                  {open
                    ? group.categories.map((entry) => leaf(`${group.id}:${entry.id}`, entry))
                    : null}
                </div>
              );
            })}
          </nav>

          <div className="ui-scroll flex-1 overflow-y-auto p-4">
            <div
              key={`${mode}:${active}`}
              className="grid content-start justify-center gap-2 [grid-template-columns:repeat(auto-fill,80px)]"
            >
              {category.entries.map((entry) =>
                entry.model ? (
                  <LazyTile key={entry.id} entry={entry} selected={entry.id === value} />
                ) : (
                  <Tooltip key={entry.id}>
                    <TooltipTrigger asChild>
                      <button
                        type="button"
                        className={cn(ICON_BUTTON, entry.id === value && ICON_SELECTED)}
                        aria-label={entry.file}
                        onClick={() => finish(entry.id)}
                      >
                        <img
                          src={appIconUrl(entry.id)}
                          alt=""
                          loading="lazy"
                          decoding="async"
                          draggable={false}
                          className="h-full w-full object-cover object-top [image-rendering:pixelated]"
                        />
                      </button>
                    </TooltipTrigger>
                    <TooltipContent>{displayName(entry.file)}</TooltipContent>
                  </Tooltip>
                )
              )}
            </div>
          </div>
        </div>
      </WindowFrame>
    </ThemeRoot>
  );
}

installLocalHotkeys({ local: false });
ReactDOM.createRoot(document.getElementById("root")!).render(<IconPicker />);
