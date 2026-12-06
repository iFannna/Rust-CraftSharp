//! X11 动态壁纸：每块屏一个原生桌面窗口，GStreamer 直接解码显示。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Manager, Window};

use hosts::{close_all, close_devices, close_vec};
use x11::{bounds_of, virtual_bounds};
use watch::ensure_watchdog;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window as XWindow};
use x11rb::rust_connection::RustConnection;

use super::super::store::Transform;
use super::super::{desktop, saved, store};

mod hosts;
mod render;
mod watch;
mod window;
mod x11;

pub use super::super::saved::Saved;

pub(super) const X11_REQUIRED: &str = "动态壁纸需要 XWayland 支持";
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Bounds {
    fn width(self) -> i32 {
        self.right - self.left
    }

    fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Spec {
    device: String,
    video: PathBuf,
    bounds: Bounds,
    scale: f64,
    transform: Option<Transform>,
    span: Option<Bounds>,
}

#[derive(Clone)]
struct Host {
    window: Window,
    xid: u32,
    spec: Spec,
    paused: bool,
    render: render::Handle,
}

#[derive(Default)]
struct Engine {
    hosts: Vec<Host>,
    specs: Vec<Spec>,
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
static WATCHDOG: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU32 = AtomicU32::new(0);

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| Mutex::new(Engine::default()))
}

pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// 动态壁纸窗口落在 X11 桌面层；Wayland 会话由 XWayland 承载
fn x11_session() -> Result<(), String> {
    x11rb::connect(None)
        .map(|_| ())
        .map_err(|_| X11_REQUIRED.into())
}

/// 窗口操作统一切到主线程，调用方等待结果
fn run_main<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> T + Send + 'static,
{
    let app = APP.get().ok_or_else(|| "壁纸引擎尚未就绪".to_string())?;
    let (reply, wait) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = reply.send(task(&handle));
    })
    .map_err(|error| format!("壁纸窗口调度失败：{error}"))?;
    wait.recv_timeout(REPLY_TIMEOUT)
        .map_err(|_| "壁纸窗口响应超时".to_string())
}

pub fn apply_monitors(app: &AppHandle, targets: &[(String, PathBuf)]) -> Result<(), String> {
    x11_session()?;
    let targets = targets.to_vec();
    let app = app.clone();
    run_main(move |_| apply_targets(&app, &targets))?
}

pub fn apply_span(app: &AppHandle, video: &PathBuf, transform: Transform) -> Result<(), String> {
    x11_session()?;
    let video = video.clone();
    let app = app.clone();
    run_main(move |_| {
        let monitors = desktop::monitors(&app);
        let span = virtual_bounds(&monitors).ok_or_else(|| "没有可用显示器".to_string())?;
        let specs = monitors
            .iter()
            .map(|monitor| Spec {
                device: monitor.device_path.clone(),
                video: video.clone(),
                bounds: bounds_of(monitor),
                scale: monitor.scale_factor,
                transform: Some(transform),
                span: Some(span),
            })
            .collect();
        reconcile(&app, specs)
    })?
}

fn apply_targets(app: &AppHandle, targets: &[(String, PathBuf)]) -> Result<(), String> {
    let monitors = desktop::monitors(app);
    let mut specs = Vec::new();
    for (device, video) in targets {
        let monitor = monitors
            .iter()
            .find(|monitor| &monitor.device_path == device)
            .ok_or_else(|| format!("显示器不在线：{device}"))?;
        specs.push(Spec {
            device: device.clone(),
            video: video.clone(),
            bounds: bounds_of(monitor),
            scale: monitor.scale_factor,
            transform: None,
            span: None,
        });
    }
    if specs.is_empty() {
        return Err("没有可播放的显示器".into());
    }
    reconcile(app, specs)
}

pub fn stop_all() {
    if APP.get().is_none() {
        return;
    }
    let _ = run_main(|_| close_all());
}

pub fn stop_devices(devices: &[String]) {
    if devices.is_empty() || APP.get().is_none() {
        return;
    }
    let devices = devices.to_vec();
    let _ = run_main(move |_| close_devices(&devices));
}

pub fn remember(app: &AppHandle, items: &[Saved]) {
    saved::save(app, items);
}

