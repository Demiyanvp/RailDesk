//! "Ghost" cursor of the operator drawn on the host screen.
//!
//! When the peer does not hold control (view/hint mode, revoked
//! permission, or control reclaimed by the host user), the peer's mouse
//! movements are not injected into the host desktop. Instead they can
//! be visualised with this small semi-transparent, click-through arrow
//! so the host user sees where the operator is pointing.
//!
//! A single overlay window is shared by all connections; the most
//! recent position wins. The overlay hides automatically after a
//! period without updates. Implementation per platform:
//! - Windows: layered window (`UpdateLayeredWindow`) with a premultiplied
//!   alpha arrow bitmap, `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`.
//! - Linux/X11: override-redirect XCB window clipped to an arrow shape
//!   (XCB-Shape), 32-bit ARGB visual when available.
//! - macOS: borderless transparent `NSWindow` (`ignoresMouseEvents`).
//! - other platforms: no-op.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(any(windows, target_os = "linux"))]
use std::sync::Arc;

const OVERLAY_SIZE: i32 = 32;
const STALE_TIMEOUT: Duration = Duration::from_millis(2500);

/// Arrow polygon in a 32x32 box, y pointing down, tip at the top-left.
const ARROW_POINTS: [(f64, f64); 7] = [
    (3.0, 2.0),
    (3.0, 23.0),
    (10.0, 16.0),
    (14.0, 26.0),
    (18.0, 24.0),
    (14.0, 14.0),
    (24.0, 14.0),
];

#[derive(Debug, Clone, Copy)]
enum Cmd {
    Show { conn_id: i32, x: i32, y: i32 },
    Hide { conn_id: i32 },
}

