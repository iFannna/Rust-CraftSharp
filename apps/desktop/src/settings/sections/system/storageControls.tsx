/** 存储设置：展示壁纸与光标方案目录并支持无感迁移 */

import { useEffect, useState } from "react";
import { useAppConfig } from "@/config/useAppConfig";
import { tOf } from "@/i18n";
import { isTauri } from "@/lib/runtime";
import { reapplyStaticWallpaper } from "@/lib/wallpaperRestore";
import { Button, Note, Row, SectionSubhead } from "@/settings/components/controls";
import {
  cursorStoragePath,
  migrateCursorStorage,
  openCursorStorage,
  resetCursorStorage
} from "@/settings/cursor/api";
import { migrateStorage, openStorage, pickFolder, resetStorage, storagePath } from "@/settings/wallpaper/api";

interface PathRowProps {
  label: string;
  pickTitle: string;
  resetSignal: number;
  read: () => Promise<string>;
  migrate: (path: string) => Promise<string>;
  reset: () => Promise<string>;
  open: () => Promise<void>;
  afterChange?: () => Promise<void>;
}

function PathRow({ label, pickTitle, resetSignal, read, migrate, reset, open, afterChange }: PathRowProps) {
  const config = useAppConfig();
  const t = tOf(config.system.language);
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    void read()
      .then((value) => active && setPath(value))
      .catch((reason) => active && setError(String(reason)));
    return () => {
      active = false;
    };
  }, [read]);

  const run = async (move: () => Promise<string>) => {
    setBusy(true);
    setError("");
    try {
      setPath(await move());
      await afterChange?.();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (!resetSignal || !isTauri()) return;
    void run(reset);
  }, [resetSignal]);

  const change = async () => {
    const picked = await pickFolder(pickTitle).catch(() => null);
    if (picked) await run(() => migrate(picked));
  };

  const openFolder = () => {
    if (!path) return;
    void open().catch((reason) => setError(String(reason)));
  };

  return (
    <>
      <Row
        label={label}
        description={
          <button
            type="button"
            className="block max-w-full break-all text-left transition-colors hover:text-foreground hover:underline focus-visible:text-foreground focus-visible:underline focus-visible:outline-none disabled:no-underline"
            onClick={openFolder}
            disabled={!path}
            aria-label={t("system.openFolder")}
          >
            {path || t("common.notSet")}
          </button>
        }
        disabled={busy}
      >
        <Button onClick={change} disabled={busy || !isTauri()}>
          {busy ? t("system.migrating") : t("system.changePath")}
        </Button>
      </Row>
      {error ? <Note tone="warning">{error}</Note> : null}
    </>
  );
}

export function StorageControls({ resetSignal = 0 }: { resetSignal?: number }) {
  const config = useAppConfig();
  const t = tOf(config.system.language);

  return (
    <>
      <SectionSubhead>{t("system.storage")}</SectionSubhead>
      <PathRow
        label={t("system.wallpaperPathLabel")}
        pickTitle={t("system.storagePickTitle")}
        resetSignal={resetSignal}
        read={storagePath}
        migrate={migrateStorage}
        reset={resetStorage}
        open={openStorage}
        afterChange={reapplyStaticWallpaper}
      />
      <PathRow
        label={t("system.cursorPathLabel")}
        pickTitle={t("system.cursorStoragePickTitle")}
        resetSignal={resetSignal}
        read={cursorStoragePath}
        migrate={migrateCursorStorage}
        reset={resetCursorStorage}
        open={openCursorStorage}
      />
    </>
  );
}
