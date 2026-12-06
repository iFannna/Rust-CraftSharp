use super::*;

/// 预乘 alpha 的 32 位 DIB，像素直接写进 `bits`。
pub struct Dib {
    dc: Hdc,
    bitmap: isize,
    old: isize,
    pub width: u32,
    pub height: u32,
    pub bits: *mut u32,
}

impl Dib {
    pub fn new(width: u32, height: u32) -> Option<Dib> {
        let width = width.max(1) as i32;
        let height = height.max(1) as i32;
        // SAFETY: 全部为创建 DIB 所需的只写参数
        unsafe {
            let screen = GetDC(0);
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(0, screen);
            if dc == 0 {
                return None;
            }

            let info = BitmapInfo {
                header: BitmapInfoHeader {
                    size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    width,
                    height: -height,
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 0,
                    x_pels: 0,
                    y_pels: 0,
                    clr_used: 0,
                    clr_important: 0,
                },
                colors: [0],
            };

            let mut bits: *mut c_void = ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
            if bitmap == 0 || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);

            Some(Dib {
                dc,
                bitmap,
                old,
                width: width as u32,
                height: height as u32,
                bits: bits as *mut u32,
            })
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: 只释放自己创建的 GDI 对象
        unsafe {
            if self.old != 0 {
                SelectObject(self.dc, self.old);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// 位图、位置、尺寸在同一次调用里提交，窗口不存在中间态。
pub fn update_layered(hwnd: Hwnd, dib: &Dib, x: i32, y: i32) {
    let dst = Point { x, y };
    let size = Point {
        x: dib.width as i32,
        y: dib.height as i32,
    };
    let src = Point { x: 0, y: 0 };
    let blend = BlendFunction {
        blend_op: 0,
        blend_flags: 0,
        source_constant_alpha: 255,
        alpha_format: 1,
    };
    // SAFETY: 句柄与缓冲区均有效，生命周期覆盖整次调用
    unsafe {
        UpdateLayeredWindow(hwnd, 0, &dst, &size, dib.dc, &src, 0, &blend, ULW_ALPHA);
    }
}

/// 把帧像素拷进 DIB 后一次提交，避免只提交空位图。
pub fn present(hwnd: Hwnd, frame: &crate::hud::sprite::Frame, dib: &Dib, x: i32, y: i32) {
    if frame.width != dib.width || frame.height != dib.height {
        return;
    }
    // SAFETY: 帧与 DIB 尺寸已核对，像素数量一致
    unsafe {
        std::ptr::copy_nonoverlapping(frame.pixels.as_ptr(), dib.bits, frame.pixels.len());
    }
    update_layered(hwnd, dib, x, y);
}

/// 只把裁剪区内的像素拷进 DIB，并让系统只合成该区域。
/// 局部更新失败时退回整窗提交，保证画面一致。
pub fn present_rect(
    hwnd: Hwnd,
    frame: &crate::hud::sprite::Frame,
    dib: &Dib,
    x: i32,
    y: i32,
    clip: crate::hud::sprite::Clip,
) {
    if frame.width != dib.width || frame.height != dib.height {
        return;
    }
    let left = clip.left.max(0);
    let top = clip.top.max(0);
    let right = clip.right.min(dib.width as i32);
    let bottom = clip.bottom.min(dib.height as i32);
    if right <= left || bottom <= top {
        return;
    }
    let stride = dib.width as usize;
    // SAFETY: 裁剪区已限制在帧与 DIB 的尺寸内
    unsafe {
        for row in top..bottom {
            let offset = (row as usize * stride + left as usize) as isize;
            std::ptr::copy_nonoverlapping(
                frame.pixels.as_ptr().offset(offset),
                dib.bits.offset(offset),
                (right - left) as usize,
            );
        }
    }
    if update_layered_rect(
        hwnd,
        dib,
        x,
        y,
        crate::hud::sprite::Clip {
            left,
            top,
            right,
            bottom,
        },
    ) == 0
    {
        update_layered(hwnd, dib, x, y);
    }
}

fn update_layered_rect(
    hwnd: Hwnd,
    dib: &Dib,
    x: i32,
    y: i32,
    clip: crate::hud::sprite::Clip,
) -> i32 {
    let dst = Point { x, y };
    let size = Point {
        x: dib.width as i32,
        y: dib.height as i32,
    };
    let src = Point { x: 0, y: 0 };
    let blend = BlendFunction {
        blend_op: 0,
        blend_flags: 0,
        source_constant_alpha: 255,
        alpha_format: 1,
    };
    let dirty = Rect {
        left: clip.left,
        top: clip.top,
        right: clip.right,
        bottom: clip.bottom,
    };
    let info = UpdateLayeredWindowInfo {
        size: std::mem::size_of::<UpdateLayeredWindowInfo>() as u32,
        dst: 0,
        dst_point: &dst,
        size_point: &size,
        src: dib.dc,
        src_point: &src,
        key: 0,
        blend: &blend,
        flags: ULW_ALPHA | ULW_EX_NORESIZE,
        dirty: &dirty,
    };
    // SAFETY: 句柄与缓冲区均有效，生命周期覆盖整次调用
    unsafe { UpdateLayeredWindowIndirect(hwnd, &info) }
}