pub fn forget(app: &AppHandle) {
    saved::save(app, &[]);
}

pub fn restore(app: &AppHandle) {
    if x11_session().is_err() {
        return;
    }
    let items = saved::load(app);
    if items.is_empty() {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("wallpaper-restore".into())
        .spawn(move || {
            for attempt in 0..20 {
                if attempt > 0 {
                    std::thread::sleep(Duration::from_millis(400));
                }
                let (reply, wait) = mpsc::channel();
                let handle = app.clone();
                let batch = items.clone();
                if app
                    .run_on_main_thread(move || {
                        let _ = reply.send(restore_once(&handle, &batch));
                    })
                    .is_err()
                {
                    return;
                }
                if matches!(wait.recv_timeout(Duration::from_secs(5)), Ok(Ok(true))) {
                    return;
                }
            }
        });
}

fn restore_once(app: &AppHandle, items: &[Saved]) -> Result<bool, String> {
    if x11_session().is_err() {
        return Err(X11_REQUIRED.into());
    }
    let monitors = desktop::monitors(app);
    if monitors.is_empty() {
        return Ok(false);
    }
    let mut specs = Vec::new();
    for item in items {
        let Some(device) = &item.device else {
            continue;
        };
        let Some(monitor) = monitors
            .iter()
            .find(|monitor| &monitor.device_path == device)
        else {
            continue;
        };
        let Some(video) = store::cached_video(app, &item.id) else {
            continue;
        };
        specs.push(Spec {
            device: device.clone(),
            video,
            bounds: bounds_of(monitor),
            scale: monitor.scale_factor,
            transform: item.span.then_some(item.transform).flatten(),
            span: if item.span {
                virtual_bounds(&monitors)
            } else {
                None
            },
        });
    }
    if specs.is_empty() {
        return Ok(false);
    }
    reconcile(app, specs)?;
    Ok(true)
}

/// 复用同屏窗口，拓扑或片源变化时原位更新，只有新屏幕才建窗口
fn reconcile(app: &AppHandle, specs: Vec<Spec>) -> Result<(), String> {
    let mut guard = engine().lock().map_err(|_| "壁纸状态不可用".to_string())?;
    let mut old = guard.hosts.clone();
    let mut created = Vec::new();
    let mut next = Vec::new();
    for spec in &specs {
        if let Some(index) = old.iter().position(|host| host.spec.device == spec.device) {
            let mut host = old.remove(index);
            if let Err(error) = update_host(&mut host, spec) {
                close_vec(&mut created);
                return Err(error);
            }
            host.spec = spec.clone();
            next.push(host);
        } else {
            match create_host(app, spec) {
                Ok(host) => {
                    created.push(host.clone());
                    next.push(host);
                }
                Err(error) => {
                    close_vec(&mut created);
                    return Err(error);
                }
            }
        }
    }
    close_vec(&mut old);
    guard.hosts = next;
    guard.specs = specs;
    drop(guard);
    ensure_watchdog();
    Ok(())
}

fn update_host(host: &mut Host, spec: &Spec) -> Result<(), String> {
    let moved = host.spec.bounds != spec.bounds || host.spec.scale != spec.scale;
    if moved {
        window::place(&host.window, spec.bounds, spec.scale)?;
    }
    if moved
        || host.spec.video != spec.video
        || host.spec.span != spec.span
        || host.spec.transform != spec.transform
    {
        let next = render::RenderSpec::from(spec);
        host.render
            .control
            .send(render::Command::Switch(Box::new(next)))
            .map_err(|_| "壁纸渲染已停止".to_string())?;
    }
    Ok(())
}

fn create_host(app: &AppHandle, spec: &Spec) -> Result<Host, String> {
    let label = format!(
        "wallpaper-video-{}",
        SEQ.fetch_add(1, Ordering::Relaxed) + 1
    );
    let (window, xid) = window::create(app, &label, spec.bounds, spec.scale)?;
    let render = match render::spawn(
        render::RenderSpec::from(spec),
        xid,
        window.clone(),
        app.clone(),
        label,
    ) {
        Ok(render) => render,
        Err(error) => {
            let _ = window.close();
            return Err(error);
        }
    };
    Ok(Host {
        window,
        xid,
        spec: spec.clone(),
        paused: false,
        render,
    })
}
