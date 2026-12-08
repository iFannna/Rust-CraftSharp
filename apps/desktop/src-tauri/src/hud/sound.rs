//! 容器音效：后台线程持有默认输出设备，操作成功时异步播放。

use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::hud::random::JavaRandom;

const ENCHANT: [&str; 3] = [
    "minecraft/sounds/block/enchantment_table/enchant1.ogg",
    "minecraft/sounds/block/enchantment_table/enchant2.ogg",
    "minecraft/sounds/block/enchantment_table/enchant3.ogg",
];
const ANVIL: [&str; 1] = ["minecraft/sounds/random/anvil_use.ogg"];
const ANVIL_PLACE: [&str; 1] = ["minecraft/sounds/random/anvil_land.ogg"];
const GRINDSTONE: [&str; 3] = [
    "minecraft/sounds/block/grindstone/grindstone1.ogg",
    "minecraft/sounds/block/grindstone/grindstone2.ogg",
    "minecraft/sounds/block/grindstone/grindstone3.ogg",
];

struct Request {
    bytes: Vec<u8>,
    volume: f32,
    speed: f32,
}

static SENDER: OnceLock<Sender<Request>> = OnceLock::new();

/// 按配置音量播放一次附魔成功音效；音高与原版一致在 0.9-1.0 之间随机
pub fn enchant(volume: u8) {
    play(&ENCHANT, volume);
}

/// 铁砧取结果音效
pub fn anvil(volume: u8) {
    play(&ANVIL, volume);
}

/// 打开铁砧界面时的放置音效
pub fn anvil_place(volume: u8) {
    play(&ANVIL_PLACE, volume);
}

/// 砂轮取结果音效
pub fn grindstone(volume: u8) {
    play(&GRINDSTONE, volume);
}

fn play(variants: &[&str], volume: u8) {
    if volume == 0 {
        return;
    }
    let mut rng = JavaRandom::new(nanos());
    let path = variants[rng.next_int_bound(variants.len() as i32) as usize];
    let Some(bytes) = crate::assets::read(path) else {
        return;
    };
    let _ = sender().send(Request {
        bytes,
        volume: volume.min(100) as f32 / 100.0,
        speed: rng.next_float() * 0.1 + 0.9,
    });
}

fn nanos() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as i64)
        .unwrap_or(0)
}

fn sender() -> &'static Sender<Request> {
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("sound".into())
            .spawn(move || run(rx));
        tx
    })
}

fn run(rx: Receiver<Request>) {
    let Ok(device) = rodio::DeviceSinkBuilder::open_default_sink() else {
        return;
    };
    for request in rx {
        let Ok(player) = rodio::play(device.mixer(), Cursor::new(request.bytes)) else {
            continue;
        };
        player.set_volume(request.volume);
        player.set_speed(request.speed);
        player.detach();
    }
}
