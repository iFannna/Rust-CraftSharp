// 从 26.3 客户端导出创造物品栏数据、字体位图与所需资源。
// 用法：node scripts/creative/build.mjs --jar "<client.jar>" --jdk "<JDK25目录>"
// 依赖：JDK 25（javac/java）、Node.js。资源只补齐缺失文件，不覆盖仓库里已有的同名资源。
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../../../..");
const dataDir = path.join(repo, "apps/desktop/src-tauri/src/hud/creative/data");
const assetsDir = path.join(repo, "assets/minecraft");

function arg(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const jar = arg("jar", process.env.CREATIVE_JAR);
const jdk = arg("jdk", process.env.CREATIVE_JDK);
if (!jar || !fs.existsSync(jar)) {
  console.error("缺少 --jar（26.3 客户端 jar 路径）");
  process.exit(1);
}
if (!jdk) {
  console.error("缺少 --jdk（JDK 25 目录，需要 javac/java）");
  process.exit(1);
}
const java = path.join(jdk, "bin", process.platform === "win32" ? "java.exe" : "java");
const javac = path.join(jdk, "bin", process.platform === "win32" ? "javac.exe" : "javac");

const mcRoot = path.resolve(path.dirname(jar), "..", "..");
const versionDir = path.dirname(jar);
const versionJsonPath = path.join(versionDir, `${path.basename(jar, ".jar")}.json`);
const version = JSON.parse(fs.readFileSync(versionJsonPath, "utf8"));

// ---- 类路径 ----
function artifactPath(name) {
  const parts = name.split(":");
  const [group, artifact, ver, classifier] = parts;
  const file = classifier ? `${artifact}-${ver}-${classifier}.jar` : `${artifact}-${ver}.jar`;
  return path.join(mcRoot, "libraries", ...group.split("."), artifact, ver, file);
}

const libraries = [];
for (const library of version.libraries || []) {
  const rules = library.rules;
  if (rules && !rules.some((rule) => rule.action === "allow" && (!rule.os || rule.os.name === "windows"))) {
    if (rules.some((rule) => rule.action === "disallow" && rule.os?.name === "windows")) continue;
    if (!rules.some((rule) => rule.action === "allow" && !rule.os)) continue;
  }
  const candidates = [];
  if (library.downloads?.artifact?.path) candidates.push(path.join(mcRoot, "libraries", ...library.downloads.artifact.path.split("/")));
  if (library.name && !library.downloads?.artifact) candidates.push(artifactPath(library.name));
  const existing = candidates.find((file) => fs.existsSync(file));
  if (existing) libraries.push(existing);
}
const classpath = [jar, ...libraries].join(path.delimiter);

// ---- 资产索引：语言、字体 ----
const indexId = version.assetIndex?.id;
const indexJson = JSON.parse(fs.readFileSync(path.join(mcRoot, "assets/indexes", `${indexId}.json`), "utf8"));
function asset(name) {
  const entry = indexJson.objects[name];
  if (!entry) throw new Error(`资产索引缺少 ${name}`);
  return path.join(mcRoot, "assets/objects", entry.hash.slice(0, 2), entry.hash);
}

// ---- 1. 创造物品栏数据 ----
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "craftsharp-creative-"));
const classes = path.join(tmp, "classes");
fs.mkdirSync(classes, { recursive: true });
const source = path.join(here, "DumpCreative.java");
execFileSync(javac, ["-encoding", "UTF-8", "-cp", classpath, "-d", classes, source], { stdio: "inherit" });
fs.mkdirSync(path.join(repo, "apps/desktop/src-tauri/src/hud/creative/data"), { recursive: true });
const creativeJson = path.join(dataDir, "creative.json");
execFileSync(java, ["-Djava.awt.headless=true", "-cp", `${classes}${path.delimiter}${classpath}`, "DumpCreative", jar, asset("minecraft/lang/zh_cn.json"), creativeJson], { stdio: "inherit" });
console.log(`data: ${(fs.statSync(creativeJson).size / 1024 / 1024).toFixed(2)} MB -> ${path.relative(repo, creativeJson)}`);

// ---- 2. 资源补齐 ----
function readZip(name) {
  const { execFileSync } = { execFileSync: null };
  return null;
}
const cp = new Map(); // 复用 dumper 的 classpath 风格 zip 读取
const { createRequire } = await import("node:module");
const require = createRequire(import.meta.url);

