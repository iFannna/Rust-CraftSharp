/** 光标制作器：方案管理、舞台预览与参数面板 */

import { useCallback, useEffect, useRef, useState, type ChangeEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf, type MessageKey } from "@/i18n";
import { openDialogWindow } from "@/lib/dialogWindow";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import { Button, TextField } from "@/settings/components/controls";
import {
  CURSOR_ROLES,
  defaultDesign,
  exportCustomPack,
  loadCustomPack,
  readCursorDefaults,
  renderDesign,
  saveCustomPack,
  sourceImageData,
  textureBase64,
  type CursorDesign,
  type CursorFrame,
  type RenderResult
} from "@/settings/cursor/api";
import { CursorPreview } from "@/settings/cursor/preview";
import { CursorInspector } from "@/settings/cursor/maker/inspector";
import { CursorStage } from "@/settings/cursor/maker/stage";
import { WindowFrame } from "@/ui/window-frame";
import { cn } from "@/ui/lib/utils";

const BACKGROUNDS = ["checker", "dark", "light"] as const;
type Background = (typeof BACKGROUNDS)[number];

const MAX_IMAGE_BYTES = 450 * 1024;

interface CursorMakerEditorProps {
  initialId: string | null;
  onClose: () => void;
}

export function CursorMakerEditor({ initialId, onClose }: CursorMakerEditorProps) {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const [name, setName] = useState("");
  const [roles, setRoles] = useState<Record<string, CursorDesign>>({});
  const [activeRole, setActiveRole] = useState<string>(CURSOR_ROLES[0]);
  const [packId, setPackId] = useState<string | null>(initialId);
  const [loading, setLoading] = useState(initialId !== null);
  const [saving, setSaving] = useState(false);
  const [play, setPlay] = useState(true);
  const [grid, setGrid] = useState(true);
  const [background, setBackground] = useState<Background>("checker");
  const [rendered, setRendered] = useState<RenderResult | null>(null);
  const [renderedFor, setRenderedFor] = useState<CursorDesign | null>(null);
  const [renderError, setRenderError] = useState<string | null>(null);
  const [previewSize, setPreviewSize] = useState(128);
  const [selected, setSelected] = useState(false);
  const [defaults, setDefaults] = useState<Record<string, CursorFrame[]>>({});
  const history = useRef<Record<string, CursorDesign>[]>([]);
  const future = useRef<Record<string, CursorDesign>[]>([]);
  const [dirty, setDirty] = useState(false);
  const pendingTip = useRef(false);
  const renderToken = useRef(0);
  const uploadInput = useRef<HTMLInputElement>(null);

  const roleLabel = (role: string) => t(`cursor.role.${role}` as MessageKey);
  const design = roles[activeRole] ?? null;

  useEffect(() => {
    setSelected(false);
    setRendered(null);
    setRenderedFor(null);
  }, [activeRole]);

  useEffect(() => {
    let cancelled = false;
    readCursorDefaults()
      .then((next) => {
        if (!cancelled) setDefaults(next);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!initialId) return;
    let cancelled = false;
    loadCustomPack(initialId)
      .then((pack) => {
        if (cancelled || !pack) return;
        setPackId(pack.id);
        setName(pack.name);
        setRoles(pack.roles);
        if (!pack.roles["arrow"]) {
          const first = Object.keys(pack.roles)[0];
          if (first) setActiveRole(first);
        }
        setDirty(false);
      })
      .catch((reason: unknown) => {
        if (!cancelled) toast.error(t("cursorMaker.loadFailed"), { description: String(reason) });
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!design) {
      setRendered(null);
      setRenderedFor(null);
      setRenderError(null);
      return;
    }
    if (design.source.kind === "texture" && !design.source.path) {
      setRendered(null);
      setRenderedFor(null);
      return;
    }
    const token = ++renderToken.current;
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const source = await sourceImageData(design.source);
          const result = await renderDesign(design, source, previewSize);
          if (renderToken.current !== token) return;
          setRendered(result);
          setRenderedFor(design);
          setRenderError(null);
          if (pendingTip.current && result.tip) {
            pendingTip.current = false;
            const [hotspotX, hotspotY] = result.tip;
            setRoles((current) => {
              const existing = current[activeRole];
              return existing ? { ...current, [activeRole]: { ...existing, hotspotX, hotspotY } } : current;
            });
          }
        } catch (reason) {
          if (renderToken.current !== token) return;
          setRendered(null);
          setRenderedFor(null);
          setRenderError(String(reason));
        }
      })();
    }, 70);
    return () => window.clearTimeout(timer);
  }, [design, activeRole, previewSize]);

  const pushHistory = () => {
    history.current.push(structuredClone(roles));
    if (history.current.length > 20) history.current.shift();
    future.current = [];
  };

  const patchDesign = useCallback(
    (patch: Partial<CursorDesign>, record = true) => {
      if (!roles[activeRole]) return;
      if (record) pushHistory();
      setDirty(true);
      setRoles((current) => {
        const existing = current[activeRole];
        if (!existing) return current;
        return { ...current, [activeRole]: { ...existing, ...patch } };
      });
    },
    [roles, activeRole]
  );

  const chooseIcon = async () => {
    const role = activeRole;
    const current = roles[role]?.source;
    const picked = await openDialogWindow<string>({
      label: WINDOW_LABEL.iconPicker,
      title: t("iconPicker.title"),
      page: "icon-picker",
      params: { value: current?.kind === "texture" ? current.path : "" },
      width: 700,
      height: 500,
      minWidth: 500,
      minHeight: 400,
      mode: "display",
      anchor: WINDOW_LABEL.cursorMaker
    });
    if (!picked) return;
    pushHistory();
    setDirty(true);
    if (!roles[role]) pendingTip.current = true;
    setRoles((currentRoles) => ({
      ...currentRoles,
      [role]: {
        ...(currentRoles[role] ?? defaultDesign()),
        source: { kind: "texture", path: picked }
      }
    }));
  };

  const onUploadPicked = (event: ChangeEvent<HTMLInputElement>) => {
    const role = activeRole;
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    if (file.type !== "image/png") {
      toast.error(t("cursorMaker.imageNotPng"));
      return;
    }
    if (file.size > MAX_IMAGE_BYTES) {
      toast.error(t("cursorMaker.imageTooLarge"));
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const data = String(reader.result ?? "");
      if (!data.startsWith("data:image/png;base64,")) {
        toast.error(t("cursorMaker.imageNotPng"));
        return;
      }
      pushHistory();
      setDirty(true);
      if (!roles[role]) pendingTip.current = true;
      setRoles((currentRoles) => ({
        ...currentRoles,
        [role]: {
          ...(currentRoles[role] ?? defaultDesign()),
          source: { kind: "image", data }
        }
      }));
    };
    reader.onerror = () => toast.error(t("cursorMaker.loadFailed"));
    reader.readAsDataURL(file);
  };

  const undo = () => {
    const previous = history.current.pop();
    if (!previous) return;
    future.current.push(structuredClone(roles));
    setDirty(true);
    setRoles(previous);
  };

  const redo = () => {
    const next = future.current.pop();
    if (!next) return;
    history.current.push(structuredClone(roles));
    setDirty(true);
    setRoles(next);
  };

  const copyToAll = () => {
    const current = roles[activeRole];
    if (!current) return;
    pushHistory();
    setDirty(true);
    const copy = structuredClone(current);
    setRoles(Object.fromEntries(CURSOR_ROLES.map((role) => [role, structuredClone(copy)])));
  };

  const clearRole = () => {
    if (!roles[activeRole]) return;
    pushHistory();
    setDirty(true);
    setRoles((current) => {
      const next = { ...current };
      delete next[activeRole];
      return next;
    });
  };

  const save = async (): Promise<string | null> => {
    const trimmed = name.trim().slice(0, 40);
    if (!trimmed) {
      toast.error(t("cursorMaker.needName"));
      return null;
    }
    if (Object.keys(roles).length === 0) {
      toast.error(t("cursorMaker.needRoles"));
      return null;
    }
    setSaving(true);
    try {
      const sources: Record<string, string> = {};
      for (const item of Object.values(roles)) {
        if (item.source.kind === "texture" && item.source.path && !sources[item.source.path]) {
          sources[item.source.path] = await textureBase64(item.source.path);
        }
      }
      const id = await saveCustomPack({ id: packId, name: trimmed, roles, sources });
      setPackId(id);
      setName(trimmed);
      setDirty(false);
      toast.success(t("cursorMaker.saved"));
      return id;
    } catch (reason) {
      toast.error(t("cursorMaker.saveFailed"), { description: String(reason) });
      return null;
    } finally {
      setSaving(false);
    }
  };

  const exportPack = async () => {
    let id = packId;
    if (dirty || !id) {
      id = await save();
      if (!id) return;
    }
    try {
      const path = await exportCustomPack(id);
      await invoke("reveal_path", { path }).catch(() => undefined);
      toast.success(t("cursorMaker.exported"));
    } catch (reason) {
      toast.error(t("cursorMaker.exportFailed"), { description: String(reason) });
    }
  };

  const requestClose = async () => {
    if (!dirty) {
      onClose();
      return;
    }
    const confirmed = await openDialogWindow<boolean>({
      label: WINDOW_LABEL.confirm,
      title: t("cursorMaker.dirtyConfirmTitle"),
      page: "confirm",
      params: { kind: "confirm", text: t("cursorMaker.dirtyConfirmText") },
      width: 440,
      height: 210,
      anchor: WINDOW_LABEL.cursorMaker
    });
    if (confirmed === true) onClose();
  };

  const cycleBackground = () => {
    setBackground(BACKGROUNDS[(BACKGROUNDS.indexOf(background) + 1) % BACKGROUNDS.length]);
  };

  const backgroundLabel =
    background === "checker"
      ? t("cursorMaker.bgChecker")
      : background === "dark"
        ? t("cursorMaker.bgDark")
        : t("cursorMaker.bgLight");

  if (loading) {
    return (
      <WindowFrame title={t("cursorMaker.title")} resizable onClose={() => void requestClose()}>
        <div className="grid flex-1 place-items-center text-sm text-muted-foreground">{t("cursorMaker.loading")}</div>
      </WindowFrame>
    );
  }

  return (
    <WindowFrame title={t("cursorMaker.title")} resizable onClose={() => void requestClose()}>
      <div className="flex min-h-0 flex-1">
      <aside className="flex w-[212px] flex-none flex-col border-r">
        <div className="p-3">
          <TextField
            value={name}
            onChange={(value) => {
              setName(value);
              setDirty(true);
            }}
            ariaLabel={t("cursorMaker.name")}
            placeholder={t("cursorMaker.namePlaceholder")}
            className="w-full"
          />
        </div>
        <div className="ui-scroll min-h-0 flex-1 overflow-y-auto px-2 pb-3">
          {CURSOR_ROLES.map((role) => {
            const item = roles[role];
            return (
              <button
                key={role}
                type="button"
                className={cn(
                  "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors hover:bg-accent",
                  activeRole === role && "bg-accent text-accent-foreground"
                )}
                onClick={() => setActiveRole(role)}
              >
                <span className="grid h-6 w-6 flex-none place-items-center">
                  {item ? (
                    <img
                      src={item.source.kind === "image" ? item.source.data : `/textures/${item.source.path}`}
                      alt=""
                      draggable={false}
                      className={`h-5 w-5 [image-rendering:pixelated] ${
                        item.source.kind === "texture" ? "object-cover object-left-top" : "object-contain"
                      }`}
                    />
                  ) : (
                    <CursorPreview frames={defaults[role] ?? []} size={20} />
                  )}
                </span>
                <span className="min-w-0 flex-1 truncate">{roleLabel(role)}</span>
                {item ? (
                  <span className="h-1.5 w-1.5 flex-none rounded-full bg-primary" />
                ) : (
                  <span className="flex-none text-[10px] text-muted-foreground">{t("cursorMaker.unset")}</span>
                )}
              </button>
            );
          })}
        </div>
      </aside>

      <section className="flex min-w-0 flex-1 flex-col">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2">
          <div className="text-sm font-medium">{roleLabel(activeRole)}</div>
          <div className="flex items-center gap-2">
            <Button onClick={cycleBackground}>{backgroundLabel}</Button>
            <Button onClick={() => setGrid((value) => !value)}>{t("cursorMaker.grid")}</Button>
            <Button onClick={() => setPlay((value) => !value)}>
              {play ? t("cursorMaker.pause") : t("cursorMaker.play")}
            </Button>
          </div>
        </div>
        <div className="flex min-h-0 flex-1 items-center justify-center overflow-hidden p-4">
          <CursorStage
            roleKey={activeRole}
            onPreviewSize={setPreviewSize}
            design={design}
            rendered={rendered}
            renderedFor={renderedFor}
            play={play}
            grid={grid}
            background={background}
            hint={t("cursorMaker.roleUnsetHint")}
            transparentHint={t("cursorMaker.hotspotTransparent")}
            selected={selected}
            onSelectChange={setSelected}
            onPatch={patchDesign}
          />
        </div>
        {renderError ? (
          <div className="px-4 pb-2 text-xs text-amber-500">
            {t("cursorMaker.renderFailed")}：{renderError}
          </div>
        ) : null}
        <footer className="flex flex-wrap items-center justify-between gap-2 border-t px-4 py-2">
          <div className="flex items-center gap-2">
            <Button onClick={undo} disabled={history.current.length === 0}>
              {t("cursorMaker.undo")}
            </Button>
            <Button onClick={redo} disabled={future.current.length === 0}>
              {t("cursorMaker.redo")}
            </Button>
            <Button onClick={copyToAll} disabled={!design}>
              {t("cursorMaker.copyAll")}
            </Button>
            <Button variant="danger" onClick={clearRole} disabled={!design}>
              {t("cursorMaker.clearRole")}
            </Button>
          </div>
          <div className="flex items-center gap-2">
            <Button onClick={() => void requestClose()}>{t("cursorMaker.cancel")}</Button>
            <Button onClick={() => void exportPack()} disabled={saving}>
              {t("cursorMaker.export")}
            </Button>
            <Button primary onClick={() => void save()} disabled={saving}>
              {t("cursorMaker.save")}
            </Button>
          </div>
        </footer>
      </section>

      <aside className="ui-scroll w-[320px] flex-none overflow-y-auto border-l p-3">
        <CursorInspector
          design={design}
          rendered={rendered}
          onPatch={patchDesign}
          onChooseIcon={() => void chooseIcon()}
          onUpload={() => uploadInput.current?.click()}
          onAutoTip={() => {
            if (rendered?.tip) patchDesign({ hotspotX: rendered.tip[0], hotspotY: rendered.tip[1] });
          }}
          onCenter={() => patchDesign({ x: 0.5, y: 0.5 })}
        />
      </aside>

      <input
        ref={uploadInput}
        type="file"
        accept="image/png"
        className="hidden"
        onChange={onUploadPicked}
      />
      </div>
    </WindowFrame>
  );
}
