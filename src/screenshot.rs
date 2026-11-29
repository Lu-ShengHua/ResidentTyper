use image::{ColorType, ImageFormat};
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{copy_nonoverlapping, null, null_mut};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

type Hwnd = isize;
type Hinstance = isize;
type Hdc = isize;
type Hbrush = isize;
type Hcursor = isize;
type Lparam = isize;
type Lresult = isize;
type Wparam = usize;

pub const WM_SCREENSHOT_DONE: u32 = 0x8003;
const CLASS_NAME: &str = "ResidentTyperScreenshotOverlay";

const WS_POPUP: u32 = 0x80000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const SW_SHOW: i32 = 5;
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_KEYDOWN: u32 = 0x0100;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_RBUTTONDOWN: u32 = 0x0204;
const VK_ESCAPE: Wparam = 0x1B;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const IDC_CROSS: *const u16 = 32515usize as *const u16;
const SRCCOPY: u32 = 0x00CC0020;
const CAPTUREBLT: u32 = 0x40000000;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const CF_DIB: u32 = 8;
const GHND: u32 = 0x0042;
const PS_SOLID: i32 = 0;
const TRANSPARENT: i32 = 1;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;

#[derive(Clone)]
pub struct CaptureOptions {
    pub owner: Hwnd,
    pub save_format: String,
    pub save_folder: PathBuf,
}

pub enum CaptureOutcome {
    ClipboardOnly,
    Saved(PathBuf),
    Cancelled,
}

struct Session {
    overlay: Hwnd,
    owner: Hwnd,
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    dragging: bool,
    start: Point,
    current: Point,
    save_format: String,
    save_folder: PathBuf,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static RESULT: Mutex<Option<Result<CaptureOutcome, String>>> = Mutex::new(None);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: isize,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    erase: i32,
    rc_paint: Rect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
        menu: isize,
        instance: Hinstance,
        param: *mut std::ffi::c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn InvalidateRect(hwnd: Hwnd, rect: *const Rect, erase: i32) -> i32;
    fn BeginPaint(hwnd: Hwnd, paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, paint: *const PaintStruct) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetDC(hwnd: Hwnd) -> Hdc;
    fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> i32;
    fn OpenClipboard(owner: Hwnd) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: isize) -> isize;
    fn CloseClipboard() -> i32;
    fn LoadCursorW(instance: Hinstance, cursor_name: *const u16) -> Hcursor;
    fn FillRect(hdc: Hdc, rect: *const Rect, brush: Hbrush) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn CreateCompatibleBitmap(hdc: Hdc, width: i32, height: i32) -> isize;
    fn SelectObject(hdc: Hdc, object: isize) -> isize;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn DeleteObject(object: isize) -> i32;
    fn BitBlt(
        dest: Hdc,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: Hdc,
        source_x: i32,
        source_y: i32,
        rop: u32,
    ) -> i32;
    fn GetDIBits(
        hdc: Hdc,
        bitmap: isize,
        start: u32,
        lines: u32,
        bits: *mut std::ffi::c_void,
        info: *mut BitmapInfo,
        usage: u32,
    ) -> i32;
    fn StretchDIBits(
        hdc: Hdc,
        x_dest: i32,
        y_dest: i32,
        dest_width: i32,
        dest_height: i32,
        x_src: i32,
        y_src: i32,
        src_width: i32,
        src_height: i32,
        bits: *const std::ffi::c_void,
        info: *const BitmapInfo,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> isize;
    fn Rectangle(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    fn DrawTextW(hdc: Hdc, text: *const u16, count: i32, rect: *mut Rect, format: u32) -> i32;
    fn GetStockObject(index: i32) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: *const u16) -> Hinstance;
    fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
    fn GlobalLock(memory: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(memory: isize) -> i32;
    fn GlobalFree(memory: isize) -> isize;
    fn GetLocalTime(time: *mut SystemTime);
}

pub unsafe fn register_class(instance: Hinstance) {
    let class_name = wide(CLASS_NAME);
    let class = WndClassW {
        style: 0,
        lpfn_wnd_proc: window_proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: instance,
        h_icon: 0,
        h_cursor: LoadCursorW(0, IDC_CROSS),
        hbr_background: 0,
        lpsz_menu_name: null(),
        lpsz_class_name: class_name.as_ptr(),
    };
    RegisterClassW(&class);
}

pub unsafe fn begin(options: CaptureOptions) -> Result<(), String> {
    if SESSION.lock().map_err(|_| "截图状态不可用")?.is_some() {
        return Err("已有截图正在进行".to_string());
    }
    if let Ok(mut result) = RESULT.lock() {
        *result = None;
    }
    let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    if width <= 0 || height <= 0 {
        return Err("无法读取屏幕尺寸".to_string());
    }
    let pixels = capture_screen(x, y, width, height)?;
    let instance = GetModuleHandleW(null());
    let overlay = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide(CLASS_NAME).as_ptr(),
        wide("区域截图").as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x,
        y,
        width,
        height,
        0,
        0,
        instance,
        null_mut(),
    );
    if overlay == 0 {
        return Err("无法打开截图框选层".to_string());
    }
    *SESSION.lock().map_err(|_| "截图状态不可用")? = Some(Session {
        overlay,
        owner: options.owner,
        width,
        height,
        pixels,
        dragging: false,
        start: Point::default(),
        current: Point::default(),
        save_format: options.save_format,
        save_folder: options.save_folder,
    });
    ShowWindow(overlay, SW_SHOW);
    UpdateWindow(overlay);
    SetForegroundWindow(overlay);
    SetFocus(overlay);
    Ok(())
}

