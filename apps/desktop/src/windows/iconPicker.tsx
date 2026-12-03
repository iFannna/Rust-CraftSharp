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
import { APP_ICON_GROUPS, type AppIconCategory, type AppIconEntry } from "@/settings/appIconCatalog";
import { ThemeRoot } from "@/ui/theme-root";
import { WindowFrame } from "@/ui/window-frame";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/ui/components/tooltip";
import { ChevronDownIcon } from "@/ui/icons";
import { cn } from "@/ui/lib/utils";
import "@/ui/styles.css";

const params = new URLSearchParams(location.search);

const DEFAULT_ACTIVE = (() => {
  const group = APP_ICON_GROUPS[0];
  const category = group.categories[0];
  const child = category.children?.[0];
  return child ? `${group.id}:${category.id}:${child.id}` : `${group.id}:${category.id}`;
})();

const ICON_BUTTON =
  "grid h-20 w-20 flex-none place-items-center overflow-hidden rounded-sm bg-secondary/60 transition-colors hover:bg-accent";
const ICON_SELECTED = "bg-accent ring-1 ring-inset ring-ring";

function displayName(file: string): string {
  return file.replace(/\.[^.]+$/, "");
}

function findActive(active: string): AppIconCategory | null {
  for (const group of APP_ICON_GROUPS) {
    for (const category of group.categories) {
      if (active === `${group.id}:${category.id}`) return category;
      for (const child of category.children ?? []) {
        if (active === `${group.id}:${category.id}:${child.id}`) return child;
      }
    }
  }
  return null;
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
  const [active, setActive] = useState(DEFAULT_ACTIVE);
  const [expanded, setExpanded] = useState<Record<string, boolean>>(() => ({
    block: true,
    item: true,
    "block:2d": true,
    "block:3d": true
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

  const category = findActive(active) ?? APP_ICON_GROUPS[0].categories[0];

  const toggle = (key: string, fallback: boolean) =>
    setExpanded((current) => ({ ...current, [key]: !(current[key] ?? fallback) }));

  const leaf = (key: string, entry: AppIconCategory, indent: boolean) => (
    <button
      key={key}
      type="button"
      className={cn(
        "flex h-8 items-center rounded px-2 text-left text-sm transition-colors hover:bg-accent",
        indent ? "ml-8 w-[calc(100%-2rem)]" : "ml-4 w-[calc(100%-1rem)]",
        key === active && "bg-secondary text-secondary-foreground"
      )}
      aria-current={key === active ? "true" : undefined}
      onClick={() => setActive(key)}
    >
      {t(entry.labelKey)}
    </button>
  );

  return (
    <ThemeRoot>
      <WindowFrame title={t("iconPicker.title")} resizable onClose={() => finish(null)}>
        <div className="flex min-h-0 flex-1">
          <nav
            className="ui-scroll-auto flex w-[180px] flex-none flex-col gap-1 overflow-y-auto border-r p-2"
            aria-label={t("iconPicker.title")}
          >
            {APP_ICON_GROUPS.map((group) => {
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
                    ? group.categories.map((entry) => {
                        const key = `${group.id}:${entry.id}`;
                        if (!entry.children?.length) return leaf(key, entry, false);
                        const subOpen = expanded[key] ?? true;
                        return (
                          <div key={key} className="flex flex-col gap-1">
                            <button
                              type="button"
                              className="ml-4 flex h-8 w-[calc(100%-1rem)] items-center gap-1 rounded px-2 text-left text-sm transition-colors hover:bg-accent"
                              aria-expanded={subOpen}
                              onClick={() => toggle(key, true)}
                            >
                              <ChevronDownIcon
                                size={16}
                                className={cn(
                                  "flex-none text-muted-foreground transition-transform",
                                  !subOpen && "-rotate-90"
                                )}
                              />
                              <span>{t(entry.labelKey)}</span>
                            </button>
                            {subOpen
                              ? entry.children.map((child) =>
                                  leaf(`${key}:${child.id}`, child, true)
                                )
                              : null}
                          </div>
                        );
                      })
                    : null}
                </div>
              );
            })}
          </nav>

          <div className="ui-scroll flex-1 overflow-y-auto p-4">
            <div
              key={active}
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
