/** 光标页：内置与导入方案、逐角色选择、应用与恢复默认 */

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type ReactNode } from "react";
import { toast } from "sonner";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf, type MessageKey } from "@/i18n";
import { openDialogWindow } from "@/lib/dialogWindow";
import { isTauri } from "@/lib/runtime";
import { WINDOW_LABEL } from "@/lib/windowLabels";
import {
  ActionBar,
  Button,
  Card,
  Note,
  Row,
  SectionHead,
  SectionSubhead,
  Select,
  type Option
} from "@/settings/components/controls";
import {
  applyCursors,
  deleteCursorSource,
  exportCustomPack,
  importCursorFile,
  importCursorFiles,
  importCursorZip,
  readCatalog,
  readFileBase64,
  readState,
  restoreDefaultCursors,
  visibleCursorRoles,
  type CursorCatalog,
  type CursorFrame,
  type CursorPack,
  type CursorRoleState
} from "@/settings/cursor/api";
import { CursorPreview } from "@/settings/cursor/preview";
import { CursorIcon } from "@/ui/icons";
import { cn } from "@/ui/lib/utils";

const KEEP_CURRENT = "current";
const SYSTEM_DEFAULT = "default";

function confirmDialog(title: string, text: string, width = 460, height = 240): Promise<boolean> {
  return openDialogWindow<boolean>({
    label: WINDOW_LABEL.confirm,
    title,
    page: "confirm",
    params: { kind: "confirm", text },
    width,
    height,
    anchor: WINDOW_LABEL.settings
  }).then((value) => value === true);
}

function commonName(files: File[], fallback: string): string {
  const stems = files.map((file) => file.name.replace(/\.[^.]+$/, ""));
  if (stems.length === 1) return stems[0] || fallback;
  let prefix = stems[0] ?? "";
  for (const stem of stems.slice(1)) {
    while (prefix && !stem.toLowerCase().startsWith(prefix.toLowerCase())) {
      prefix = prefix.slice(0, -1);
    }
  }
  return prefix.replace(/[-_\s.]+$/, "") || fallback;
}