// 用 Java 自带的 jar 工具逐个抽取在 Windows 上也可以用 PowerShell，但这里用 node 的 zlib 无 zip 库。
// 因此改用 JDK 的 jar 命令解压，再按需复制。
const jarTool = path.join(jdk, "bin", process.platform === "win32" ? "jar.exe" : "jar");
const extractDir = path.join(tmp, "jar-assets");
fs.mkdirSync(extractDir, { recursive: true });
execFileSync(jarTool, ["xf", jar, "assets/minecraft/items", "assets/minecraft/models", "assets/minecraft/textures", "assets/minecraft/font"], { cwd: extractDir, stdio: "inherit" });

const copied = [];
function copyTree(from, to, filter = () => true) {
  if (!fs.existsSync(from)) return;
  for (const entry of fs.readdirSync(from, { withFileTypes: true })) {
    const src = path.join(from, entry.name);
    const dst = path.join(to, entry.name);
    if (entry.isDirectory()) {
      copyTree(src, dst, filter);
    } else if (filter(src)) {
      if (!fs.existsSync(dst)) {
        fs.mkdirSync(path.dirname(dst), { recursive: true });
        fs.copyFileSync(src, dst);
        copied.push(path.relative(repo, dst));
      }
    }
  }
}
const extracted = path.join(extractDir, "assets/minecraft");
copyTree(path.join(extracted, "items"), path.join(assetsDir, "items"));
copyTree(path.join(extracted, "models"), path.join(assetsDir, "models"));

copyTree(path.join(extracted, "textures"), path.join(assetsDir, "textures"));
copyTree(path.join(extracted, "font"), path.join(assetsDir, "font"));
console.log(`assets: 新增 ${copied.length} 个文件`);

// ---- 3. 字体数据 ----
const fontJson = JSON.parse(fs.readFileSync(path.join(extracted, "font/include/default.json"), "utf8"));
const spaceJson = JSON.parse(fs.readFileSync(path.join(extracted, "font/include/space.json"), "utf8"));
const unifontConfig = JSON.parse(fs.readFileSync(asset("minecraft/font/include/unifont.json"), "utf8"));

const glyphs = new Map(); // cp -> glyph
for (const provider of spaceJson.providers) {
  for (const [ch, advance] of Object.entries(provider.advances || {})) {
    glyphs.set(ch.codePointAt(0), { kind: 0, advance });
  }
}

// 解码 26.3 字体贴图（1bit 调色板 PNG），返回每像素是否着墨。
function decodeBitmask(bytes) {
  let offset = 8;
  let width = 0;
  let height = 0;
  let paletteSize = 0;
  const idat = [];
  while (offset < bytes.length) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString("ascii", offset + 4, offset + 8);
    const data = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      if (data[8] !== 1 || data[9] !== 3) throw new Error("字体贴图必须为 1bit 调色板 PNG");
    } else if (type === "PLTE") {
      paletteSize = data.length / 3;
    } else if (type === "IDAT") {
      idat.push(data);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  if (paletteSize < 2) throw new Error("字体贴图缺少调色板");
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = Math.ceil(width / 8);
  const bpp = 1;
  const out = new Uint8Array(stride * height);
  let prev = Buffer.alloc(stride);
  let pos = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = raw[pos++];
    const line = raw.subarray(pos, pos + stride);
    pos += stride;
    const row = Buffer.alloc(stride);
    for (let i = 0; i < stride; i += 1) {
      const left = i > 0 ? row[i - 1] : 0;
      const up = prev[i];
      const upLeft = i > 0 ? prev[i - 1] : 0;
      let value = line[i];
      if (filter === 1) value += left;
      else if (filter === 2) value += up;
      else if (filter === 3) value += (left + up) >> 1;
      else if (filter === 4) {
        const p = left + up - upLeft;
        const pa = Math.abs(p - left);
        const pb = Math.abs(p - up);
        const pc = Math.abs(p - upLeft);
        value += pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
      } else if (filter !== 0) throw new Error("未知 PNG 过滤器");
      row[i] = value & 0xff;
    }
    row.copy(out, y * stride);
    prev = row;
  }
  return { width, height, pixels: out, stride };
}

