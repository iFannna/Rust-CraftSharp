use super::*;


pub(super) fn parse_sequence_spec(spec: &str) -> Option<Vec<HookKey>> {
    let parts: Vec<&str> = spec
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() || parts.len() > MAX_SEQUENCE {
        return None;
    }

    parts
        .iter()
        .map(|part| match parse_modifier(part) {
            Some(modifier) => Some(HookKey::Mod(modifier)),
            None => Some(HookKey::Vk(virtual_key(part)?)),
        })
        .collect()
}

fn parse_modifier(part: &str) -> Option<ModKey> {
    let lower = part.to_ascii_lowercase();
    let (side, name) = if let Some(rest) = lower.strip_prefix('l') {
        (Some(true), rest)
    } else if let Some(rest) = lower.strip_prefix('r') {
        (Some(false), rest)
    } else {
        (None, lower.as_str())
    };

    let base = match name {
        "ctrl" | "control" => ModBase::Ctrl,
        "shift" => ModBase::Shift,
        "alt" => ModBase::Alt,
        "win" | "super" | "meta" => ModBase::Win,
        _ => return None,
    };

    Some(ModKey { base, side })
}

/// 原生窗口内的局部序列：松开任一键结束当前序列
pub(crate) struct SequenceState {
    down: Vec<u32>,
    keys: Vec<u32>,
    /// 本次按下的完整顺序，松开后仍保留到全部松开再判定
    tap: Vec<u32>,
    overflow: bool,
    tap_overflow: bool,
    fired: bool,
}

impl SequenceState {
    pub const fn new() -> Self {
        Self {
            down: Vec::new(),
            keys: Vec::new(),
            tap: Vec::new(),
            overflow: false,
            tap_overflow: false,
            fired: false,
        }
    }

    /// 返回是否为新按下的键；自动重复返回 false，但仍可继续触发按住动作
    pub fn press(&mut self, vk: u32) -> bool {
        if self.down.contains(&vk) {
            return false;
        }
        if self.down.is_empty() {
            self.keys.clear();
            self.tap.clear();
            self.overflow = false;
            self.tap_overflow = false;
            self.fired = false;
        }
        self.down.push(vk);
        if self.keys.len() < MAX_SEQUENCE {
            self.keys.push(vk);
        } else {
            self.overflow = true;
        }
        if self.tap.len() < MAX_SEQUENCE {
            self.tap.push(vk);
        } else {
            self.tap_overflow = true;
        }
        true
    }

    /// 松开任一键即结束当前序列，按住动作随之停止
    pub fn release(&mut self, vk: u32) {
        if !self.down.contains(&vk) {
            return;
        }
        self.down.retain(|item| *item != vk);
        self.keys.clear();
        self.overflow = false;
        self.fired = false;
    }

    pub fn matches(&self, spec: &str) -> bool {
        !self.overflow && sequence_matches(spec, &self.keys)
    }

    pub fn tap(&self) -> &[u32] {
        &self.tap
    }

    pub fn tap_overflow(&self) -> bool {
        self.tap_overflow
    }

    pub fn is_empty(&self) -> bool {
        self.down.is_empty()
    }

    pub fn fired(&self) -> bool {
        self.fired
    }

    pub fn mark_fired(&mut self) {
        self.fired = true;
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// 局部快捷键：按顺序比较按下序列；绑定没有侧别时任意一侧都算
pub(crate) fn sequence_matches(spec: &str, pressed: &[u32]) -> bool {
    let Some(binding) = parse_sequence_spec(spec) else {
        return false;
    };
    binding.len() == pressed.len()
        && binding
            .iter()
            .zip(pressed)
            .all(|(target, vk)| key_matches(target, &hook_key_of(*vk)))
}

pub(crate) fn virtual_key(key: &str) -> Option<u32> {
    let upper = key.to_ascii_uppercase();

    if upper.len() == 1 {
        let ch = upper.chars().next()?;
        if ch.is_ascii_alphanumeric() {
            return Some(ch as u32);
        }
    }

    if let Some(number) = upper.strip_prefix('F') {
        if let Ok(index) = number.parse::<u32>() {
            if (1..=24).contains(&index) {
                return Some(0x70 + index - 1);
            }
        }
    }

    if let Some(number) = upper.strip_prefix("NUM") {
        if let Ok(index) = number.parse::<u32>() {
            if index <= 9 {
                return Some(0x60 + index);
            }
        }
    }

    match upper.as_str() {
        "SPACE" => Some(0x20),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" | "NUMENTER" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "BACKSPACE" => Some(0x08),
        "MINUS" | "-" => Some(0xBD),
        "EQUAL" | "=" => Some(0xBB),
        "BACKQUOTE" | "`" => Some(0xC0),
        "BRACKETLEFT" | "[" => Some(0xDB),
        "BRACKETRIGHT" | "]" => Some(0xDD),
        "BACKSLASH" | "\\" => Some(0xDC),
        "SEMICOLON" | ";" => Some(0xBA),
        "QUOTE" | "'" => Some(0xDE),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "." => Some(0xBE),
        "SLASH" | "/" => Some(0xBF),
        "NUMPLUS" => Some(0x6B),
        "NUMMINUS" => Some(0x6D),
        "NUMMULTIPLY" => Some(0x6A),
        "NUMDIVIDE" => Some(0x6F),
        "NUMDECIMAL" => Some(0x6E),
        "NUMEQUAL" => Some(0x92),
        "NUMCOMMA" => Some(0x6E),
        "CAPSLOCK" => Some(0x14),
        "NUMLOCK" => Some(0x90),
        "SCROLLLOCK" => Some(0x91),
        "PRINTSCREEN" => Some(0x2C),
        "PAUSE" => Some(0x13),
        "CONTEXTMENU" => Some(0x5D),
        "VOLUMEMUTE" => Some(0xAD),
        "VOLUMEDOWN" => Some(0xAE),
        "VOLUMEUP" => Some(0xAF),
        "MEDIATRACKNEXT" => Some(0xB0),
        "MEDIATRACKPREVIOUS" => Some(0xB1),
        "MEDIASTOP" => Some(0xB2),
        "MEDIAPLAYPAUSE" => Some(0xB3),
        "LAUNCHMAIL" => Some(0xB4),
        "LAUNCHMEDIAPLAYER" => Some(0xB5),
        "LAUNCHAPP1" => Some(0xB6),
        "LAUNCHAPP2" => Some(0xB7),
        "BROWSERBACK" => Some(0xA6),
        "BROWSERFORWARD" => Some(0xA7),
        "BROWSERREFRESH" => Some(0xA8),
        "BROWSERSTOP" => Some(0xA9),
        "BROWSERSEARCH" => Some(0xAA),
        "BROWSERFAVORITES" => Some(0xAB),
        "BROWSERHOME" => Some(0xAC),
        "INTLBACKSLASH" => Some(0xE2),
        "INTLRO" => Some(0xC1),
        "INTLYEN" => Some(0xDC),
        "CONVERT" => Some(0x1C),
        "NONCONVERT" => Some(0x1D),
        "KANAMODE" => Some(0x15),
        "LANG1" => Some(0x94),
        "LANG2" => Some(0x95),
        "LANG3" => Some(0x96),
        "LANG4" => Some(0x97),
        "LANG5" => Some(0x98),
        "HELP" => Some(0x2F),
        "SELECT" => Some(0x29),
        "CLEAR" => Some(0x0C),
        "EXECUTE" => Some(0x2B),
        "SLEEP" => Some(0x5F),
        "POWER" => Some(0x5E),
        "WAKEUP" => Some(0x5F),
        _ => None,
    }
}
