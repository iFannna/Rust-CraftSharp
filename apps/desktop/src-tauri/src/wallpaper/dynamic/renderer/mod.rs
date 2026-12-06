//! Media Foundation 解码 + D3D11 Video Processor 渲染到 WorkerW 子窗口。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{w, Interface, BOOL, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::super::store::{source_rect, Transform};

const VIDEO_STREAM: u32 = -4i32 as u32;
const ALL_STREAMS: u32 = -2i32 as u32;

mod mapping;
mod mf;
mod player;

use player::Player;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub video: PathBuf,
    pub bounds: Bounds,
    pub transform: Option<Transform>,
    pub device: Option<String>,
    /// 拼接模式下整个虚拟桌面的范围，每块屏按自己的窗口裁取对应部分
    pub span: Option<Bounds>,
}

impl Spec {
    pub fn same(&self, other: &Spec) -> bool {
        self.video == other.video
            && self.bounds == other.bounds
            && self.transform == other.transform
            && self.device == other.device
            && self.span == other.span
    }
}

enum Command {
    Switch(Spec, mpsc::Sender<Result<(), String>>),
}

pub struct Handle {
    pub spec: Spec,
    pub stop: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub hwnd: Arc<AtomicIsize>,
    sender: mpsc::Sender<Command>,
    pub thread: std::thread::JoinHandle<()>,
}

/// 在原窗口内切换片源，桌面始终被覆盖
pub fn switch(handle: &Handle, spec: &Spec) -> Result<(), String> {
    let (reply, wait) = mpsc::channel();
    handle
        .sender
        .send(Command::Switch(spec.clone(), reply))
        .map_err(|_| "壁纸实例已失效".to_string())?;
    wait.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "切换视频超时".to_string())?
}

impl Handle {
    pub fn alive(&self) -> bool {
        let raw = self.hwnd.load(Ordering::Relaxed);
        // SAFETY: 句柄值只用于查询窗口是否仍存在
        raw != 0 && unsafe { IsWindow(Some(HWND(raw as *mut _))) }.as_bool()
    }
}

pub fn start(spec: Spec) -> Result<Handle, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let hwnd = Arc::new(AtomicIsize::new(0));
    let (ready_tx, ready_rx) = mpsc::channel();
    let (sender, commands) = mpsc::channel();

    let thread = {
        let stop = stop.clone();
        let paused = paused.clone();
        let hwnd = hwnd.clone();
        let spec = spec.clone();
        std::thread::Builder::new()
            .name("wallpaper-video".into())
            .spawn(move || run(spec, stop, paused, hwnd, ready_tx, commands))
            .map_err(|error| error.to_string())?
    };

    match ready_rx.recv_timeout(Duration::from_secs(8)) {
        Ok(Ok(())) => Ok(Handle {
            spec,
            stop,
            paused,
            hwnd,
            sender,
            thread,
        }),
        Ok(Err(error)) => {
            stop.store(true, Ordering::Relaxed);
            let _ = thread.join();
            Err(error)
        }
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            Err("动态壁纸初始化超时".into())
        }
    }
}

fn run(
    spec: Spec,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    hwnd_slot: Arc<AtomicIsize>,
    ready: mpsc::Sender<Result<(), String>>,
    commands: mpsc::Receiver<Command>,
) {
    // SAFETY: 每个渲染线程独立初始化 COM
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };

    match Player::new(&spec) {
        Ok(player) => {
            hwnd_slot.store(player.surface.hwnd.0 as isize, Ordering::Relaxed);
            player.run(&stop, &paused, ready, commands);
            hwnd_slot.store(0, Ordering::Relaxed);
        }
        Err(error) => {
            let _ = ready.send(Err(error));
        }
    }

    if initialized {
        unsafe { CoUninitialize() };
    }
}
