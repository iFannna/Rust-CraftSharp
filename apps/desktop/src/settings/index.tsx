import { useEffect, useRef, useState, type ComponentType } from "react";
import ReactDOM from "react-dom/client";
import { LogicalPosition, LogicalSize } from "@tauri-apps/api/dpi";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "sonner";
import { getConfig, updateConfig } from "@/config/appConfig";
import { clampToWorkArea } from "@/hud/shared/windowPlacement";
import { useAppConfig } from "@/config/useAppConfig";
import { ensureSettingsFonts } from "@/settings/fonts";
import { installLocalHotkeys } from "@/lib/localHotkeys";
import { setProductionGuardsDevMode } from "@/lib/productionGuards";
import { isTauri } from "@/lib/runtime";
import { tOf, type MessageKey } from "@/i18n";
import { setSettingsVisible } from "@/lib/windowControls";
import { ThemeRoot } from "@/ui/theme-root";
import { Toaster } from "@/ui/components/sonner";
import { WindowFrame } from "@/ui/window-frame";
import { BugIcon, CursorIcon, DashboardIcon, InfoIcon, KeyboardIcon, MonitorIcon, PackageIcon, PaletteIcon, SettingsIcon, UserIcon, type IconProps } from "@/ui/icons";
import { cn } from "@/ui/lib/utils";
import { AboutSection } from "@/settings/sections/aboutSection";
import { AppearanceSection } from "@/settings/sections/appearanceSection";
import { CursorSection } from "@/settings/sections/cursorSection";
import { DebugSection } from "@/settings/sections/debugSection";
import { HotkeysSection } from "@/settings/sections/hotkeysSection";
import { HudSection } from "@/settings/sections/hudSection";
import { InventorySection } from "@/settings/sections/inventorySection";
import { SkinSection } from "@/settings/sections/skinSection";
import { SystemSection } from "@/settings/sections/systemSection";
import { WallpaperSection } from "@/settings/sections/wallpaperSection";
import "@/ui/styles.css";

type SectionId =
  | "system"
  | "appearance"
  | "wallpaper"
  | "cursor"
  | "skin"
  | "hud"
  | "inventory"
  | "hotkeys"
  | "about"
  | "debug";

/** 需要占满内容区高度的页面，由自身负责滚动 */
const FULL_HEIGHT_SECTIONS = new Set<SectionId>(["wallpaper", "skin"]);

ensureSettingsFonts();
installLocalHotkeys();

interface NavItem {
  id: SectionId;
  labelKey: MessageKey;
  Icon: ComponentType<IconProps>;
  Section: ComponentType;
}

const NAV_ITEMS: NavItem[] = [
  { id: "system", labelKey: "nav.system", Icon: SettingsIcon, Section: SystemSection },
  { id: "appearance", labelKey: "nav.appearance", Icon: PaletteIcon, Section: AppearanceSection },
  { id: "wallpaper", labelKey: "nav.wallpaper", Icon: MonitorIcon, Section: WallpaperSection },
  { id: "cursor", labelKey: "nav.cursor", Icon: CursorIcon, Section: CursorSection },
  { id: "skin", labelKey: "nav.skin", Icon: UserIcon, Section: SkinSection },
  { id: "hud", labelKey: "nav.hud", Icon: DashboardIcon, Section: HudSection },
  { id: "inventory", labelKey: "nav.inventory", Icon: PackageIcon, Section: InventorySection },
  { id: "hotkeys", labelKey: "nav.hotkeys", Icon: KeyboardIcon, Section: HotkeysSection },
  { id: "about", labelKey: "nav.about", Icon: InfoIcon, Section: AboutSection },
  { id: "debug", labelKey: "nav.debug", Icon: BugIcon, Section: DebugSection }
];

function windowApi() {
  return isTauri() ? getCurrentWindow() : null;
}

/** 与 tauri.conf.json 中设置窗口的 minWidth / minHeight 保持一致 */
const MIN_WINDOW_SIZE = { width: 720, height: 480 };

