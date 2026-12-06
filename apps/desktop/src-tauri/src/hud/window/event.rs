use super::animation::tick_anim;
use super::icons::refresh_icons;
use super::*;

pub(super) fn dispatch(event: Event) {
    with_state(|state| match event {
        Event::Move(x, y) => input::on_move(state, x, y),
        Event::Leave => input::on_leave(state),
        Event::HoverClear => input::clear_hover(state),
        Event::Down(x, y) => input::on_down(state, x, y),
        Event::Up(x, y) => input::on_up(state, x, y),
        Event::Menu(x, y) => input::on_menu(state, x, y),
        Event::Wheel(delta) => input::on_wheel(state, delta),
        Event::KeyDown(key) => {
            input::on_key(state, key);
        }
        Event::KeyUp(key) => input::on_key_up(key),
        Event::CaptureLost => input::on_capture_lost(state),
        Event::Timer(id) => {
            if id == TIMER_ANIM {
                tick_anim(state);
            } else if id == TIMER_SLOT {
                refresh_icons(state);
            }
        }
        Event::DpiChanged => {
            refresh_icons(state);
            render(state);
        }
    });
}
