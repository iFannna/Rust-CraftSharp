import { useEffect, useState } from "react";
import { appIconUrl } from "./appIcons";

// 2D 贴图直接给 URL；3D 图标按需加载渲染器出图，失败时退回默认图标
export function useAppIconSource(id: string): string {
  const [src, setSrc] = useState(() => (id.startsWith("block3d/") ? "" : appIconUrl(id)));

  useEffect(() => {
    let alive = true;
    if (!id.startsWith("block3d/")) {
      setSrc(appIconUrl(id));
      return;
    }
    setSrc("");
    void import("@/entity3d/blockIcon")
      .then(({ blockIconDataUrl, blockIconItem }) => blockIconDataUrl(blockIconItem(id)))
      .then((url) => {
        if (alive) setSrc(url);
      })
      .catch(() => {
        if (alive) setSrc(appIconUrl(""));
      });
    return () => {
      alive = false;
    };
  }, [id]);

  return src;
}
