use super::protocol::{
    intern, lower, net_workarea, restack, set_atoms, set_below, set_state, translate,
    xft_dpi,
};
use super::*;

impl Host {
    pub fn create(class: &str, title: &str, options: Options, dispatch: fn(Event)) -> Option<Self> {
        let app = APP.get()?.clone();
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        let depth = conn.setup().roots[screen]
            .allowed_depths
            .iter()
            .find(|depth| depth.depth == 32)?;
        let visual = depth
            .visuals
            .iter()
            .find(|visual| visual.class == VisualClass::TRUE_COLOR)?
            .visual_id;

        // 桌面层与浮层面板交给窗口管理器；置顶浮层保持 override-redirect
        let managed = options.desktop || options.panel;

        let win = conn.generate_id().ok()?;
        let colormap = conn.generate_id().ok()?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)
            .ok()?
            .check()
            .ok()?;
        let aux = CreateWindowAux::new()
            // 不设背景：映射与重挂载时服务器不会用背景色抹掉已提交的画面
            .background_pixmap(x11rb::NONE)
            .border_pixel(0)
            .colormap(colormap)
            .override_redirect(if managed { 0 } else { 1 });
        conn.create_window(
            32,
            win,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &aux,
        )
        .ok()?
        .check()
        .ok()?;

        let gc = conn.generate_id().ok()?;
        conn.create_gc(gc, win, &CreateGCAux::new())
            .ok()?
            .check()
            .ok()?;