pub fn take_result() -> Option<Result<CaptureOutcome, String>> {
    RESULT.lock().ok()?.take()
}

unsafe fn capture_screen(x: i32, y: i32, width: i32, height: i32) -> Result<Vec<u8>, String> {
    let screen_dc = GetDC(0);
    if screen_dc == 0 {
        return Err("无法读取屏幕画面".to_string());
    }
    let memory_dc = CreateCompatibleDC(screen_dc);
    let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
    if memory_dc == 0 || bitmap == 0 {
        if memory_dc != 0 {
            DeleteDC(memory_dc);
        }
        if bitmap != 0 {
            DeleteObject(bitmap);
        }
        ReleaseDC(0, screen_dc);
        return Err("无法创建截图缓冲区".to_string());
    }
    let old = SelectObject(memory_dc, bitmap);
    let copied = BitBlt(
        memory_dc,
        0,
        0,
        width,
        height,
        screen_dc,
        x,
        y,
        SRCCOPY | CAPTUREBLT,
    );
    SelectObject(memory_dc, old);
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let mut info = bitmap_info(width, -height);
    let read = if copied != 0 {
        GetDIBits(
            screen_dc,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr() as *mut _,
            &mut info,
            DIB_RGB_COLORS,
        )
    } else {
        0
    };
    DeleteObject(bitmap);
    DeleteDC(memory_dc);
    ReleaseDC(0, screen_dc);
    if read == 0 {
        return Err("屏幕截图失败".to_string());
    }
    Ok(pixels)
}

