use super::x11::{bounds_of, covers, fullscreen_cover, icons_below, virtual_bounds};
use super::*;

pub(super) fn ensure_watchdog() {
    if WATCHDOG.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        WATCHDOG.store(false, Ordering::SeqCst);
        return;
    };
    if std::thread::Builder::new()
        .name("wallpaper-watch".into())
        .spawn(move || watch(app))
        .is_err()
    {
        WATCHDOG.store(false, Ordering::SeqCst);
    }
}

/// 每秒跟随显示器拓扑，并在前台全屏时暂停解码
fn watch(app: AppHandle) {
    let Ok((conn, screen)) = x11rb::connect(None) else {
        WATCHDOG.store(false, Ordering::SeqCst);
        return;
    };
    let root = conn.setup().roots[screen].root;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let (idle, xids) = {
            let Ok(guard) = engine().lock() else {
                break;
            };
            let xids = guard.hosts.iter().map(|host| host.xid).collect::<Vec<_>>();
            (guard.specs.is_empty(), xids)
        };
        if idle {
            break;
        }
        // GTK 或视频 sink 在映射、重绘后可能恢复默认输入区，持续压回空区域
        for xid in &xids {
            let _ = window::clear_input(&conn, *xid);
        }
        if !xids.is_empty() && icons_below(&conn, root, &xids) {
            window::lower(&conn, root, &xids);
        }
        let cover = fullscreen_cover(&conn, root);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || tick(&handle, cover));
    }
    WATCHDOG.store(false, Ordering::SeqCst);
}

fn tick(app: &AppHandle, cover: Option<Bounds>) {
    let (dirty, next) = {
        let Ok(mut guard) = engine().lock() else {
            return;
        };

        let mut dead = Vec::new();
        guard.hosts.retain(|host| {
            let alive = host.render.alive.load(Ordering::Relaxed)
                && app.get_window(host.window.label()).is_some();
            if !alive {
                let _ = host.render.control.send(render::Command::Stop);
                dead.push(host.spec.device.clone());
            }
            alive
        });
        if !dead.is_empty() {
            guard.specs.retain(|spec| !dead.contains(&spec.device));
        }

        let monitors = desktop::monitors(app);
        let mut next = Vec::new();
        let mut dirty = false;
        for spec in &guard.specs {
            let Some(monitor) = monitors
                .iter()
                .find(|monitor| monitor.device_path == spec.device)
            else {
                dirty = true;
                continue;
            };
            let span = if spec.span.is_some() {
                virtual_bounds(&monitors)
            } else {
                None
            };
            let bounds = bounds_of(monitor);
            if bounds != spec.bounds || span != spec.span {
                dirty = true;
            }
            next.push(Spec {
                bounds,
                scale: monitor.scale_factor,
                span,
                ..spec.clone()
            });
        }
        if next.len() != guard.specs.len() {
            dirty = true;
        }

        for host in &mut guard.hosts {
            let paused = cover.is_some_and(|rect| covers(rect, host.spec.bounds));
            if paused != host.paused {
                host.paused = paused;
                let _ = host.render.control.send(render::Command::Pause(paused));
            }
        }
        (dirty, next)
    };

    if dirty {
        let _ = reconcile(app, next);
    }
}
