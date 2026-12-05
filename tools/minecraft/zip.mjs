// 最小 zip 读取：列出条目、按需解出内容，不依赖外部工具
import { inflateRawSync } from "node:zlib";

const EOCD = Buffer.from([0x50, 0x4b, 0x05, 0x06]);

export function entries(buffer) {
  const eocd = buffer.lastIndexOf(EOCD);
  if (eocd < 0) throw new Error("不是有效的 zip：缺少中央目录结束标记");
  const count = buffer.readUInt16LE(eocd + 10);
  let offset = buffer.readUInt32LE(eocd + 16);
  if (count === 0xffff || offset === 0xffffffff) throw new Error("暂不支持 zip64");
  const list = [];
  for (let i = 0; i < count; i += 1) {
    const method = buffer.readUInt16LE(offset + 10);
    const compressedSize = buffer.readUInt32LE(offset + 20);
    const size = buffer.readUInt32LE(offset + 24);
    const nameLength = buffer.readUInt16LE(offset + 28);
    const extraLength = buffer.readUInt16LE(offset + 30);
    const commentLength = buffer.readUInt16LE(offset + 32);
    const localOffset = buffer.readUInt32LE(offset + 42);
    const name = buffer.toString("utf8", offset + 46, offset + 46 + nameLength);
    list.push({ name, method, size, compressedSize, localOffset });
    offset += 46 + nameLength + extraLength + commentLength;
  }
  return list;
}

export function read(buffer, entry) {
  const nameLength = buffer.readUInt16LE(entry.localOffset + 26);
  const extraLength = buffer.readUInt16LE(entry.localOffset + 28);
  const start = entry.localOffset + 30 + nameLength + extraLength;
  const data = buffer.subarray(start, start + entry.compressedSize);
  if (entry.method === 0) return data;
  if (entry.method === 8) return inflateRawSync(data);
  throw new Error(`不支持的压缩方式 ${entry.method}：${entry.name}`);
}