extern "system" fn window_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    unsafe {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_LBUTTONDOWN => {
                if let Ok(mut guard) = SESSION.lock() {
                    if let Some(session) = guard.as_mut() {
                        session.dragging = true;
                        session.start = point_from_lparam(l_param);
                        session.current = session.start;
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                0
            }
            WM_MOUSEMOVE => {
                if let Ok(mut guard) = SESSION.lock() {
                    if let Some(session) = guard.as_mut() {
                        if session.dragging {
                            session.current = point_from_lparam(l_param);
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
                0
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                finish_selection(point_from_lparam(l_param));
                0
            }
            WM_RBUTTONDOWN => {
                finish_cancelled();
                0
            }
            WM_KEYDOWN if w_param == VK_ESCAPE => {
                finish_cancelled();
                0
            }
            WM_DESTROY => 0,
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
}

unsafe fn paint(hwnd: Hwnd) {
    let mut paint: PaintStruct = zeroed();
    let hdc = BeginPaint(hwnd, &mut paint);
    if hdc == 0 {
        return;
    }
    if let Ok(guard) = SESSION.lock() {
        if let Some(session) = guard.as_ref() {
            let info = bitmap_info(session.width, -session.height);
            StretchDIBits(
                hdc,
                0,
                0,
                session.width,
                session.height,
                0,
                0,
                session.width,
                session.height,
                session.pixels.as_ptr() as *const _,
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if session.dragging {
                let rect = normalized_rect(
                    session.start,
                    session.current,
                    session.width,
                    session.height,
                );
                let pen = CreatePen(PS_SOLID, 3, rgb(0, 122, 255));
                let old_pen = SelectObject(hdc, pen);
                let old_brush = SelectObject(hdc, GetStockObject(5));
                Rectangle(hdc, rect.left, rect.top, rect.right, rect.bottom);
                SelectObject(hdc, old_brush);
                SelectObject(hdc, old_pen);
                DeleteObject(pen);
            } else {
                let banner = Rect {
                    left: 0,
                    top: 0,
                    right: session.width,
                    bottom: 64,
                };
                let brush = CreateSolidBrush(rgb(24, 28, 34));
                FillRect(hdc, &banner, brush);
                DeleteObject(brush);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(255, 255, 255));
                let mut rect = Rect {
                    left: 0,
                    top: 18,
                    right: session.width,
                    bottom: 64,
                };
                let text = wide("拖动鼠标框选截图区域，Esc 或右键取消");
                DrawTextW(
                    hdc,
                    text.as_ptr(),
                    -1,
                    &mut rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
    }
    EndPaint(hwnd, &paint);
}

unsafe fn finish_selection(point: Point) {
    let session = {
        let Ok(mut guard) = SESSION.lock() else {
            return;
        };
        let Some(mut session) = guard.take() else {
            return;
        };
        if !session.dragging {
            *guard = Some(session);
            return;
        }
        session.current = point;
        session
    };
    DestroyWindow(session.overlay);
    let rect = normalized_rect(
        session.start,
        session.current,
        session.width,
        session.height,
    );
    let outcome = if rect.right - rect.left < 2 || rect.bottom - rect.top < 2 {
        Ok(CaptureOutcome::Cancelled)
    } else {
        complete_capture(&session, rect)
    };
    set_result(session.owner, outcome);
}

unsafe fn finish_cancelled() {
    let session = SESSION.lock().ok().and_then(|mut guard| guard.take());
    if let Some(session) = session {
        DestroyWindow(session.overlay);
        set_result(session.owner, Ok(CaptureOutcome::Cancelled));
    }
}

unsafe fn set_result(owner: Hwnd, result: Result<CaptureOutcome, String>) {
    if let Ok(mut guard) = RESULT.lock() {
        *guard = Some(result);
    }
    PostMessageW(owner, WM_SCREENSHOT_DONE, 0, 0);
}

unsafe fn complete_capture(session: &Session, rect: Rect) -> Result<CaptureOutcome, String> {
    let width = (rect.right - rect.left) as usize;
    let height = (rect.bottom - rect.top) as usize;
    let mut rgba = vec![0u8; width * height * 4];
    for row in 0..height {
        let source_row = (rect.top as usize + row) * session.width as usize;
        for column in 0..width {
            let source = (source_row + rect.left as usize + column) * 4;
            let target = (row * width + column) * 4;
            rgba[target] = session.pixels[source + 2];
            rgba[target + 1] = session.pixels[source + 1];
            rgba[target + 2] = session.pixels[source];
            rgba[target + 3] = 255;
        }
    }
    copy_rgba_to_clipboard(&rgba, width, height)?;
    match session.save_format.as_str() {
        "png" | "jpg" => {
            fs::create_dir_all(&session.save_folder)
                .map_err(|error| format!("创建截图目录失败：{}", error))?;
            let extension = session.save_format.as_str();
            let path = session
                .save_folder
                .join(format!("截图_{}.{}", timestamp(), extension));
            let format = if extension == "jpg" {
                ImageFormat::Jpeg
            } else {
                ImageFormat::Png
            };
            save_rgba_image(&path, &rgba, width as u32, height as u32, format)
                .map_err(|error| format!("截图已复制到剪贴板，但保存文件失败：{}", error))?;
            Ok(CaptureOutcome::Saved(path))
        }
        _ => Ok(CaptureOutcome::ClipboardOnly),
    }
}

fn save_rgba_image(
    path: &PathBuf,
    rgba: &[u8],
    width: u32,
    height: u32,
    format: ImageFormat,
) -> image::ImageResult<()> {
    if format == ImageFormat::Jpeg {
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for pixel in rgba.chunks_exact(4) {
            rgb.extend_from_slice(&pixel[..3]);
        }
        image::save_buffer_with_format(path, &rgb, width, height, ColorType::Rgb8, format)
    } else {
        image::save_buffer_with_format(path, rgba, width, height, ColorType::Rgba8, format)
    }
}

unsafe fn copy_rgba_to_clipboard(rgba: &[u8], width: usize, height: usize) -> Result<(), String> {
    let header_size = size_of::<BitmapInfoHeader>();
    let pixel_size = width * height * 4;
    let memory = GlobalAlloc(GHND, header_size + pixel_size);
    if memory == 0 {
        return Err("无法分配剪贴板图像内存".to_string());
    }
    let pointer = GlobalLock(memory) as *mut u8;
    if pointer.is_null() {
        GlobalFree(memory);
        return Err("无法写入剪贴板图像".to_string());
    }
    let header = BitmapInfoHeader {
        size: header_size as u32,
        width: width as i32,
        height: height as i32,
        planes: 1,
        bit_count: 32,
        compression: BI_RGB,
        size_image: pixel_size as u32,
        x_pels_per_meter: 0,
        y_pels_per_meter: 0,
        clr_used: 0,
        clr_important: 0,
    };
    copy_nonoverlapping(
        &header as *const BitmapInfoHeader as *const u8,
        pointer,
        header_size,
    );
    let pixels = pointer.add(header_size);
    for row in 0..height {
        let source_row = height - 1 - row;
        for column in 0..width {
            let source = (source_row * width + column) * 4;
            let target = (row * width + column) * 4;
            *pixels.add(target) = rgba[source + 2];
            *pixels.add(target + 1) = rgba[source + 1];
            *pixels.add(target + 2) = rgba[source];
            *pixels.add(target + 3) = 0;
        }
    }
    GlobalUnlock(memory);
    let mut opened = false;
    for _ in 0..8 {
        if OpenClipboard(0) != 0 {
            opened = true;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    if !opened {
        GlobalFree(memory);
        return Err("剪贴板正被其他程序占用".to_string());
    }
    EmptyClipboard();
    let stored = SetClipboardData(CF_DIB, memory);
    CloseClipboard();
    if stored == 0 {
        GlobalFree(memory);
        return Err("无法把截图放入剪贴板".to_string());
    }
    Ok(())
}

fn bitmap_info(width: i32, height: i32) -> BitmapInfo {
    BitmapInfo {
        header: BitmapInfoHeader {
            size: size_of::<BitmapInfoHeader>() as u32,
            width,
            height,
            planes: 1,
            bit_count: 32,
            compression: BI_RGB,
            size_image: (width.unsigned_abs() * height.unsigned_abs() * 4),
            x_pels_per_meter: 0,
            y_pels_per_meter: 0,
            clr_used: 0,
            clr_important: 0,
        },
        colors: [0],
    }
}

fn normalized_rect(start: Point, end: Point, width: i32, height: i32) -> Rect {
    Rect {
        left: start.x.min(end.x).clamp(0, width),
        top: start.y.min(end.y).clamp(0, height),
        right: start.x.max(end.x).clamp(0, width),
        bottom: start.y.max(end.y).clamp(0, height),
    }
}

fn point_from_lparam(value: Lparam) -> Point {
    Point {
        x: (value as u32 & 0xffff) as u16 as i16 as i32,
        y: ((value as u32 >> 16) & 0xffff) as u16 as i16 as i32,
    }
}

fn timestamp() -> String {
    unsafe {
        let mut time = SystemTime::default();
        GetLocalTime(&mut time);
        format!(
            "{:04}{:02}{:02}_{:02}{:02}{:02}_{:03}",
            time.year, time.month, time.day, time.hour, time.minute, time.second, time.milliseconds
        )
    }
}

fn rgb(red: u8, green: u8, blue: u8) -> u32 {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_and_jpg_encoders_accept_screenshot_pixels() {
        let folder = std::env::temp_dir().join(format!(
            "resident-typer-screenshot-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&folder).unwrap();
        let rgba = vec![
            255, 0, 0, 255, 0, 122, 255, 255, 20, 30, 40, 255, 250, 250, 250, 255,
        ];
        let png = folder.join("test.png");
        let jpg = folder.join("test.jpg");
        save_rgba_image(&png, &rgba, 2, 2, ImageFormat::Png).unwrap();
        save_rgba_image(&jpg, &rgba, 2, 2, ImageFormat::Jpeg).unwrap();
        assert!(fs::metadata(&png).unwrap().len() > 0);
        assert!(fs::metadata(&jpg).unwrap().len() > 0);
        fs::remove_dir_all(folder).unwrap();
    }
}
