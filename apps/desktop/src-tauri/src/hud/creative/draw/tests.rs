use super::*;
use crate::hud::creative::screen::Input;

fn def(item: &str) -> u16 {
    crate::assets::init_dev_for_tests();
    let data = data::get();
    let item = data.items.iter().position(|id| id == item).expect("item");
    data.stacks
        .iter()
        .position(|stack| stack.item as usize == item)
        .expect("stack") as u16
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

fn render(screen: &Screen, layout: &Layout) -> Frame {
    let mut frame = Frame::new(
        (layout::WINDOW_W * layout.unit()) as u32,
        (layout::WINDOW_H * layout.unit()) as u32,
    );
    render_into(&mut frame, layout, screen);
    frame
}

fn render_into(frame: &mut Frame, layout: &Layout, screen: &Screen) {
    super::render(frame, layout, screen);
}

#[test]
fn drag_preview_renders_slot_icons() {
    let layout = Layout::new(6.0);
    let mut screen = Screen::new(1);
    screen.on_open();
    let inventory = data::get()
        .tabs
        .iter()
        .position(|tab| tab.kind == Kind::Inventory)
        .expect("inventory tab");
    screen.select_tab(inventory, true);
    let planks = def("minecraft:oak_planks");
    screen.menu.carried = Some(ItemStack {
        def: planks,
        count: 9,
    });
    let first = center(layout.main_slot(0));
    let second = center(layout.main_slot(1));
    screen.handle(
        Input::Down {
            x: first.0,
            y: first.1,
            button: 0,
            shift: false,
            ctrl: false,
        },
        &layout,
    );
    screen.handle(
        Input::Move {
            x: first.0,
            y: first.1,
        },
        &layout,
    );
    screen.handle(
        Input::Move {
            x: second.0,
            y: second.1,
        },
        &layout,
    );
    let dragged = render(&screen, &layout);

    // 松开后的最终状态：两格各 4 个（9/2 向下取整）余 1。
    screen.handle(
        Input::Up {
            x: second.0,
            y: second.1,
            button: 0,
            shift: false,
        },
        &layout,
    );
    let released = render(&screen, &layout);

    let count = |frame: &Frame, rect: Rect| -> usize {
        let (x, y) = (rect.x as u32, rect.y as u32);
        let mut total = 0;
        for py in y..(y + rect.h as u32) {
            for px in x..(x + rect.w as u32) {
                if frame.pixels[(py * frame.width + px) as usize] >> 24 > 0 {
                    total += 1;
                }
            }
        }
        total
    };
    let diff = |a: &Frame, b: &Frame, rect: Rect| -> usize {
        let (x, y) = (rect.x as u32, rect.y as u32);
        let mut total = 0;
        for py in y..(y + rect.h as u32) {
            for px in x..(x + rect.w as u32) {
                let index = (py * a.width + px) as usize;
                if a.pixels[index] != b.pixels[index] {
                    total += 1;
                }
            }
        }
        total
    };
    // 拖拽预览槽位应已绘制，且原版会给预览加 50% 白底（与松手后不同）。
    assert!(
        count(&dragged, layout.main_slot(0)) > 0,
        "拖拽时应显示槽位预览"
    );
    assert!(
        count(&dragged, layout.main_slot(1)) > 0,
        "拖拽时应显示槽位预览"
    );
    assert!(
        diff(&dragged, &released, layout.main_slot(0)) > 0,
        "预览应带 50% 白底"
    );
}
