/**
 * MC 资源运行时从安装目录读取：开发态由中间件提供 /assets，构建只生成文件清单。
 */

import { createReadStream, readdirSync, statSync } from "node:fs";
import { extname, join, resolve, sep } from "node:path";
import type { Plugin } from "vite";

const PLUGIN_ID = "virtual:minecraft-assets";
const TYPES: Record<string, string> = {
  ".png": "image/png",
  ".json": "application/json",
  ".ttf": "font/ttf",
  ".jpg": "image/jpeg",
  ".webp": "image/webp",
  ".ogg": "audio/ogg"
};

function walk(dir: string, base = ""): string[] {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return [];
  }
  const files: string[] = [];
  for (const entry of entries) {
    const rel = base ? `${base}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      files.push(...walk(join(dir, entry.name), rel));
    } else {
      files.push(rel);
    }
  }
  return files;
}

export function minecraftAssets(root: string): Plugin {
  const assets = resolve(root);

  return {
    name: "craftsharp:minecraft-assets",
    resolveId(id) {
      return id === PLUGIN_ID ? `\0${PLUGIN_ID}` : null;
    },
    load(id) {
      if (id !== `\0${PLUGIN_ID}`) return null;
      const manifest = {
        textures: walk(join(assets, "minecraft", "textures")),
        models: walk(join(assets, "minecraft", "models")),
        animations: walk(join(assets, "minecraft", "animations"))
      };
      return `export default ${JSON.stringify(manifest)};`;
    },
    configureServer(server) {
      server.middlewares.use("/assets", (req, res, next) => {
        const pathname = decodeURIComponent((req.url ?? "").split("?")[0]);
        const file = resolve(assets, `.${pathname}`);
        if (!file.startsWith(assets + sep)) return next();
        try {
          if (!statSync(file).isFile()) return next();
        } catch {
          return next();
        }
        res.setHeader("Content-Type", TYPES[extname(file)] ?? "application/octet-stream");
        res.setHeader("Cache-Control", "public, max-age=3600");
        createReadStream(file)
          .on("error", () => res.destroy())
          .pipe(res);
      });
    }
  };
}