        set_atoms(
            &conn,
            win,
            class,
            title,
            options.desktop,
            options.panel,
            managed,
            !options.click_through,
        );
        if options.click_through {
            crate::dragdrop::register_helper(win);
        }
        let conn = Arc::new(conn);
        let host = Self {
            conn,
            win,
            gc,
            screen,
            dispatch,
            app,
            click_through: options.click_through,
            managed,
            panel: options.panel,
            band: 0.0,
            size: (1, 1),
            mask: Vec::new(),
            root,
            timers: Mutex::new(HashMap::new()),
        };
        host.apply_input_shape();
        if !managed {
            if options.desktop {
                host.park();
            } else {
                host.raise();
            }
        }
        host.spawn_events();
        host.conn.flush().ok()?;
        Some(host)
    }

    pub fn install_drop(&self, app: &AppHandle, label: &str) {
        crate::dragdrop::install(app, label, self.win, self.conn.clone(), self.root);
    }

    pub fn install_input(&self) {}

    pub fn dpi(&self) -> f32 {
        xft_dpi(&self.conn, self.root).unwrap_or(1.0).max(1.0)
    }

    /// 原版 GUI 缩放
    pub fn gui_scale(&self) -> f32 {
        let area = self.primary_area();
        crate::hud::gui::scale(area.right - area.left, area.bottom - area.top) as f32
    }

    pub fn work_area(&self) -> Area {
        let screen = &self.conn.setup().roots[self.screen];
        if let Some((left, top, width, height)) = net_workarea(&self.conn, self.root) {
            return Area {
                left,
                top,
                right: left + width as i32,
                bottom: top + height as i32,
            };
        }
        Area {
            left: 0,
            top: 0,
            right: screen.width_in_pixels as i32,
            bottom: screen.height_in_pixels as i32,
        }
    }

    pub fn primary_area(&self) -> Area {
        let screen = &self.conn.setup().roots[self.screen];
        Area {
            left: 0,
            top: 0,
            right: screen.width_in_pixels as i32,
            bottom: screen.height_in_pixels as i32,
        }
    }

    pub fn cursor(&self) -> Point {
        self.conn
            .query_pointer(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| Point {
                x: reply.root_x as i32,
                y: reply.root_y as i32,
            })
            .unwrap_or_default()
    }

    pub fn present(&mut self, frame: &Frame, x: i32, y: i32) {
        self.present_pixels(frame.width, frame.height, &frame.pixels, x, y);
    }

    /// 内容不变时只移动窗口，避免重复上传整张位图
    pub fn move_to(&self, x: i32, y: i32) {
        let aux = ConfigureWindowAux::new().x(x).y(y);
        let _ = self.conn.configure_window(self.win, &aux);
        let _ = self.conn.flush();
    }

    pub fn present_pixels(&mut self, width: u32, height: u32, pixels: &[u32], x: i32, y: i32) {
        if width == 0 || height == 0 || pixels.len() < (width * height) as usize {
            return;
        }
        let width = width as u16;
        let height = height as u16;
        if self.size != (width, height) {
            self.size = (width, height);
            self.apply_input_shape();
        }
        let aux = ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .width(width as u32)
            .height(height as u32);
        let _ = self.conn.configure_window(self.win, &aux);
        // SAFETY: 预乘 ARGB 的 u32 与 X11 32 位像素内存布局一致，长度已核对
        let bytes =
            unsafe { std::slice::from_raw_parts(pixels.as_ptr() as *const u8, pixels.len() * 4) };
        {
            let _ = self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.win,
                self.gc,
                width,
                height,
                0,
                0,
                0,
                32,
                bytes,
            );
            let _ = self.conn.flush();
        }
        self.update_input_mask(pixels, width, height);
        let _ = self.conn.flush();
    }

    pub fn set_band(&mut self, band: f32) {
        self.band = band;
    }

    pub fn show(&self) {
        let _ = self.conn.map_window(self.win);
        let _ = self.conn.flush();
        if self.panel {
            // 映射前的初始状态会被 mutter 覆盖，映射后按 EWMH 再声明一次置顶
            set_state(&self.conn, self.root, self.win, true);
            self.raise();
        }
    }

    pub fn hide(&self) {
        let _ = self.conn.unmap_window(self.win);
        let _ = self.conn.flush();
    }

    /// 窗口内容尚未提交时用透明度藏住未初始化的画面
    pub fn set_opacity(&self, value: u32) {
        if let Some(atom) = intern(&self.conn, "_NET_WM_WINDOW_OPACITY") {
            let _ = self.conn.change_property32(
                PropMode::REPLACE,
                self.win,
                atom,
                AtomEnum::CARDINAL,
                &[value],
            );
            let _ = self.conn.flush();
        }
    }

    pub fn park(&self) {
        if self.managed {
            // Wayland 下可交互桌面窗不能带 BELOW 状态，否则收不到指针，改用分页器置底
            if !self.panel && !self.click_through && crate::app::wayland_session() {
                lower(&self.conn, self.root, self.win);
            }
            return;
        }
        let aux = ConfigureWindowAux::new().stack_mode(StackMode::BELOW);
        let _ = self.conn.configure_window(self.win, &aux);
        set_below(&self.conn, self.win, true);
        let _ = self.conn.flush();
    }

    pub fn raise(&self) {
        if self.panel {
            restack(&self.conn, self.root, self.win, 0);
            return;
        }
        if self.managed {
            return;
        }
        let aux = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        let _ = self.conn.configure_window(self.win, &aux);
        set_below(&self.conn, self.win, false);
        let _ = self.conn.flush();
    }

    /// 浮层面板取键盘焦点处理局部快捷键；先经 WM 激活，否则会被焦点策略改回
    pub fn focus(&self) {
        if self.panel {
            if let Some(atom) = intern(&self.conn, "_NET_ACTIVE_WINDOW") {
                let event = ClientMessageEvent::new(32, self.win, atom, [2, 0, 0, 0, 0]);
                let _ = self.conn.send_event(
                    false,
                    self.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    event,
                );
            }
        }
        let _ = self
            .conn
            .set_input_focus(InputFocus::PARENT, self.win, 0u32);
        let _ = self.conn.flush();
    }

    pub fn set_layer(&self, desktop: bool) {
        if desktop {
            self.park();
        } else {
            self.raise();
        }
    }

    pub fn drop_topmost(&self) {
        self.park();
    }

    pub fn capture(&self) {
        let _ = self.conn.grab_pointer(
            false,
            self.win,
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            0u32,
            0u32,
            0u32,
        );
        let _ = self.conn.flush();
    }

    pub fn release(&self) {
        let _ = self.conn.ungrab_pointer(0u32);
        let _ = self.conn.flush();
    }

    pub fn track_leave(&self) {}

    pub fn contains(&self, x: i32, y: i32) -> bool {
        let Some(reply) = self
            .conn
            .translate_coordinates(self.win, self.root, 0, 0)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return false;
        };
        x >= reply.dst_x as i32
            && y >= reply.dst_y as i32
            && x < reply.dst_x as i32 + self.size.0 as i32
            && y < reply.dst_y as i32 + self.size.1 as i32
    }

    pub fn to_client(&self, x: i32, y: i32) -> Point {
        self.conn
            .translate_coordinates(self.root, self.win, x as i16, y as i16)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| Point {
                x: reply.dst_x as i32,
                y: reply.dst_y as i32,
            })
            .unwrap_or_default()
    }

    pub fn to_screen(&self, x: i32, y: i32) -> Point {
        self.conn
            .translate_coordinates(self.win, self.root, x as i16, y as i16)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| Point {
                x: reply.dst_x as i32,
                y: reply.dst_y as i32,
            })
            .unwrap_or_default()
    }

    pub fn timer(&self, id: usize, interval: u32, active: bool) {
        let mut timers = self
            .timers
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !active {
            if let Some(flag) = timers.remove(&id) {
                flag.store(true, Ordering::Relaxed);
            }
            return;
        }
        if timers.contains_key(&id) {
            return;
        }
        let flag = Arc::new(AtomicBool::new(false));
        timers.insert(id, flag.clone());
        let app = self.app.clone();
        let dispatch = self.dispatch;
        std::thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(interval as u64));
                if flag.load(Ordering::Relaxed) {
                    break;
                }
                let app = app.clone();
                let _ = app.run_on_main_thread(move || dispatch(Event::Timer(id)));
            }
        });
    }

    fn apply_input_shape(&self) {
        let rects = if self.click_through {
            Vec::new()
        } else if self.band > 0.0 {
            vec![Rectangle {
                x: 0,
                y: self.band.round() as i16,
                width: self.size.0,
                height: self.size.1.saturating_sub(self.band.round() as u16),
            }]
        } else {
            vec![Rectangle {
                x: 0,
                y: 0,
                width: self.size.0,
                height: self.size.1,
            }]
        };
        let _ = self.conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            self.win,
            0,
            0,
            &rects,
        );
        let _ = self.conn.flush();
    }

    /// 按像素透明度生成输入区域，透明处让给下层窗口
    fn update_input_mask(&mut self, pixels: &[u32], width: u16, height: u16) {
        if self.click_through {
            return;
        }
        let stride = width as usize;
        let top = (self.band.max(0.0).ceil() as usize).min(height as usize);
        let mut rects = Vec::new();
        for y in top..height as usize {
            let row = &pixels[y * stride..(y + 1) * stride];
            let mut x = 0;
            while x < stride {
                while x < stride && row[x] >> 24 == 0 {
                    x += 1;
                }
                if x == stride {
                    break;
                }
                let start = x;
                while x < stride && row[x] >> 24 != 0 {
                    x += 1;
                }
                rects.push(Rectangle {
                    x: start as i16,
                    y: y as i16,
                    width: (x - start) as u16,
                    height: 1,
                });
            }
        }
        let changed = rects.len() != self.mask.len()
            || rects.iter().zip(self.mask.iter()).any(|(next, prev)| {
                next.x != prev.x || next.y != prev.y || next.width != prev.width
            });
        if changed {
            self.mask = rects;
            self.apply_mask();
        }
    }

    fn apply_mask(&self) {
        let _ = self.conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            self.win,
            0,
            0,
            &self.mask,
        );
        let _ = self.conn.flush();
    }

    fn spawn_events(&self) {
        if self.click_through {
            return;
        }
        let Ok((event_conn, _)) = x11rb::connect(None) else {
            return;
        };
        let mask = EventMask::POINTER_MOTION
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW
            | EventMask::KEY_PRESS
            | EventMask::KEY_RELEASE;
        let _ = event_conn.change_window_attributes(
            self.win,
            &x11rb::protocol::xproto::ChangeWindowAttributesAux::new().event_mask(mask),
        );
        let _ = event_conn.flush();
        let app = self.app.clone();
        let dispatch = self.dispatch;
        let win = self.win;
        let root = self.root;
        // 点击会让合成器把普通层窗口提到最前，处理完按键立即压回底部
        let sink =
            !self.click_through && self.managed && !self.panel && crate::app::wayland_session();
        let keys = key_map(&event_conn);
        std::thread::spawn(move || loop {
            let Ok(event) = event_conn.wait_for_event() else {
                break;
            };
            if let XEvent::ButtonPress(event) = &event {
                if event.detail == 1 {
                    // 点击状态栏取得键盘焦点，Esc 或点击别处由窗口管理器收回
                    let _ = event_conn.set_input_focus(InputFocus::PARENT, win, 0u32);
                    let _ = event_conn.flush();
                }
            }
            if sink && matches!(&event, XEvent::ButtonPress(_)) {
                lower(&event_conn, root, win);
            }
            let Some(event) = translate(event, &keys) else {
                continue;
            };
            let app = app.clone();
            let _ = app.run_on_main_thread(move || dispatch(event));
        });
    }
}
