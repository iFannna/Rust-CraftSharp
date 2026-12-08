//! 附魔种子：玩家级状态，跨窗口与重启保持，附魔成功后重掷。

use std::fs;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::hud::random::JavaRandom;

static SEED: AtomicI32 = AtomicI32::new(0);
static INIT: Once = Once::new();

#[derive(Serialize, Deserialize)]
struct SeedFile {
    seed: i32,
}

fn path(app: &AppHandle) -> std::path::PathBuf {
    crate::paths::state(app).join("enchant.json")
}

fn random_seed() -> i32 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos() as i64)
        .unwrap_or(0);
    JavaRandom::new(nanos).next(32)
}

pub fn init(app: &AppHandle) {
    INIT.call_once(|| {
        let file = path(app);
        let seed = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<SeedFile>(&text).ok())
            .map(|value| value.seed)
            .unwrap_or_else(|| {
                let seed = random_seed();
                write(&file, seed);
                seed
            });
        SEED.store(seed, Ordering::Relaxed);
    });
}

pub fn current() -> i32 {
    SEED.load(Ordering::Relaxed)
}

/// 附魔成功后换一批档位，并持久化。
pub fn reroll(app: &AppHandle) -> i32 {
    let seed = random_seed();
    SEED.store(seed, Ordering::Relaxed);
    write(&path(app), seed);
    seed
}

fn write(file: &std::path::Path, seed: i32) {
    if let Ok(text) = serde_json::to_string(&SeedFile { seed }) {
        let _ = fs::write(file, text);
    }
}