/** 方案卡片右侧的文本链接按钮 */
function LinkButton({
  children,
  onClick,
  disabled = false,
  tone = "muted"
}: {
  children: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  tone?: "primary" | "muted" | "danger";
}) {
  return (
    <button
      type="button"
      className={cn(
        "rounded-sm underline-offset-4 transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40",
        tone === "primary" && "text-foreground hover:underline",
        tone === "muted" && "text-muted-foreground hover:text-foreground hover:underline",
        tone === "danger" && "text-muted-foreground hover:text-destructive hover:underline"
      )}
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

export function CursorSection() {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const [catalog, setCatalog] = useState<CursorCatalog | null>(null);
  const [state, setState] = useState<CursorRoleState[]>([]);
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const zipInput = useRef<HTMLInputElement>(null);
  const packInput = useRef<HTMLInputElement>(null);
  const roleInput = useRef<HTMLInputElement>(null);
  const pendingRole = useRef<string | null>(null);

  const applyState = useCallback((next: CursorRoleState[]) => {
    setState(next);
    setDraft(Object.fromEntries(next.map((role) => [role.id, KEEP_CURRENT])));
  }, []);

  useEffect(() => {
    if (!isTauri()) {
      setLoading(false);
      return;
    }
    let cancelled = false;
    Promise.all([readCatalog(), readState()])
      .then(([nextCatalog, nextState]) => {
        if (cancelled) return;
        setCatalog(nextCatalog);
        applyState(nextState);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setError(String(reason));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [applyState]);

  const stateMap = useMemo(
    () => Object.fromEntries(state.map((role) => [role.id, role])),
    [state]
  );

  const frameLookup = useMemo(() => {
    const map: Record<string, CursorFrame[]> = {};
    catalog?.packs.forEach((pack) => {
      Object.values(pack.roles).forEach((candidate) => {
        map[candidate.key] = candidate.frames;
      });
    });
    catalog?.files.forEach((file) => {
      map[`file:${file.id}`] = file.frames;
    });
    return map;
  }, [catalog]);

  const roleLabel = (role: string) => t(`cursor.role.${role}` as MessageKey);

  const draftFrames = (role: string): CursorFrame[] => {
    const choice = draft[role] ?? KEEP_CURRENT;
    if (choice === KEEP_CURRENT) return stateMap[role]?.frames ?? [];
    if (choice === SYSTEM_DEFAULT) return catalog?.defaults[role] ?? [];
    return frameLookup[choice] ?? [];
  };

  const roleOptions = (role: string): Option[] => {
    const options: Option[] = [
      { value: KEEP_CURRENT, label: t("cursor.keepCurrent") },
      { value: SYSTEM_DEFAULT, label: t("cursor.systemDefault") }
    ];
    for (const pack of catalog?.packs ?? []) {
      const candidate = pack.roles[role];
      if (candidate) options.push({ value: candidate.key, label: pack.name });
    }
    for (const file of catalog?.files ?? []) {
      if (file.role === role) options.push({ value: `file:${file.id}`, label: file.name });
    }
    return options;
  };

  const roles = visibleCursorRoles(catalog?.roles ?? []);
  const dirty = roles.some((role) => (draft[role] ?? KEEP_CURRENT) !== KEEP_CURRENT);

  const failToast = (key: MessageKey, reason: unknown) => {
    console.error(reason);
    toast.error(t(key), { description: String(reason) });
  };

  const reloadCatalog = (next: CursorCatalog) => {
    setCatalog(next);
    const valid = new Set<string>([KEEP_CURRENT, SYSTEM_DEFAULT]);
    next.packs.forEach((pack) => {
      Object.values(pack.roles).forEach((candidate) => valid.add(candidate.key));
    });
    next.files.forEach((file) => valid.add(`file:${file.id}`));
    setDraft((current) =>
      Object.fromEntries(
        Object.entries(current).map(([role, choice]) => [role, valid.has(choice) ? choice : KEEP_CURRENT])
      )
    );
  };

  const usePack = (pack: CursorPack) => {
    setDraft((current) => {
      const next = { ...current };
      for (const [role, candidate] of Object.entries(pack.roles)) {
        next[role] = candidate.key;
      }
      return next;
    });
  };

  const runApply = async () => {
    if (busy || !dirty) return;
    if (!(await confirmDialog(t("cursor.applyConfirmTitle"), t("cursor.applyConfirmText"), 420, 190))) return;
    setBusy(true);
    try {
      await applyCursors(draft);
      applyState(await readState());
      toast.success(t("cursor.applied"));
    } catch (reason) {
      failToast("cursor.applyFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const runRestore = async () => {
    if (busy) return;
    if (!(await confirmDialog(t("cursor.restoreConfirmTitle"), t("cursor.restoreConfirmText"), 420, 190))) return;
    setBusy(true);
    try {
      await restoreDefaultCursors();
      applyState(await readState());
      toast.success(t("cursor.restored"));
    } catch (reason) {
      failToast("cursor.applyFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const onZipPicked = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    setBusy(true);
    try {
      const data = await readFileBase64(file);
      reloadCatalog(await importCursorZip(file.name.replace(/\.[^.]+$/, ""), data));
      toast.success(t("cursor.importedToast"));
    } catch (reason) {
      failToast("cursor.importFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const onPackFilesPicked = async (event: ChangeEvent<HTMLInputElement>) => {
    const picked = Array.from(event.target.files ?? []);
    event.target.value = "";
    if (picked.length === 0) return;
    setBusy(true);
    try {
      const files = await Promise.all(
        picked.map(async (file) => ({ name: file.name, dataBase64: await readFileBase64(file) }))
      );
      const name = commonName(picked, t("cursor.importedPack"));
      reloadCatalog(await importCursorFiles(name, files));
      toast.success(t("cursor.importedToast"));
    } catch (reason) {
      failToast("cursor.importFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const onRoleFilePicked = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    const role = pendingRole.current;
    pendingRole.current = null;
    if (!file || !role) return;
    setBusy(true);
    try {
      const data = await readFileBase64(file);
      reloadCatalog(await importCursorFile(role, file.name, data));
      toast.success(t("cursor.importedToast"));
    } catch (reason) {
      failToast("cursor.importFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const removeSource = async (kind: "pack" | "file" | "custom", id: string, name: string) => {
    if (!(await confirmDialog(t("cursor.deleteConfirmTitle"), t("cursor.deleteConfirmText", { name }), 440, 220))) {
      return;
    }
    setBusy(true);
    try {
      reloadCatalog(await deleteCursorSource(kind, id));
      toast.success(t("cursor.deleted"));
    } catch (reason) {
      failToast("cursor.deleteFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const exportPack = async (id: string) => {
    setBusy(true);
    try {
      const path = await exportCustomPack(id, t("cursor.exportTitle"));
      if (path) toast.success(t("cursor.exported"), { description: path });
    } catch (reason) {
      failToast("cursor.exportFailed", reason);
    } finally {
      setBusy(false);
    }
  };

  const openMaker = async (id?: string) => {
    await openDialogWindow<boolean>({
      label: WINDOW_LABEL.cursorMaker,
      title: t("cursorMaker.title"),
      page: "cursor-maker",
      params: id ? { id } : {},
      width: 1100,
      height: 700,
      minWidth: 960,
      minHeight: 600,
      mode: "display",
      anchor: WINDOW_LABEL.settings
    });
    try {
      reloadCatalog(await readCatalog());
    } catch (reason) {
      failToast("cursor.loadFailed", reason);
    }
  };

  const supported = catalog?.supported === true;
  const packs = catalog?.packs ?? [];
  const files = catalog?.files ?? [];

  return (
    <>
      <SectionHead title={t("cursor.title")} />

      {!isTauri() ? <Note>{t("cursor.desktopOnly")}</Note> : null}
      {isTauri() && !loading && catalog && !catalog.supported ? (
        <Note>{t("cursor.unsupported")}</Note>
      ) : null}
      {error ? (
        <Note tone="warning">
          {t("cursor.loadFailed")}：{error}
        </Note>
      ) : null}

      {loading ? (
        <div className="text-sm text-muted-foreground">{t("cursor.loading")}</div>
      ) : supported ? (
        <>
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <Button onClick={() => void openMaker()}>{t("cursor.make")}</Button>
            <Button onClick={() => zipInput.current?.click()} disabled={busy}>
              {t("cursor.importPack")}
            </Button>
            <Button onClick={() => packInput.current?.click()} disabled={busy}>
              {t("cursor.importFiles")}
            </Button>
          </div>

          {packs.length === 0 ? (
            <div className="mb-4 rounded-lg border border-dashed px-4 py-6 text-center text-sm text-muted-foreground">
              {t("cursor.emptyPacks")}
            </div>
          ) : (
            <div className="mb-4 flex flex-col gap-2">
              {packs.map((pack) => {
                const active = Object.entries(pack.roles).every(
                  ([role, candidate]) => draft[role] === candidate.key
                );
                return (
                  <div
                    key={`${pack.source}:${pack.id}`}
                    className={cn(
                      "flex items-center gap-3 rounded-lg border bg-card p-3",
                      active && "border-primary"
                    )}
                  >
                    <CursorPreview frames={pack.preview} size={32} />
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-medium">{pack.name}</div>
                    </div>
                    <div className="flex items-center gap-4 text-sm">
                      <LinkButton
                        tone={active ? "muted" : "primary"}
                        disabled={active || busy}
                        onClick={() => usePack(pack)}
                      >
                        {active ? t("cursor.inUse") : t("cursor.use")}
                      </LinkButton>
                      {pack.source !== "builtin" ? (
                        <>
                          {pack.source === "custom" ? (
                            <>
                              <LinkButton disabled={busy} onClick={() => void openMaker(pack.id)}>
                                {t("cursor.edit")}
                              </LinkButton>
                              <LinkButton disabled={busy} onClick={() => void exportPack(pack.id)}>
                                {t("cursor.export")}
                              </LinkButton>
                            </>
                          ) : null}
                          <LinkButton
                            tone="danger"
                            disabled={busy}
                            onClick={() =>
                              void removeSource(pack.source === "custom" ? "custom" : "pack", pack.id, pack.name)
                            }
                          >
                            {t("cursor.delete")}
                          </LinkButton>
                        </>
                      ) : null}
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          <Card>
            <div className="px-4">
              {roles.map((role) => (
                <Row key={role} plain label={roleLabel(role)} icon={<CursorPreview frames={draftFrames(role)} />}>
                  <div className="flex items-center gap-3">
                    <Select
                      value={draft[role] ?? KEEP_CURRENT}
                      options={roleOptions(role)}
                      ariaLabel={roleLabel(role)}
                      onChange={(value) => setDraft((current) => ({ ...current, [role]: value }))}
                      disabled={busy}
                    />
                    <Button
                      disabled={busy}
                      onClick={() => {
                        pendingRole.current = role;
                        roleInput.current?.click();
                      }}
                    >
                      {t("cursor.importRole")}
                    </Button>
                  </div>
                </Row>
              ))}
            </div>
          </Card>

          {files.length > 0 ? (
            <>
              <SectionSubhead>{t("cursor.importedFiles")}</SectionSubhead>
              <div className="flex flex-wrap gap-2">
                {files.map((file) => (
                  <div
                    key={file.id}
                    className="flex items-center gap-2 rounded-lg border bg-card px-3 py-1.5 text-xs"
                  >
                    <CursorPreview frames={file.frames} size={20} />
                    <span className="max-w-[160px] truncate">{file.name}</span>
                    <span className="text-muted-foreground">{roleLabel(file.role)}</span>
                    <button
                      type="button"
                      className="text-muted-foreground underline-offset-2 hover:text-destructive hover:underline"
                      disabled={busy}
                      onClick={() => void removeSource("file", file.id, file.name)}
                    >
                      {t("cursor.delete")}
                    </button>
                  </div>
                ))}
              </div>
            </>
          ) : null}

          <ActionBar className="mt-2">
            <Button disabled={busy} onClick={() => void runRestore()}>
              {t("common.restoreDefaults")}
            </Button>
            <Button primary disabled={!dirty || busy} onClick={() => void runApply()}>
              {t("cursor.apply")}
            </Button>
          </ActionBar>
        </>
      ) : null}

      <input ref={zipInput} type="file" accept=".zip" className="hidden" onChange={(event) => void onZipPicked(event)} />
      <input
        ref={packInput}
        type="file"
        accept=".cur,.ani,.inf"
        multiple
        className="hidden"
        onChange={(event) => void onPackFilesPicked(event)}
      />
      <input
        ref={roleInput}
        type="file"
        accept=".cur,.ani"
        className="hidden"
        onChange={(event) => void onRoleFilePicked(event)}
      />
    </>
  );
}