const bitmapInk = new Map(); // file -> {width,height,pixels,stride}
function inkPixel(mask, x, y) {
  return (mask.pixels[y * mask.stride + (x >> 3)] >> (7 - (x & 7))) & 1;
}
function inkWidth(mask, cellX, cellY, glyphWidth, glyphHeight) {
  for (let width = glyphWidth - 1; width >= 0; width -= 1) {
    for (let y = 0; y < glyphHeight; y += 1) {
      if (inkPixel(mask, cellX * glyphWidth + width, cellY * glyphHeight + y)) return width + 1;
    }
  }
  return 0;
}
const bitmapProviders = [];
for (const provider of fontJson.providers) {
  if (provider.type !== "bitmap") continue;
  const file = provider.file.replace(/^minecraft:/, "");
  const bytes = fs.readFileSync(path.join(extracted, "textures", file));
  const mask = decodeBitmask(bytes);
  const width = mask.width;
  const height = mask.height;
  const rows = provider.chars.length;
  const cols = provider.chars[0].length;
  const glyphWidth = width / cols;
  const glyphHeight = height / rows;
  const pixelScale = (provider.height ?? 8) / glyphHeight;
  const page = bitmapProviders.length;
  bitmapProviders.push({ file, width, height });
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < cols; col += 1) {
      const cp = provider.chars[row].codePointAt(col);
      if (!cp || glyphs.has(cp)) continue;
      // 墨迹宽度：从右往左找第一列非空像素（与原版 BitmapProvider 一致）。
      const actual = inkWidth(mask, col, row, glyphWidth, glyphHeight);
      // 原版 BitmapProvider：(int)(0.5 + actual * pixelScale) + 1，整数转换是截断，不是四舍五入。
      const advance = Math.floor(0.5 + actual * pixelScale) + 1;
      glyphs.set(cp, {
        kind: 1,
        advance,
        top: 7 - (provider.ascent ?? 7),
        page,
        sx: col * glyphWidth,
        sy: row * glyphHeight,
        sw: glyphWidth,
        sh: glyphHeight,
        oversample: 1 / pixelScale
      });
    }
  }
}

// unifont.zip: 只取非 jp 的 unihex provider，读取全部 BMP 字形。
const uniProvider = unifontConfig.providers.find((p) => p.type === "unihex" && !p.filter?.jp);
const overrides = uniProvider?.size_overrides ?? [];
function overrideFor(cp) {
  return overrides.find((range) => cp >= range.from.codePointAt(0) && cp <= range.to.codePointAt(0));
}
const unifontZip = fs.readFileSync(asset("minecraft/font/unifont.zip"));
const hexText = (() => {
  const buf = unifontZip;
  // 解析 zip 中央目录，取 .hex 文件
  const eocd = buf.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  const count = buf.readUInt16LE(eocd + 10);
  let offset = buf.readUInt32LE(eocd + 16);
  for (let i = 0; i < count; i += 1) {
    const nameLength = buf.readUInt16LE(offset + 28);
    const extraLength = buf.readUInt16LE(offset + 30);
    const commentLength = buf.readUInt16LE(offset + 32);
    const localOffset = buf.readUInt32LE(offset + 42);
    const name = buf.subarray(offset + 46, offset + 46 + nameLength).toString("utf8");
    if (name.endsWith(".hex")) {
      const localNameLength = buf.readUInt16LE(localOffset + 26);
      const localExtra = buf.readUInt16LE(localOffset + 28);
      const method = buf.readUInt16LE(localOffset + 8);
      const compressedSize = buf.readUInt32LE(localOffset + 18);
      const start = localOffset + 30 + localNameLength + localExtra;
      const data = buf.subarray(start, start + compressedSize);
      return method === 0 ? data.toString("utf8") : zlib.inflateRawSync(data).toString("utf8");
    }
    offset += 46 + nameLength + extraLength + commentLength;
  }
  throw new Error("unifont.zip 缺少 .hex");
})();

