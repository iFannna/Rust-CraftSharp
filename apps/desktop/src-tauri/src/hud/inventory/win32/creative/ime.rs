//! 搜索框的输入法组合串。

use super::super::*;
use super::input::{finish_input, forward, on_preedit};
use crate::hud::creative::screen::Input;

pub(crate) fn on_ime(state: &mut State, hwnd: w::Hwnd, lparam: isize) {
    let (result, preedit) = super::super::ime::read(hwnd, lparam);
    if let Some(text) = result {
        forward(state, Input::Preedit(None));
        let update = forward(state, Input::Text(text));
        finish_input(state, update, false);
    }
    if let Some(text) = preedit {
        on_preedit(state, Some(text));
    }
}
