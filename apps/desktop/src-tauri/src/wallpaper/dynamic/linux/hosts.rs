use super::*;

pub(super) fn close_all() {
    if let Ok(mut guard) = engine().lock() {
        guard.specs.clear();
        close_vec(&mut guard.hosts);
    }
}

pub(super) fn close_devices(devices: &[String]) {
    let Ok(mut guard) = engine().lock() else {
        return;
    };
    guard.specs.retain(|spec| !devices.contains(&spec.device));
    let mut kept = Vec::new();
    for host in std::mem::take(&mut guard.hosts) {
        if devices.contains(&host.spec.device) {
            let _ = host.render.control.send(render::Command::Stop);
            let _ = host.window.close();
        } else {
            kept.push(host);
        }
    }
    guard.hosts = kept;
}

pub(super) fn close_vec(hosts: &mut Vec<Host>) {
    for host in hosts.drain(..) {
        let _ = host.render.control.send(render::Command::Stop);
        let _ = host.window.close();
    }
}

impl From<&Spec> for render::RenderSpec {
    fn from(spec: &Spec) -> Self {
        Self {
            video: spec.video.clone(),
            bounds: spec.bounds,
            scale: spec.scale,
            span: spec.span,
            transform: spec.transform,
        }
    }
}
