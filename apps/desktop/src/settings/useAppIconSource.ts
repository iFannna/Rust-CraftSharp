import { useEffect, useState } from "react";
import { DEFAULT_APP_ICON_URL, appIconUrl } from "./appIcons";

const previews = new Map<string, string>();

// 先解码再替换，避免 img 换 src 时出现一帧空白
async function decoded(url: string): Promise<string> {
  const image = new Image();
  image.src = url;
  await image.decode().catch(() => undefined);
  return url;
}

// 2D 贴图直接给 URL；3D 图标异步出图，保留旧图直到新图就绪，避免空白闪烁
export function useAppIconSource(id: string): string {
  const [src, setSrc] = useState(
    () => previews.get(id) ?? appIconUrl(id.startsWith("block3d/") ? "" : id)
  );

  useEffect(() => {
    let alive = true;
    if (!id.startsWith("block3d/")) {
      setSrc(appIconUrl(id));
      return;
    }
    const cached = previews.get(id);
    if (cached) {
      setSrc(cached);
      return;
    }
    void import("@/entity3d/blockIcon")
      .then(({ blockIconDataUrl, blockIconItem }) => blockIconDataUrl(blockIconItem(id)))
      .then(decoded)
      .then((url) => {
        previews.set(id, url);
        if (alive) setSrc(url);
      })
      .catch(() => {
        if (alive) setSrc(DEFAULT_APP_ICON_URL);
      });
    return () => {
      alive = false;
    };
  }, [id]);

  return src;
}