fn point_in_polygon(points: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = points.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn shrunk_arrow() -> [(f64, f64); 7] {
    // Scale towards the centroid to obtain an inner polygon used for
    // the border pass on Windows.
    let (cx, cy) = (12.0, 15.0);
    let mut out = [(0.0, 0.0); 7];
    for (i, &(x, y)) in ARROW_POINTS.iter().enumerate() {
        out[i] = (cx + (x - cx) * 0.86, cy + (y - cy) * 0.86);
    }
    out
}

/// Show (or move) the ghost cursor for `conn_id` at host coordinates.
pub fn show_operator_cursor(conn_id: i32, x: i32, y: i32) {
    #[cfg(any(windows, target_os = "linux"))]
    {
        if let Some(tx) = ensure_sender() {
            let _ = tx.send(Cmd::Show { conn_id, x, y });
        }
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::show(conn_id, x, y);
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (conn_id, x, y);
    }
}

/// Hide the ghost cursor if it is currently shown for `conn_id`.
pub fn hide_operator_cursor(conn_id: i32) {
    #[cfg(any(windows, target_os = "linux"))]
    {
        if let Some(tx) = ensure_sender() {
            let _ = tx.send(Cmd::Hide { conn_id });
        }
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::hide(conn_id);
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = conn_id;
    }
}

// ---------------------------------------------------------------------------
// Command channel + platform thread (Windows / Linux).
// ---------------------------------------------------------------------------

#[cfg(any(windows, target_os = "linux"))]
lazy_static::lazy_static! {
    static ref TX: Arc<Mutex<Option<mpsc::Sender<Cmd>>>> =
        Arc::new(Mutex::new(None));
}

#[cfg(any(windows, target_os = "linux"))]
fn ensure_sender() -> Option<mpsc::Sender<Cmd>> {
    let mut guard = TX.lock().unwrap();
    if let Some(tx) = &*guard {
        return Some(tx.clone());
    }
    let (tx, rx) = mpsc::channel::<Cmd>();
    #[cfg(windows)]
    std::thread::spawn({
        let tx_holder = TX.clone();
        move || {
            windows_impl::run(rx);
            *tx_holder.lock().unwrap() = None;
        }
    });
    #[cfg(target_os = "linux")]
    std::thread::spawn({
        let tx_holder = TX.clone();
        move || {
            linux_impl::run(rx);
            *tx_holder.lock().unwrap() = None;
        }
    });
    *guard = Some(tx.clone());
    Some(tx)
}

// ---------------------------------------------------------------------------
// Windows implementation.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod windows_impl {
    use super::{Cmd, ARROW_POINTS, OVERLAY_SIZE, STALE_TIMEOUT};
    use std::mem;
    use std::os::raw::c_void;
    use std::time::{Duration, Instant};
    use winapi::shared::minwindef::{BOOL, DWORD, HINSTANCE, LPARAM, LRESULT, UINT, WPARAM};
    use winapi::shared::windef::{
        COLORREF, HBITMAP, HBRUSH, HCURSOR, HDC, HGDIOBJ, HICON, HMENU, HWND, POINT, SIZE,
    };
    use winapi::um::libloaderapi::GetModuleHandleW;
    use winapi::um::wingdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    };
    use winapi::um::winuser::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetDC, ReleaseDC, RegisterClassExW,
        ShowWindow, UpdateLayeredWindow, WNDCLASSEXW, SW_HIDE,
        SW_SHOWNOACTIVATE, ULW_ALPHA, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Overlay {
        hwnd: HWND,
        mem_dc: HDC,
        bitmap: HBITMAP,
    }

    impl Overlay {
        unsafe fn create() -> Option<Self> {
            let class_name = wide("RailDeskOperatorCursor");
            let mut wc: WNDCLASSEXW = mem::zeroed();
            wc.cbSize = mem::size_of::<WNDCLASSEXW>() as UINT;
            wc.style = 0;
            wc.lpfnWndProc = Some(wnd_proc as WndProc);
            wc.hInstance = GetModuleHandleW(std::ptr::null());
            wc.hIcon = std::ptr::null_mut();
            wc.hCursor = std::ptr::null_mut();
            wc.hbrBackground = std::ptr::null_mut();
            wc.lpszMenuName = std::ptr::null();
            wc.lpszClassName = class_name.as_ptr();
            wc.hIconSm = std::ptr::null_mut();
            // ERROR_CLASS_ALREADY_EXISTS (1410) is fine.
            RegisterClassExW(&wc);

            let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                -100,
                -100,
                OVERLAY_SIZE,
                OVERLAY_SIZE,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                hbb_common::log::warn!(
                    "operator cursor: CreateWindowExW failed: {}",
                    std::io::Error::last_os_error()
                );
                return None;
            }

            let dc = GetDC(hwnd);
            let mem_dc = CreateCompatibleDC(dc);
            if mem_dc.is_null() {
                ReleaseDC(hwnd, dc);
                DestroyWindow(hwnd);
                return None;
            }

            let mut bmi: BITMAPINFO = mem::zeroed();
            bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as DWORD;
            bmi.bmiHeader.biWidth = OVERLAY_SIZE;
            bmi.bmiHeader.biHeight = -OVERLAY_SIZE; // top-down
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut winapi::ctypes::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &bmi as *const BITMAPINFO,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            ReleaseDC(hwnd, dc);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                DestroyWindow(hwnd);
                return None;
            }
            draw_arrow(bits as *mut u8);
            SelectObject(mem_dc, bitmap as HGDIOBJ);
            Some(Self {
                hwnd,
                mem_dc,
                bitmap,
            })
        }

        unsafe fn show(&self, x: i32, y: i32) {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let mut dst_point: POINT = POINT { x, y };
            let mut size = SIZE {
                cx: OVERLAY_SIZE,
                cy: OVERLAY_SIZE,
            };
            let mut src = POINT { x: 0, y: 0 };
            let mut blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                self.hwnd,
                std::ptr::null_mut(),
                &mut dst_point,
                &mut size,
                self.mem_dc,
                &mut src,
                0 as COLORREF,
                &mut blend,
                ULW_ALPHA,
            );
        }

        unsafe fn hide(&self) {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            unsafe {
                DeleteDC(self.mem_dc);
                DeleteObject(self.bitmap as HGDIOBJ);
                DestroyWindow(self.hwnd);
            }
        }
    }

    fn draw_arrow(bits: *mut u8) {
        // Premultiplied BGRA, rendered with 3x3 supersampling for smooth
        // edges. Layers (back to front): soft shadow (offset outer
        // polygon), dark border (outer minus inner), warm orange
        // vertical gradient fill (lighter at the tip).
        let inner = super::shrunk_arrow();
        let shadow: Vec<(f64, f64)> =
            ARROW_POINTS.iter().map(|&(x, y)| (x + 1.5, y + 2.0)).collect();
        let size = OVERLAY_SIZE as usize;
        const SAMPLES: [f64; 3] = [0.25, 0.5, 0.75];
        for row in 0..size {
            let t = row as f64 / (size.saturating_sub(1).max(1) as f64);
            let fill_r = 255.0 + (241.0 - 255.0) * t;
            let fill_g = 176.0 + (124.0 - 176.0) * t;
            let fill_b = 66.0 + (24.0 - 66.0) * t;
            for col in 0..size {
                let (mut c_fill, mut c_border, mut c_shadow) = (0u32, 0u32, 0u32);
                for &oy in &SAMPLES {
                    for &ox in &SAMPLES {
                        let px = col as f64 + ox;
                        let py = row as f64 + oy;
                        if super::point_in_polygon(&inner, px, py) {
                            c_fill += 1;
                        } else if super::point_in_polygon(&ARROW_POINTS, px, py) {
                            c_border += 1;
                        } else if super::point_in_polygon(&shadow, px, py) {
                            c_shadow += 1;
                        }
                    }
                }
                let layers = [
                    (0.0, 0.0, 0.0, c_shadow as f64 / 9.0 * 0.30),
                    (26.0, 24.0, 22.0, c_border as f64 / 9.0),
                    (fill_r, fill_g, fill_b, c_fill as f64 / 9.0 * 0.96),
                ];
                let (mut out_r, mut out_g, mut out_b, mut out_a) =
                    (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                for (r, g, b, a) in layers {
                    let w = a * (1.0 - out_a);
                    out_r += r * w;
                    out_g += g * w;
                    out_b += b * w;
                    out_a += w;
                }
                let idx = (row * size + col) * 4;
                let to_byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
                unsafe {
                    *bits.add(idx) = to_byte(out_b);
                    *bits.add(idx + 1) = to_byte(out_g);
                    *bits.add(idx + 2) = to_byte(out_r);
                    *bits.add(idx + 3) = to_byte(out_a * 255.0);
                }
            }
        }
        let _ = BOOL::default();
    }

    pub(super) fn run(rx: std::sync::mpsc::Receiver<Cmd>) {
        let mut overlay: Option<Overlay> = None;
        let mut current_conn: i32 = -1;
        let mut last_seen: Option<Instant> = None;
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(Cmd::Show { conn_id, x, y }) => {
                    if overlay.is_none() {
                        overlay = unsafe { Overlay::create() };
                        if overlay.is_none() {
                            hbb_common::log::warn!(
                                "operator cursor: failed to create overlay window"
                            );
                            return;
                        }
                    }
                    if let Some(ov) = &overlay {
                        unsafe { ov.show(x, y) };
                    }
                    current_conn = conn_id;
                    last_seen = Some(Instant::now());
                }
                Ok(Cmd::Hide { conn_id }) => {
                    if conn_id == current_conn {
                        if let Some(ov) = &overlay {
                            unsafe { ov.hide() };
                        }
                        current_conn = -1;
                        last_seen = None;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(t) = last_seen {
                        if t.elapsed() > STALE_TIMEOUT {
                            if let Some(ov) = &overlay {
                                unsafe { ov.hide() };
                            }
                            current_conn = -1;
                            last_seen = None;
                        }
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Linux (X11/XCB) implementation.
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{Cmd, OVERLAY_SIZE, STALE_TIMEOUT};
    use hbb_common::log;
    use std::ffi::c_void;
    use std::os::raw::c_int;
    use std::time::{Duration, Instant};

    type xcb_connection_t = c_void;
    type xcb_window_t = u32;
    type xcb_colormap_t = u32;
    type xcb_visualid_t = u32;
    type xcb_pixmap_t = u32;
    type xcb_gcontext_t = u32;
    type xcb_drawable_t = u32;

    #[repr(C)]
    struct xcb_void_cookie_t {
        sequence: u32,
    }

    #[repr(C)]
    struct xcb_screen_t {
        root: xcb_window_t,
        default_colormap: xcb_colormap_t,
        white_pixel: u32,
        black_pixel: u32,
        current_input_masks: u32,
        width_in_pixels: u16,
        height_in_pixels: u16,
        width_in_millimeters: u16,
        height_in_millimeters: u16,
        min_installed_maps: u16,
        max_installed_maps: u16,
        root_visual: xcb_visualid_t,
        backing_stores: u8,
        save_unders: u8,
        root_depth: u8,
        allowed_depths_len: u8,
    }

    #[repr(C)]
    struct xcb_screen_iterator_t {
        data: *const xcb_screen_t,
        rem: c_int,
        index: c_int,
    }

    #[repr(C)]
    struct xcb_depth_t {
        depth: u8,
        pad1: u8,
        visuals_len: u16,
        pad2: u32,
    }

    #[repr(C)]
    struct xcb_depth_iterator_t {
        data: *const xcb_depth_t,
        rem: c_int,
        index: c_int,
    }

    #[repr(C)]
    struct xcb_visualtype_t {
        visual_id: xcb_visualid_t,
        class: u8,
        bits_per_rgb_value: u8,
        colormap_entries: u16,
        red_mask: u32,
        green_mask: u32,
        blue_mask: u32,
        pad: u32,
    }

    #[repr(C)]
    struct xcb_visualtype_iterator_t {
        data: *const xcb_visualtype_t,
        rem: c_int,
        index: c_int,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct xcb_point_t {
        x: i16,
        y: i16,
    }

    #[link(name = "xcb")]
    extern "C" {
        fn xcb_connect(displayname: *const i8, screenp: *mut c_int) -> *mut xcb_connection_t;
        fn xcb_disconnect(c: *mut xcb_connection_t);
        fn xcb_connection_has_error(c: *mut xcb_connection_t) -> c_int;
        fn xcb_get_setup(c: *mut xcb_connection_t) -> *const c_void;
        fn xcb_setup_roots_iterator(setup: *const c_void) -> xcb_screen_iterator_t;
        fn xcb_screen_allowed_depths_iterator(screen: *const xcb_screen_t) -> xcb_depth_iterator_t;
        fn xcb_depth_visuals_iterator(depth: *const xcb_depth_t) -> xcb_visualtype_iterator_t;
        fn xcb_depth_next(i: *mut xcb_depth_iterator_t);
        fn xcb_visualtype_next(i: *mut xcb_visualtype_iterator_t);
        fn xcb_generate_id(c: *mut xcb_connection_t) -> u32;
        fn xcb_create_colormap(
            c: *mut xcb_connection_t,
            alloc: u8,
            mid: xcb_colormap_t,
            window: xcb_window_t,
            visual: xcb_visualid_t,
        ) -> xcb_void_cookie_t;
        fn xcb_create_window(
            c: *mut xcb_connection_t,
            depth: u8,
            wid: xcb_window_t,
            parent: xcb_window_t,
            x: i16,
            y: i16,
            width: u16,
            height: u16,
            border_width: u16,
            class: u16,
            visual: xcb_visualid_t,
            value_mask: u32,
            value_list: *const c_void,
        ) -> xcb_void_cookie_t;
        fn xcb_create_gc(
            c: *mut xcb_connection_t,
            cid: xcb_gcontext_t,
            drawable: xcb_drawable_t,
            value_mask: u32,
            value_list: *const c_void,
        ) -> xcb_void_cookie_t;
        fn xcb_create_pixmap(
            c: *mut xcb_connection_t,
            depth: u8,
            pid: xcb_pixmap_t,
            drawable: xcb_drawable_t,
            width: u16,
            height: u16,
        ) -> xcb_void_cookie_t;
        fn xcb_fill_poly(
            c: *mut xcb_connection_t,
            drawable: xcb_drawable_t,
            gc: xcb_gcontext_t,
            shape: u8,
            coordinate_mode: u8,
            points_len: u32,
            points: *const xcb_point_t,
        ) -> xcb_void_cookie_t;
        fn xcb_configure_window(
            c: *mut xcb_connection_t,
            window: xcb_window_t,
            value_mask: u16,
            value_list: *const c_void,
        ) -> xcb_void_cookie_t;
        fn xcb_map_window(c: *mut xcb_connection_t, window: xcb_window_t) -> xcb_void_cookie_t;
        fn xcb_unmap_window(c: *mut xcb_connection_t, window: xcb_window_t) -> xcb_void_cookie_t;
        fn xcb_destroy_window(c: *mut xcb_connection_t, window: xcb_window_t) -> xcb_void_cookie_t;
        fn xcb_flush(c: *mut xcb_connection_t) -> c_int;
    }

    #[link(name = "xcb-shape")]
    extern "C" {
        fn xcb_shape_mask(
            c: *mut xcb_connection_t,
            op: u8,
            kind: u8,
            destination_kind: u8,
            window: xcb_window_t,
            x: i16,
            y: i16,
            source: xcb_pixmap_t,
        ) -> xcb_void_cookie_t;
        fn xcb_shape_rectangles(
            c: *mut xcb_connection_t,
            op: u8,
            kind: u8,
            destination_kind: u8,
            window: xcb_window_t,
            x: i16,
            y: i16,
            width: u16,
            height: u16,
            rects_len: u32,
            rects: *const c_void,
        ) -> xcb_void_cookie_t;
    }

    const ARROW: [xcb_point_t; 7] = [
        xcb_point_t { x: 3, y: 2 },
        xcb_point_t { x: 3, y: 23 },
        xcb_point_t { x: 10, y: 16 },
        xcb_point_t { x: 14, y: 26 },
        xcb_point_t { x: 18, y: 24 },
        xcb_point_t { x: 14, y: 14 },
        xcb_point_t { x: 24, y: 14 },
    ];

    unsafe fn choose_visual(
        conn: *mut xcb_connection_t,
        screen: &xcb_screen_t,
    ) -> (u8, xcb_visualid_t, xcb_colormap_t) {
        let mut depths = xcb_screen_allowed_depths_iterator(screen);
        while depths.rem > 0 {
            let depth = &*depths.data;
            if depth.depth == 32 {
                let mut visuals = xcb_depth_visuals_iterator(depth);
                while visuals.rem > 0 {
                    let v = &*visuals.data;
                    if v.red_mask == 0x00ff0000
                        && v.green_mask == 0x0000ff00
                        && v.blue_mask == 0x000000ff
                    {
                        let cmap = xcb_generate_id(conn);
                        xcb_create_colormap(conn, 0, cmap, screen.root, v.visual_id);
                        return (32, v.visual_id, cmap);
                    }
                    xcb_visualtype_next(&mut visuals);
                }
            }
            xcb_depth_next(&mut depths);
        }
        (screen.root_depth, screen.root_visual, screen.default_colormap)
    }

    pub(super) fn run(rx: std::sync::mpsc::Receiver<Cmd>) {
        unsafe {
            let mut screen_num: c_int = 0;
            let conn = xcb_connect(std::ptr::null(), &mut screen_num);
            if conn.is_null() || xcb_connection_has_error(conn) != 0 {
                if !conn.is_null() {
                    xcb_disconnect(conn);
                }
                log::warn!("operator cursor: no X11 connection (Wayland?), overlay disabled");
                return;
            }
            let setup = xcb_get_setup(conn);
            let roots = xcb_setup_roots_iterator(setup);
            if roots.data.is_null() {
                xcb_disconnect(conn);
                return;
            }
            let screen = &*roots.data;
            let (depth, visual, colormap) = choose_visual(conn, screen);
            let pixel: u32 = if depth == 32 {
                (190u32 << 24) | (255u32 << 16) | (140u32 << 8)
            } else {
                0x00ff8c & ((1u32 << depth.min(24)) - 1)
            };

            let wid = xcb_generate_id(conn);
            let gc = xcb_generate_id(conn);
            let mask_gc = xcb_generate_id(conn);
            let pixmap = xcb_generate_id(conn);

            // CW_BACK_PIXEL | CW_BORDER_PIXEL | CW_OVERRIDE_REDIRECT |
            // CW_EVENT_MASK | CW_COLORMAP
            let mask: u32 = (1 << 1) | (1 << 3) | (1 << 9) | (1 << 11) | (1 << 13);
            let values: [u32; 5] = [pixel, pixel, 1, 0, colormap];
            xcb_create_window(
                conn,
                depth,
                wid,
                screen.root,
                0,
                0,
                OVERLAY_SIZE as u16,
                OVERLAY_SIZE as u16,
                0,
                2, // INPUT_OUTPUT
                visual,
                mask,
                values.as_ptr() as *const c_void,
            );
            // GC_BACKGROUND | GC_FOREGROUND
            let gc_values: [u32; 2] = [pixel, pixel];
            xcb_create_gc(
                conn,
                gc,
                wid,
                (1 << 1) | (1 << 2),
                gc_values.as_ptr() as *const c_void,
            );
            xcb_fill_poly(conn, wid, gc, 1, 0, ARROW.len() as u32, ARROW.as_ptr());

            // Bounding shape from the arrow pixmap; empty input shape so
            // clicks pass through to the window below.
            xcb_create_pixmap(
                conn,
                1,
                pixmap,
                wid,
                OVERLAY_SIZE as u16,
                OVERLAY_SIZE as u16,
            );
            let mask_values: [u32; 2] = [0, 1];
            xcb_create_gc(
                conn,
                mask_gc,
                pixmap,
                (1 << 1) | (1 << 2),
                mask_values.as_ptr() as *const c_void,
            );
            xcb_fill_poly(
                conn,
                pixmap,
                mask_gc,
                1,
                0,
                ARROW.len() as u32,
                ARROW.as_ptr(),
            );
            // ShapeOp::Set=0, ShapeKind::Bounding=1
            xcb_shape_mask(conn, 0, 1, 1, wid, 0, 0, pixmap);
            // ShapeKind::Input=0 with no rectangles -> clicks pass through.
            xcb_shape_rectangles(
                conn,
                0,
                0,
                0,
                wid,
                0,
                0,
                0,
                0,
                0,
                std::ptr::null(),
            );
            xcb_flush(conn);

            let mut current_conn: i32 = -1;
            let mut last_seen: Option<Instant> = None;
            let mut mapped = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(Cmd::Show { conn_id, x, y }) => {
                        // CW_X | CW_Y
                        let vals: [i32; 2] = [x, y];
                        xcb_configure_window(
                            conn,
                            wid,
                            (1 << 0) | (1 << 1),
                            vals.as_ptr() as *const c_void,
                        );
                        if !mapped {
                            xcb_map_window(conn, wid);
                            mapped = true;
                        }
                        xcb_flush(conn);
                        current_conn = conn_id;
                        last_seen = Some(Instant::now());
                    }
                    Ok(Cmd::Hide { conn_id }) => {
                        if conn_id == current_conn && mapped {
                            xcb_unmap_window(conn, wid);
                            xcb_flush(conn);
                            mapped = false;
                            current_conn = -1;
                            last_seen = None;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if mapped {
                            if let Some(t) = last_seen {
                                if t.elapsed() > STALE_TIMEOUT {
                                    xcb_unmap_window(conn, wid);
                                    xcb_flush(conn);
                                    mapped = false;
                                    current_conn = -1;
                                    last_seen = None;
                                }
                            }
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            xcb_destroy_window(conn, wid);
            xcb_flush(conn);
            xcb_disconnect(conn);
        }
    }
}

// ---------------------------------------------------------------------------
// macOS implementation (main queue).
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::{ARROW_POINTS, OVERLAY_SIZE, STALE_TIMEOUT};
    use cocoa::base::{id, nil, NO, YES};
    use cocoa::foundation::{NSPoint, NSRect, NSSize};
    use dispatch::Queue;
    use objc::rc::autoreleasepool;
    use objc::{class, msg_send, sel, sel_impl};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    struct SendId(id);
    unsafe impl Send for SendId {}

    struct MacState {
        window: Option<SendId>,
        current_conn: i32,
        last_seen: Option<Instant>,
        visible: bool,
    }

    lazy_static::lazy_static! {
        static ref STATE: Mutex<MacState> = Mutex::new(MacState {
            window: None,
            current_conn: -1,
            last_seen: None,
            visible: false,
        });
    }

    static CHECKER_RUNNING: AtomicBool = AtomicBool::new(false);

    fn ensure_checker() {
        if CHECKER_RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            let stale = {
                let state = STATE.lock().unwrap();
                state.visible
                    && state
                        .last_seen
                        .map(|t| t.elapsed() > STALE_TIMEOUT)
                        .unwrap_or(false)
            };
            if stale {
                Queue::main().exec_async(move || {
                    hide_inner();
                });
            }
        });
    }

    unsafe fn create_arrow_image() -> id {
        let size = NSSize::new(OVERLAY_SIZE as f64, OVERLAY_SIZE as f64);
        let img: id = msg_send![class!(NSImage), alloc];
        let img: id = msg_send![img, initWithSize: size];
        let _: () = msg_send![img, lockFocus];
        let path: id = msg_send![class!(NSBezierPath), bezierPath];
        // AppKit image coordinates have the origin at the bottom-left,
        // our arrow points are y-down, so flip them.
        let h = OVERLAY_SIZE as f64;
        let mut first = true;
        for &(x, y) in ARROW_POINTS.iter() {
            let p = NSPoint::new(x, h - y);
            if first {
                let _: () = msg_send![path, moveToPoint: p];
                first = false;
            } else {
                let _: () = msg_send![path, lineToPoint: p];
            }
        }
        let _: () = msg_send![path, closePath];
        let color: id = msg_send![class!(NSColor), colorWithSRGBRed: 1.0f64 green: 0.55f64 blue: 0.0f64 alpha: 0.75f64];
        let _: () = msg_send![color, setFill];
        let _: () = msg_send![path, fill];
        let _: () = msg_send![img, unlockFocus];
        img
    }

    unsafe fn get_or_create_window() -> id {
        let mut state = STATE.lock().unwrap();
        if let Some(SendId(w)) = &state.window {
            return *w;
        }
        let rect = NSRect::new(
            NSPoint::new(-100.0, -100.0),
            NSSize::new(OVERLAY_SIZE as f64, OVERLAY_SIZE as f64),
        );
        // NSWindowStyleMask::Borderless = 0, NSBackingStoreBuffered = 2
        let window: id = msg_send![class!(NSWindow), alloc];
        let window: id = msg_send![window, initWithContentRect: rect styleMask: 0u64 backing: 2u64 defer: NO];
        if window == nil {
            return nil;
        }
        let clear: id = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![window, setBackgroundColor: clear];
        let _: () = msg_send![window, setOpaque: NO];
        let _: () = msg_send![window, setHasShadow: NO];
        let _: () = msg_send![window, setIgnoresMouseEvents: YES];
        // NSStatusWindowLevel = 25
        let _: () = msg_send![window, setLevel: 25i64];
        // CanJoinAllSpaces(1) | Stationary(16)
        let _: () = msg_send![window, setCollectionBehavior: 17u64];
        let img = create_arrow_image();
        let iv: id = msg_send![class!(NSImageView), alloc];
        let iv: id = msg_send![iv, initWithFrame: rect];
        let _: () = msg_send![iv, setImage: img];
        let _: () = msg_send![window, setContentView: iv];
        state.window = Some(SendId(window));
        window
    }

    fn hide_inner() {
        autoreleasepool(|| unsafe {
            let (window, visible) = {
                let state = STATE.lock().unwrap();
                (
                    state.window.as_ref().map(|SendId(w)| *w),
                    state.visible,
                )
            };
            if visible {
                if let Some(w) = window {
                    if w != nil {
                        let _: () = msg_send![w, orderOut: nil];
                    }
                }
            }
            let mut state = STATE.lock().unwrap();
            state.visible = false;
            state.current_conn = -1;
            state.last_seen = None;
        });
    }

    pub(super) fn show(conn_id: i32, x: i32, y: i32) {
        ensure_checker();
        Queue::main().exec_async(move || {
            autoreleasepool(|| unsafe {
                let window = get_or_create_window();
                if window == nil {
                    return;
                }
                let screen: id = msg_send![class!(NSScreen), mainScreen];
                let frame: NSRect = msg_send![screen, frame];
                let screen_h = frame.size.height;
                let point = NSPoint::new(
                    x as f64,
                    screen_h - y as f64 - OVERLAY_SIZE as f64,
                );
                let _: () = msg_send![window, setFrameOrigin: point];
                let _: () = msg_send![window, orderFront: nil];
                let mut state = STATE.lock().unwrap();
                state.current_conn = conn_id;
                state.last_seen = Some(Instant::now());
                state.visible = true;
            });
        });
    }

    pub(super) fn hide(conn_id: i32) {
        Queue::main().exec_async(move || {
            let current = STATE.lock().unwrap().current_conn;
            if current == conn_id {
                hide_inner();
            }
        });
    }
}
