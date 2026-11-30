//! 最小 ZIP 读写：导入只解 stored / deflate，导出统一用 stored。

use std::io::Read;

/// 单个包最多解出的文件数与总字节数
const MAX_ENTRIES: usize = 64;
const MAX_TOTAL: usize = 24 * 1024 * 1024;

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(offset..offset + 2)?.try_into().ok()?))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

pub fn entries(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if data.len() < 22 {
        return Err("不是有效的 zip 文件".into());
    }
    let eocd = find_eocd(data).ok_or_else(|| "不是有效的 zip 文件".to_owned())?;
    let count = read_u16(data, eocd + 10).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
    let mut offset = read_u32(data, eocd + 16).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
    if count > MAX_ENTRIES {
        return Err(format!("单包最多 {MAX_ENTRIES} 个文件"));
    }

    let mut out = Vec::new();
    let mut total = 0usize;
    for _ in 0..count {
        if read_u32(data, offset) != Some(0x0201_4b50) {
            return Err("zip 目录损坏".into());
        }
        let method = read_u16(data, offset + 10).ok_or_else(|| "zip 目录损坏".to_owned())?;
        let compressed = read_u32(data, offset + 20).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let uncompressed = read_u32(data, offset + 24).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let name_len = read_u16(data, offset + 28).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let extra_len = read_u16(data, offset + 30).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let comment_len = read_u16(data, offset + 32).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let local_offset = read_u32(data, offset + 42).ok_or_else(|| "zip 目录损坏".to_owned())? as usize;
        let name_end = offset + 46 + name_len;
        if name_end > data.len() {
            return Err("zip 目录损坏".into());
        }
        let name = String::from_utf8_lossy(&data[offset + 46..name_end]).replace('\\', "/");
        offset = name_end + extra_len + comment_len;

        if name.ends_with('/') {
            continue;
        }
        if !is_relevant(&name) {
            // 整包常夹带浏览器 PNG、网页版图片，不参与限额与解压
            continue;
        }
        total = total.saturating_add(uncompressed.max(compressed));
        if total > MAX_TOTAL {
            return Err("光标包超过 24MB 限制".into());
        }

        if read_u32(data, local_offset) != Some(0x0403_4b50) {
            return Err("zip 文件损坏".into());
        }
        let local_name_len = read_u16(data, local_offset + 26).ok_or_else(|| "zip 文件损坏".to_owned())? as usize;
        let local_extra_len = read_u16(data, local_offset + 28).ok_or_else(|| "zip 文件损坏".to_owned())? as usize;
        let start = local_offset + 30 + local_name_len + local_extra_len;
        let end = start.checked_add(compressed).ok_or_else(|| "zip 文件损坏".to_owned())?;
        if end > data.len() {
            return Err("zip 文件损坏".into());
        }
        let raw = &data[start..end];

        let bytes = match method {
            0 => raw.to_vec(),
            8 => {
                let decoder = flate2::read::DeflateDecoder::new(raw);
                let mut limited = decoder.take(MAX_TOTAL as u64);
                let mut buffer = Vec::with_capacity(uncompressed.min(MAX_TOTAL));
                limited
                    .read_to_end(&mut buffer)
                    .map_err(|error| format!("解压失败：{error}"))?;
                buffer
            }
            other => return Err(format!("不支持的压缩方式：{other}")),
        };
        if out.len() >= MAX_ENTRIES {
            return Err(format!("单包最多 {MAX_ENTRIES} 个文件"));
        }
        out.push((name, bytes));
    }
    Ok(out)
}

fn is_relevant(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".cur") || lower.ends_with(".ani") || lower.ends_with(".inf")
}

/// 以 stored 方式写出 ZIP；光标文件很小，无需压缩
pub fn write_stored(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut central = Vec::new();
    let mut count = 0u16;

    for (name, data) in files {
        let name = name.replace('\\', "/");
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let offset = body.len() as u32;

        body.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        body.extend_from_slice(&20u16.to_le_bytes());
        body.extend_from_slice(&0x0800u16.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&0x21u16.to_le_bytes());
        body.extend_from_slice(&crc.to_le_bytes());
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(name_bytes);
        body.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
        count += 1;
    }

    let central_offset = body.len() as u32;
    let central_size = central.len() as u32;
    let mut out = body;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    let signature = [0x50u8, 0x4b, 0x05, 0x06];
    let start = data.len().saturating_sub(22 + 0xffff);
    (start..=data.len().saturating_sub(22))
        .rev()
        .find(|&index| data.get(index..index + 4) == Some(&signature))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个只含一个 stored 条目的最小 zip
    fn stored_zip(name: &str, content: &[u8]) -> Vec<u8> {
        let mut local = Vec::new();
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u32.to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name.as_bytes());
        local.extend_from_slice(content);

        let mut central = Vec::new();
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(name.as_bytes());

        let mut zip = Vec::new();
        zip.extend_from_slice(&local);
        let cd_offset = zip.len() as u32;
        zip.extend_from_slice(&central);
        let cd_size = central.len() as u32;
        zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&cd_size.to_le_bytes());
        zip.extend_from_slice(&cd_offset.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip
    }

    #[test]
    fn reads_single_entry() {
        let zip = stored_zip("arrow.cur", b"cursor-bytes");
        let files = entries(&zip).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "arrow.cur");
        assert_eq!(files[0].1, b"cursor-bytes");
    }

    #[test]
    fn rejects_non_zip() {
        assert!(entries(b"not a zip").is_err());
    }

    #[test]
    fn only_counts_cursor_files() {
        assert!(is_relevant("arrow.cur"));
        assert!(is_relevant("busy.ani"));
        assert!(is_relevant("install.inf"));
        assert!(!is_relevant("preview.png"));
        assert!(!is_relevant("chrome/cursor.css"));
    }

    #[test]
    fn writes_and_reads_stored_zip() {
        let files = vec![
            ("manifest.json".to_string(), br#"{"name":"x"}"#.to_vec()),
            ("arrow.cur".to_string(), b"cursor-bytes".to_vec()),
            ("hand.ani".to_string(), b"animated".to_vec()),
        ];
        let zip = write_stored(&files);
        let read = entries(&zip).unwrap();
        assert_eq!(read.len(), 2, "manifest 不属于光标文件，读取时跳过");
        assert_eq!(read[0].0, "arrow.cur");
        assert_eq!(read[0].1, b"cursor-bytes");
        assert_eq!(read[1].0, "hand.ani");
    }
}