/** 开发者模式会话标记，刷新页面保留、窗口隐藏或应用退出后失效 */
const DEV_MODE_KEY = "craftsharp.devMode";

/** 最小化时 Windows 会把窗口挪到 -32000 附近并报告标题栏大小的矩形 */
const OFFSCREEN_LIMIT = -30000;

function SettingsApp() {
  const config = useAppConfig();
  const t = tOf(config.system.language);

  // 全局 3D 动画帧率同步给原生窗口，HUD 页面未加载时也能生效
  useEffect(() => {
    if (!isTauri()) return;
    void invoke("animation_fps_apply", { fps: config.system.animationFps }).catch(() => undefined);
  }, [config.system.animationFps]);
  const [active, setActive] = useState<SectionId>(() => {
    const system = getConfig().system;
    const saved = system.lastSection as SectionId;
    if (system.rememberNavSelection && NAV_ITEMS.some((item) => item.id === saved)) return saved;
    return "system";
  });
  /**
   * 调试入口默认隐藏，连点 7 次「关于」后出现；
   * 刷新页面保持解锁，窗口隐藏后重新上锁
   */
  const [devUnlocked, setDevUnlocked] = useState(() => sessionStorage.getItem(DEV_MODE_KEY) === "1");
  const devClicks = useRef(0);
  const navItems = devUnlocked ? NAV_ITEMS : NAV_ITEMS.filter((item) => item.id !== "debug");
  const maximizedRef = useRef(false);
  /** 启动恢复完成前不接受最大化状态变化，避免初始的未最大化把记忆覆盖掉 */
  const maximizedPersistReady = useRef(false);
  const ActiveSection = navItems.find((item) => item.id === active)?.Section ?? SystemSection;

  useEffect(() => {
    if (!devUnlocked && active === "debug") setActive("system");
  }, [devUnlocked, active]);

  // 开发者模式同步到 WebView 和打包期的快捷键拦截：解锁后放开，上锁后收回
  useEffect(() => {
    if (devUnlocked) sessionStorage.setItem(DEV_MODE_KEY, "1");
    else sessionStorage.removeItem(DEV_MODE_KEY);
    setProductionGuardsDevMode(devUnlocked);
    void invoke("set_dev_mode", { enabled: devUnlocked }).catch(() => undefined);
  }, [devUnlocked]);

  // 开发者模式下由页面自己处理刷新与开发者工具，不依赖 WebView2 的浏览器快捷键
  useEffect(() => {
    if (!devUnlocked) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      const devtools =
        event.key === "F12" || (event.ctrlKey && event.shiftKey && (key === "i" || key === "j" || key === "c"));
      if (devtools) {
        event.preventDefault();
        void invoke("open_devtools").catch(() => undefined);
        return;
      }
      if (event.key === "F5" || (event.ctrlKey && !event.shiftKey && key === "r")) {
        event.preventDefault();
        location.reload();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [devUnlocked]);

  // 窗口隐藏时重新上锁；弹出的子窗口只让窗口失焦，不影响解锁状态
  useEffect(() => {
    const current = windowApi();
    if (!current) return;
    let timer = 0;
    const dispose = current.onFocusChanged(({ payload: focused }) => {
      if (focused) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        void current
          .isVisible()
          .then((visible) => {
            if (visible) return;
            devClicks.current = 0;
            setDevUnlocked(false);
          })
          .catch(() => undefined);
      }, 200);
    });
    return () => {
      window.clearTimeout(timer);
      void dispose.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, []);

  const syncMaximized = (value: boolean) => {
    maximizedRef.current = value;
    if (!maximizedPersistReady.current) return;
    const system = getConfig().system;
    // 最大化状态单独记忆，跟随「记住窗口大小」开关
    if (!system.rememberWindowSize || system.windowMaximized === value) return;
    if (value) {
      updateConfig({ system: { windowMaximized: true } });
      return;
    }
    // 最小化时 isMaximized 会变成 false，这个变化不代表用户取消了最大化
    const current = windowApi();
    if (!current) return;
    void current
      .isMinimized()
      .then((minimized) => {
        if (!minimized && getConfig().system.windowMaximized) {
          updateConfig({ system: { windowMaximized: false } });
        }
      })
      .catch(() => undefined);
  };

  useEffect(() => {
    const title = t("window.title");
    document.title = title;
    void windowApi()?.setTitle(title).catch(() => undefined);
  }, [config.system.language, t]);

  const selectSection = (id: SectionId) => {
    if (id === "about" && !devUnlocked) {
      devClicks.current += 1;
      if (devClicks.current >= 7) {
        devClicks.current = 0;
        setDevUnlocked(true);
        toast.success(t("nav.devModeOn"));
      }
    }
    setActive(id);
    if (getConfig().system.rememberNavSelection) {
      updateConfig({ system: { lastSection: id } });
    }
  };

  // 记忆设置窗口的位置、大小与选中页，恢复时夹回当前工作区
  useEffect(() => {
    const current = windowApi();
    if (!current) return;

    let factor = window.devicePixelRatio || 1;
    let moveTimer = 0;
    let sizeTimer = 0;
    let pendingPosition: { x: number; y: number } | null = null;
    let pendingSize: { width: number; height: number } | null = null;
    const disposers: Array<() => void> = [];

    const flushPosition = () => {
      if (!pendingPosition) return;
      const position = pendingPosition;
      pendingPosition = null;
      if (!getConfig().system.rememberWindowPosition) return;
      // maximizedRef 可能落后于事件，落盘前再向窗口确认一次
      void current.isMaximized().then((maximized) => {
        if (!maximized) updateConfig({ system: { windowPosition: position } });
      }).catch(() => undefined);
    };

    const flushSize = () => {
      if (!pendingSize) return;
      const size = pendingSize;
      pendingSize = null;
      if (!getConfig().system.rememberWindowSize) return;
      // 最大化尺寸不能写进还原尺寸，落盘前再向窗口确认一次
      void current.isMaximized().then((maximized) => {
        if (!maximized) updateConfig({ system: { windowSize: size } });
      }).catch(() => undefined);
    };

    void (async () => {
      const system = getConfig().system;
      // 旧版本可能把最小化矩形存成了尺寸，恢复时先夹到最小尺寸
      const savedSize = system.windowSize;
      const restoredSize = savedSize
        ? {
            width: Math.max(MIN_WINDOW_SIZE.width, Math.round(savedSize.width)),
            height: Math.max(MIN_WINDOW_SIZE.height, Math.round(savedSize.height))
          }
        : null;
      if (system.rememberWindowSize && restoredSize) {
        await current.setSize(new LogicalSize(restoredSize.width, restoredSize.height)).catch(() => undefined);
      }
      if (system.rememberWindowPosition && system.windowPosition) {
        const size = restoredSize ?? { width: 1080, height: 720 };
        const target = clampToWorkArea(system.windowPosition, size.width, size.height);
        if (target) {
          await current.setPosition(new LogicalPosition(target.x, target.y)).catch(() => undefined);
        }
      }
      factor = await current.scaleFactor().catch(() => factor);

      if (!system.rememberWindowSize || !system.windowMaximized) {
        maximizedPersistReady.current = true;
        return;
      }

      let maximizing = false;
      const applyMaximized = async () => {
        if (maximizing) return;
        maximizing = true;
        await current.maximize().catch(() => undefined);
        // 最大化落地后再放开状态记忆，挡住启动初期那次「未最大化」回写
        maximizedPersistReady.current = true;
      };

      // 尺寸和位置恢复完成后再还原最大化，保证最大化落在上次的显示器上
      if (await current.isVisible().catch(() => false)) {
        await applyMaximized();
        return;
      }
      // 隐藏窗口上最大化只改窗口样式、不会真正铺开，等首次显示聚焦后再执行
      disposers.push(
        await current.onFocusChanged(({ payload: focused }) => {
          if (!focused || maximizedPersistReady.current) return;
          void applyMaximized();
        })
      );
      // 注册监听前若窗口已经显示并聚焦，补一次执行
      if (await current.isVisible().catch(() => false)) {
        await applyMaximized();
      }
    })();

    const onMoved = ({ payload }: { payload: { x: number; y: number } }) => {
      if (!getConfig().system.rememberWindowPosition || maximizedRef.current) return;
      // 最小化时窗口被系统挪到屏幕外，这个坐标不是用户摆放的位置
      if (payload.x <= OFFSCREEN_LIMIT || payload.y <= OFFSCREEN_LIMIT) return;
      pendingPosition = { x: Math.round(payload.x / factor), y: Math.round(payload.y / factor) };
      window.clearTimeout(moveTimer);
      moveTimer = window.setTimeout(flushPosition, 300);
    };

    const onResized = ({ payload }: { payload: { width: number; height: number } }) => {
      if (!getConfig().system.rememberWindowSize || maximizedRef.current) return;
      const size = {
        width: Math.round(payload.width / factor),
        height: Math.round(payload.height / factor)
      };
      // 最小化时系统报告的是标题栏大小的矩形，小于最小尺寸的事件直接丢弃
      if (size.width < MIN_WINDOW_SIZE.width || size.height < MIN_WINDOW_SIZE.height) return;
      pendingSize = size;
      window.clearTimeout(sizeTimer);
      sizeTimer = window.setTimeout(flushSize, 300);
    };

    void current.onMoved(onMoved).then((dispose) => disposers.push(dispose)).catch(() => undefined);
    void current.onResized(onResized).then((dispose) => disposers.push(dispose)).catch(() => undefined);
    void current.onScaleChanged(({ payload }) => {
      factor = payload.scaleFactor;
    }).then((dispose) => disposers.push(dispose)).catch(() => undefined);

    return () => {
      window.clearTimeout(moveTimer);
      window.clearTimeout(sizeTimer);
      for (const dispose of disposers) dispose();
    };
  }, []);

  const close = () => {
    devClicks.current = 0;
    setDevUnlocked(false);
    void setSettingsVisible(false);
  };

  return (
    <ThemeRoot>
      <WindowFrame
        title=""
        resizable
        onMaximizedChange={syncMaximized}
        onClose={close}
      >
        <div className="flex min-h-0 flex-1">
          <nav className="flex w-56 flex-none flex-col p-2" aria-label={t("window.sections")}>
            <div className="flex flex-col gap-1">
              {navItems.map(({ id, labelKey, Icon }) => (
                <button
                  key={id}
                  type="button"
                  className={cn(
                    "flex h-10 items-center gap-3 rounded-md px-3 text-sm transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
                    id === active
                      ? "bg-secondary font-medium text-secondary-foreground"
                      : "text-muted-foreground hover:bg-accent hover:text-accent-foreground"
                  )}
                  aria-current={id === active ? "page" : undefined}
                  onClick={() => selectSection(id)}
                >
                  <Icon className="h-[18px] w-[18px]" strokeWidth={1.75} />
                  {t(labelKey)}
                </button>
              ))}
            </div>
            <div className="mt-auto px-3 py-3 text-xs text-muted-foreground">v26.12.3 Craft#</div>
          </nav>

          {/* key 让切换分区时内容区回到顶部 */}
          <main className="ui-scroll-auto settings-main min-w-0 flex-1 overflow-y-auto" key={active}>
            <div
              className={cn(
                "settings-content mx-auto max-w-[1120px] pb-10",
                FULL_HEIGHT_SECTIONS.has(active) && "flex h-full min-h-0 flex-col pb-6"
              )}
            >
              <ActiveSection />
            </div>
          </main>
        </div>
      </WindowFrame>
      <Toaster />
    </ThemeRoot>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(<SettingsApp />);
