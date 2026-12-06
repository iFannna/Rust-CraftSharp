//! mcblock.top 壁纸列表接口。WinHTTP 原生请求，不引入网络依赖。

use serde::{Deserialize, Serialize};

const API: &str = "https://mcblock.top";
const PAGE_SIZE: u32 = 20;
const MAX_JSON: usize = 4 * 1024 * 1024;
pub const MAX_IMAGE_BYTES: usize = 24 * 1024 * 1024;
/// 动态壁纸视频，4K 片源常见几十到上百 MB
pub const MAX_VIDEO_BYTES: usize = 256 * 1024 * 1024;

/// 列表卡片数据，URL 已补全为绝对地址
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub thumbnail_url: String,
    pub preview_url: String,
    pub resolution: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<Item>,
    pub page: u32,
    pub total_pages: u32,
    pub total: u32,
    pub has_prev: bool,
    pub has_next: bool,
}

#[derive(Deserialize)]
struct Envelope {
    success: bool,
    data: Option<Data>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Data {
    wallpapers: Vec<RawItem>,
    pagination: Pagination,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem {
    id: String,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    thumbnail_url: String,
    preview_url: String,
    #[serde(default)]
    resolution: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    page: u32,
    total_pages: u32,
    total: u32,
    has_prev: bool,
    has_next: bool,
}

/// 公共预览图，服务端上限 1920
pub fn preview_url(id: &str) -> String {
    format!("{API}/api/wallpapers/{id}/preview?size=1920")
}

/// 原图或视频，需要登录会话
pub fn original_url(id: &str) -> String {
    format!("{API}/api/wallpapers/{id}/download?resolution=original")
}

pub fn list(page: u32, kind: &str, sort: &str) -> Result<Page, String> {
    if !matches!(kind, "all" | "static" | "dynamic") {
        return Err("壁纸类型无效".into());
    }
    if !matches!(sort, "latest" | "popular" | "downloads") {
        return Err("排序方式无效".into());
    }

    let mut url = format!(
        "{API}/api/wallpapers?category=desktop&page={}&limit={PAGE_SIZE}&sort={sort}",
        page.max(1)
    );
    if kind != "all" {
        url.push_str("&type=");
        url.push_str(kind);
    }

    let body = download(&url, MAX_JSON, None)?;
    let envelope: Envelope =
        serde_json::from_slice(&body).map_err(|_| "壁纸列表解析失败".to_string())?;
    if !envelope.success {
        return Err(envelope.error.unwrap_or_else(|| "壁纸服务返回失败".into()));
    }
    let data = envelope.data.ok_or_else(|| "壁纸列表为空".to_string())?;
    let pagination = data.pagination;

    let items = data
        .wallpapers
        .into_iter()
        .map(|raw| {
            let kind = if raw.kind == "dynamic" {
                "dynamic"
            } else {
                "static"
            };
            let clean = kind == "static";
            Item {
                thumbnail_url: if clean {
                    super::display::url(&raw.id, "thumb")
                } else {
                    absolute(&raw.thumbnail_url)
                },
                preview_url: if clean {
                    super::display::url(&raw.id, "preview")
                } else {
                    with_size(&absolute(&raw.preview_url), 1920)
                },
                id: raw.id,
                title: raw.title,
                kind: kind.into(),
                resolution: raw.resolution,
            }
        })
        .collect();

    Ok(Page {
        items,
        page: pagination.page,
        total_pages: pagination.total_pages,
        total: pagination.total,
        has_prev: pagination.has_prev,
        has_next: pagination.has_next,
    })
}

/// 下载字节，仅允许 mcblock.top，避免把接口当通用代理
pub fn download(url: &str, limit: usize, cookie: Option<&str>) -> Result<Vec<u8>, String> {
    let url = absolute(url);
    let parsed = parse_url(&url)?;
    if !is_wallpaper_host(parsed.host) {
        return Err("不支持的壁纸地址".into());
    }
    #[cfg(windows)]
    {
        winhttp::get(&parsed, limit, cookie)
    }
    #[cfg(target_os = "linux")]
    {
        linux_http::get(&url, limit, cookie)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (parsed, limit, cookie);
        Err("当前平台未实现".into())
    }
}

pub fn absolute(url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{API}{url}")
    } else {
        format!("{API}/{url}")
    }
}

/// 服务端公共预览上限为 1920，统一收敛尺寸参数，避免无意义的大请求
pub fn with_size(url: &str, size: u32) -> String {
    let Some(base) = url.split('?').next() else {
        return url.to_string();
    };
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or("");
    let mut parts: Vec<String> = query
        .split('&')
        .filter(|part| !part.is_empty() && !part.starts_with("size="))
        .map(str::to_string)
        .collect();
    parts.insert(0, format!("size={size}"));
    format!("{base}?{}", parts.join("&"))
}

fn is_wallpaper_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("mcblock.top") || host.eq_ignore_ascii_case("www.mcblock.top")
}

struct ParsedUrl<'a> {
    secure: bool,
    host: &'a str,
    port: u16,
    path: &'a str,
}

fn parse_url(url: &str) -> Result<ParsedUrl<'_>, String> {
    let (secure, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("壁纸地址无效".into());
    };

    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() => {
            let port = port
                .parse::<u16>()
                .map_err(|_| "壁纸地址端口无效".to_string())?;
            (host, port)
        }
        _ => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err("壁纸地址无效".into());
    }
    Ok(ParsedUrl {
        secure,
        host,
        port,
        path,
    })
}

#[cfg(windows)]
mod winhttp;

#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
mod linux_http;
