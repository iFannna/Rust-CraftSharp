use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

use super::ParsedUrl;

const ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
const SECURE: u32 = 0x0080_0000;
const QUERY_STATUS_CODE: u32 = 19;
const QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const REDIRECT_POLICY: u32 = 66;
const REDIRECT_ALWAYS: u32 = 2;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> isize;
    fn WinHttpConnect(session: isize, server: *const u16, port: u16, reserved: u32) -> isize;
    fn WinHttpOpenRequest(
        connect: isize,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> isize;
    fn WinHttpSetTimeouts(
        handle: isize,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: isize, option: u32, buffer: *const c_void, len: u32) -> i32;
    fn WinHttpSendRequest(
        request: isize,
        headers: *const u16,
        headers_len: u32,
        optional: *const c_void,
        optional_len: u32,
        total_len: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: isize, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: isize,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: isize, buffer: *mut c_void, to_read: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: isize) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: 句柄由 WinHttpOpen/Connect/OpenRequest 返回，只关闭一次
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn failed(step: &str) -> String {
    // SAFETY: 只读取当前线程最后一次错误码
    let code = unsafe { GetLastError() };
    format!("{step}失败（错误 {code}）")
}

pub fn get(url: &ParsedUrl<'_>, limit: usize, cookie: Option<&str>) -> Result<Vec<u8>, String> {
    // SAFETY: 所有句柄都在 Handle 中统一关闭，缓冲区随调用栈存活
    unsafe {
        let agent = wide(concat!("CraftSharp/", env!("CARGO_PKG_VERSION")));
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            ACCESS_TYPE_DEFAULT_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        ));
        if session.0 == 0 {
            return Err(failed("初始化网络"));
        }
        WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 30_000);

        let host = wide(url.host);
        let connect = Handle(WinHttpConnect(session.0, host.as_ptr(), url.port, 0));
        if connect.0 == 0 {
            return Err(failed("连接壁纸服务"));
        }

        let verb = wide("GET");
        let path = wide(url.path);
        let flags = if url.secure { SECURE } else { 0 };
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0 == 0 {
            return Err(failed("创建请求"));
        }

        let policy = REDIRECT_ALWAYS;
        WinHttpSetOption(
            request.0,
            REDIRECT_POLICY,
            &policy as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let headers: Vec<u16> = match cookie {
            Some(value) if !value.is_empty() => {
                format!("Cookie: {value}\r\n").encode_utf16().collect()
            }
            _ => Vec::new(),
        };
        let sent = if headers.is_empty() {
            WinHttpSendRequest(request.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0)
        } else {
            WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                headers.len() as u32,
                std::ptr::null(),
                0,
                0,
                0,
            )
        };
        if sent == 0 {
            return Err(failed("发送请求"));
        }
        if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return Err(failed("读取响应"));
        }

        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            QUERY_STATUS_CODE | QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(failed("读取状态码"));
        }
        if !(200..300).contains(&status) {
            return Err(format!("壁纸服务响应异常（HTTP {status}）"));
        }

        let mut body = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut c_void,
                chunk.len() as u32,
                &mut read,
            ) == 0
            {
                return Err(failed("读取数据"));
            }
            if read == 0 {
                break;
            }
            if body.len() + read as usize > limit {
                return Err("壁纸文件过大".into());
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(body)
    }
}
