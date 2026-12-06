//! 全局热键：按键统一还原左右修饰键，有序序列最多三键，全部松开后匹配并广播动作。
//! 前台窗口属于本进程时钩子让路，由该窗口自己的输入路径处理。

#![allow(non_snake_case)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, Emitter};

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
}

#[cfg(windows)]
use win32::backend_ready;
#[cfg(windows)]
pub use win32::register;

pub(crate) use parse::SequenceState;
use parse::parse_sequence_spec;
#[cfg(windows)]
pub(crate) use win32::{key_from_message, normalized_key, LLKHF_EXTENDED};

pub const EVENT_NAME: &str = "craftsharp-hotkey";
pub const FAILURES_EVENT: &str = "craftsharp-hotkey-failures";
pub(crate) const MAX_SEQUENCE: usize = 3;

mod parse;
#[cfg(windows)]
mod win32;

#[cfg(target_os = "linux")]
mod evdev;
#[cfg(target_os = "linux")]
pub(crate) mod keys;
#[cfg(target_os = "linux")]
mod x11;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModBase {
    Ctrl,
    Shift,
    Alt,
    Win,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ModKey {
    base: ModBase,
    /// Some(true) 左键，Some(false) 右键，None 表示任意一侧
    side: Option<bool>,
}

#[derive(Clone, Copy)]
enum HookKey {
    Mod(ModKey),
    Vk(u32),
}

struct HookBinding {
    spec: String,
    keys: Vec<HookKey>,
}

static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// 每个动作下标当前生效的组合，未设置或解析失败时为 None
static REGISTERED: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
static FAILURES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static APP: OnceLock<AppHandle> = OnceLock::new();

/// 录制暂停时清空，匹配不到任何序列
static HOOK_BINDINGS: Mutex<Vec<HookBinding>> = Mutex::new(Vec::new());
static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
/// 当前按住的虚拟键，用于自动重复抑制与松开判定
static HOOK_DOWN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// 本次按下的顺序序列，最多三键
static HOOK_SEQUENCE: Mutex<Vec<HookKey>> = Mutex::new(Vec::new());
static HOOK_OVERFLOW: AtomicBool = AtomicBool::new(false);

/// Linux 全局监听在后台线程启动，就绪后由监听线程补上首次绑定。
/// Wayland 下合成器不向普通应用转发全局按键，改用直接读取输入设备。
#[cfg(target_os = "linux")]
pub fn register(app: &AppHandle, actions: Vec<String>) {
    let _ = APP.set(app.clone());
    if let Ok(mut pending) = PENDING.lock() {
        *pending = actions;
    }
    let started = if crate::app::wayland_session() {
        evdev::start(app)
    } else {
        x11::start(app)
    };
    if started {
        apply_hotkeys(app);
    }
}

/// 最近一次解析失败的组合，供快捷键页初始化。
pub fn failures() -> Vec<String> {
    FAILURES.lock().map(|list| list.clone()).unwrap_or_default()
}

fn emit_spec(spec: &str) {
    let Some(app) = APP.get() else { return };
    let Ok(registered) = REGISTERED.lock() else {
        return;
    };
    for (index, action) in registered.iter().enumerate() {
        if action.as_deref() == Some(spec) {
            let _ = app.emit(EVENT_NAME, index);
        }
    }
}

/// 原生窗口自己收到按键时，全部松开后按当前绑定广播全局动作
pub(crate) fn dispatch(tap: &[u32], overflow: bool) {
    if overflow || tap.is_empty() {
        return;
    }
    let keys: Vec<HookKey> = tap.iter().map(|vk| hook_key_of(*vk)).collect();
    let specs: Vec<String> = match HOOK_BINDINGS.lock() {
        Ok(bindings) => bindings
            .iter()
            .filter(|binding| binding_matches(binding, &keys))
            .map(|binding| binding.spec.clone())
            .collect(),
        Err(_) => Vec::new(),
    };
    for spec in specs {
        emit_spec(&spec);
    }
}

pub(crate) fn on_hook_down(vk: u32) {
    let fresh = {
        let Ok(mut down) = HOOK_DOWN.lock() else {
            return;
        };
        if down.contains(&vk) {
            return;
        }
        let fresh = down.is_empty();
        down.push(vk);
        fresh
    };

    if fresh {
        if let Ok(mut sequence) = HOOK_SEQUENCE.lock() {
            sequence.clear();
        }
        HOOK_OVERFLOW.store(false, Ordering::SeqCst);
    }

    let Ok(mut sequence) = HOOK_SEQUENCE.lock() else {
        return;
    };
    if sequence.len() >= MAX_SEQUENCE {
        HOOK_OVERFLOW.store(true, Ordering::SeqCst);
        return;
    }
    sequence.push(hook_key_of(vk));
}

pub(crate) fn on_hook_up(vk: u32) {
    let released = {
        let Ok(mut down) = HOOK_DOWN.lock() else {
            return;
        };
        if !down.contains(&vk) {
            return;
        }
        down.retain(|item| *item != vk);
        down.is_empty()
    };

    if !released {
        return;
    }

    let sequence = HOOK_SEQUENCE
        .lock()
        .map(|list| list.clone())
        .unwrap_or_default();
    let overflow = HOOK_OVERFLOW.swap(false, Ordering::SeqCst);

    if !overflow && !sequence.is_empty() {
        let specs: Vec<String> = match HOOK_BINDINGS.lock() {
            Ok(bindings) => bindings
                .iter()
                .filter(|binding| binding_matches(binding, &sequence))
                .map(|binding| binding.spec.clone())
                .collect(),
            Err(_) => Vec::new(),
        };
        for spec in specs {
            emit_spec(&spec);
        }
    }

    if let Ok(mut list) = HOOK_SEQUENCE.lock() {
        list.clear();
    }
}

fn mod_of(vk: u32) -> Option<ModKey> {
    let (base, left) = match vk {
        0xA2 => (ModBase::Ctrl, true),
        0xA3 => (ModBase::Ctrl, false),
        0xA0 => (ModBase::Shift, true),
        0xA1 => (ModBase::Shift, false),
        0xA4 => (ModBase::Alt, true),
        0xA5 => (ModBase::Alt, false),
        0x5B => (ModBase::Win, true),
        0x5C => (ModBase::Win, false),
        0x11 => (ModBase::Ctrl, true),
        0x10 => (ModBase::Shift, true),
        0x12 => (ModBase::Alt, true),
        _ => return None,
    };
    Some(ModKey {
        base,
        side: Some(left),
    })
}

fn hook_key_of(vk: u32) -> HookKey {
    mod_of(vk).map(HookKey::Mod).unwrap_or(HookKey::Vk(vk))
}

fn key_matches(target: &HookKey, actual: &HookKey) -> bool {
    match (target, actual) {
        (HookKey::Mod(target), HookKey::Mod(actual)) => {
            target.base == actual.base && target.side.map_or(true, |side| actual.side == Some(side))
        }
        (HookKey::Vk(target), HookKey::Vk(actual)) => target == actual,
        _ => false,
    }
}

fn binding_matches(binding: &HookBinding, sequence: &[HookKey]) -> bool {
    binding.keys.len() == sequence.len()
        && binding
            .keys
            .iter()
            .zip(sequence)
            .all(|(target, actual)| key_matches(target, actual))
}

#[cfg(target_os = "linux")]
fn backend_ready() -> bool {
    if crate::app::wayland_session() {
        evdev::ready()
    } else {
        x11::ready()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn backend_ready() -> bool {
    false
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn register(_: &AppHandle, _: Vec<String>) {}
pub(crate) fn apply_hotkeys(app: &AppHandle) {
    let actions = PENDING
        .lock()
        .map(|pending| pending.clone())
        .unwrap_or_default();
    let hook_ready = backend_ready();

    let mut bindings: Vec<HookBinding> = Vec::new();
    let mut registered: Vec<Option<String>> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    for action in actions.iter() {
        if action.trim().is_empty() {
            registered.push(None);
            continue;
        }

        if bindings
            .iter()
            .any(|binding| binding.spec == action.as_str())
        {
            registered.push(Some(action.clone()));
            continue;
        }

        match parse_sequence_spec(action) {
            Some(keys) if hook_ready => {
                bindings.push(HookBinding {
                    spec: action.clone(),
                    keys,
                });
                registered.push(Some(action.clone()));
            }
            _ => {
                registered.push(None);
                if !failures.contains(action) {
                    failures.push(action.clone());
                }
            }
        }
    }

    HOOK_ACTIVE.store(!bindings.is_empty(), Ordering::SeqCst);
    if let Ok(mut current) = HOOK_BINDINGS.lock() {
        *current = bindings;
    }
    if let Ok(mut current) = REGISTERED.lock() {
        *current = registered;
    }
    if let Ok(mut current) = FAILURES.lock() {
        *current = failures.clone();
    }
    let _ = app.emit(FAILURES_EVENT, failures);

    reset_hook_state();
}

/// 配置重载时清空序列，并按物理按键重建修饰键，避免录制留下脏状态
fn reset_hook_state() {
    if let Ok(mut sequence) = HOOK_SEQUENCE.lock() {
        sequence.clear();
    }
    HOOK_OVERFLOW.store(false, Ordering::SeqCst);

    #[cfg(windows)]
    {
        let mut down = Vec::new();
        for vk in [0xA0u32, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C] {
            let pressed = (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0;
            if pressed {
                down.push(vk);
            }
        }
        if let Ok(mut current) = HOOK_DOWN.lock() {
            *current = down;
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(mut down) = HOOK_DOWN.lock() {
        down.clear();
    }
}