const uniBits = [];
let uniBytes = 0;
const uniGlyphs = [];
for (const line of hexText.split("\n")) {
  const colon = line.indexOf(":");
  if (colon < 0) continue;
  const cp = Number.parseInt(line.slice(0, colon), 16);
  if (!cp || cp > 0xffff) continue;
  if (glyphs.has(cp)) continue;
  const data = line.slice(colon + 1).trim();
  if (data.length % 16 !== 0) continue;
  const bitWidth = (data.length / 16) * 4;
  const rows = [];
  let mask = 0;
  for (let row = 0; row < 16; row += 1) {
    const value = Number.parseInt(data.slice(row * (bitWidth / 4), (row + 1) * (bitWidth / 4)), 16);
    rows.push(value);
    mask |= value;
  }
  let left;
  let right;
  if (mask === 0) {
    left = 0;
    right = bitWidth;
  } else {
    left = Math.clz32(mask);
    right = 31 - (31 - Math.clz32(mask & -mask));
  }
  const override = overrideFor(cp);
  if (override) {
    left = override.left;
    right = override.right;
  }
  // 统一到 16 宽坐标系
  const shift = 32 - bitWidth;
  const width = right - left + 1;
  const bytesPerRow = Math.ceil(width / 8);
  const start = uniBits.length;
  for (let row = 0; row < 16; row += 1) {
    const bits = rows[row] << shift;
    for (let col = 0; col < width; col += 1) {
      const bit = (bits >>> (31 - (left + col))) & 1;
      if (bit) uniBits.push(1);
      else uniBits.push(0);
    }
  }
  uniGlyphs.push({ cp, width, offset: start, bytesPerRow });
  uniBytes += 16 * bytesPerRow;
}
const uniPacked = Buffer.alloc(Math.ceil((uniBits.length + 7) / 8));
for (let i = 0; i < uniBits.length; i += 1) {
  if (uniBits[i]) uniPacked[i >> 3] |= 1 << (7 - (i & 7));
}

const sorted = [...glyphs.entries()].sort((a, b) => a[0] - b[0]);
const fontBin = [];
function u8(v) { fontBin.push(Buffer.from([v & 0xff])); }
function u16(v) { const b = Buffer.alloc(2); b.writeUInt16LE(v); fontBin.push(b); }
function u32(v) { const b = Buffer.alloc(4); b.writeUInt32LE(v); fontBin.push(b); }
function f32(v) { const b = Buffer.alloc(4); b.writeFloatLE(v); fontBin.push(b); }
fontBin.push(Buffer.from("CSFT"));
u8(1);
u8(bitmapProviders.length);
u32(sorted.length);
u32(uniGlyphs.length);
for (const page of bitmapProviders) {
  const name = Buffer.from(page.file, "utf8");
  u8(name.length);
  fontBin.push(name);
  u32(page.width);
  u32(page.height);
}
for (const [cp, glyph] of sorted) {
  u32(cp);
  u8(glyph.kind);
  if (glyph.kind === 0) {
    f32(glyph.advance);
  } else {
    f32(glyph.advance);
    f32(glyph.top);
    u16(glyph.page);
    u16(glyph.sx);
    u16(glyph.sy);
    u16(glyph.sw);
    u16(glyph.sh);
    f32(glyph.oversample);
  }
}
for (const glyph of uniGlyphs) {
  u32(glyph.cp);
  u8(glyph.width);
  u32(glyph.offset);
}
u32(uniPacked.length);
fontBin.push(uniPacked);
const fontFile = path.join(dataDir, "font.bin.gz");
fs.writeFileSync(fontFile, zlib.gzipSync(Buffer.concat(fontBin), { level: 9 }));
console.log(`font: bitmap=${sorted.length} unifont=${uniGlyphs.length} unifontBytes=${uniBytes} -> ${path.relative(repo, fontFile)} (${(fs.statSync(fontFile).size / 1024).toFixed(0)} KB)`);

// ---- 4. special 物品模型（可选：--special <special-models.json>） ----
const specialJson = arg("special", process.env.CREATIVE_SPECIAL_JSON);
if (specialJson && fs.existsSync(specialJson)) {
  const { spawnSync } = await import("node:child_process");
  const result = spawnSync(process.execPath, [
    path.join(here, "special.mjs"),
    "--special", specialJson,
    "--data", creativeJson,
    "--out", path.join(dataDir, "special.bin.gz")
  ], { stdio: "inherit" });
  if (result.status !== 0) process.exit(result.status || 1);
} else {
  console.log("special: 跳过（未提供 --special）");
}







