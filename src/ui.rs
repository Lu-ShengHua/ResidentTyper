use super::*;

pub const CONTENT_X: i32 = 18;
pub const CONTENT_W: i32 = 306;
pub const FIELD_FRAME: i32 = 9901;
pub static HOVERED: AtomicIsize = AtomicIsize::new(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn DeleteDC(hdc: Hdc) -> i32;
    }

    #[test]
    fn longest_button_labels_fit_with_icons_and_switches() {
        unsafe {
            let dc = CreateCompatibleDC(0);
            assert_ne!(dc, 0);
            let font = create_font(14, FW_NORMAL);
            let old_font = SelectObject(dc, font);
            let mut overflows = Vec::new();
            for (text, available) in [
                ("术后首次上级查房", 127),
                ("剪贴板自动输入 · 已关闭", 213),
                ("剪贴板自动输入 · 已开启", 213),
                ("医嘱快捷保存 · 已开启", 213),
                ("一键创建术前病程", 257),
                ("服务端一键签名", 257),
                ("停止输入  右Ctrl+右Alt", 257),
                ("主治：黄亮然", 107),
                ("病例模板", 100),
            ] {
                let mut rect = Rect::default();
                DrawTextW(
                    dc,
                    wide(text).as_ptr(),
                    -1,
                    &mut rect,
                    DT_SINGLELINE | 0x0400,
                );
                if rect.right > available {
                    overflows.push((text, rect.right, available));
                }
            }
            SelectObject(dc, old_font);
            DeleteObject(font);
            DeleteDC(dc);
            assert!(overflows.is_empty(), "{overflows:?}");
        }
    }
}

#[repr(C)]
struct MouseTracking {
    size: u32,
    flags: u32,
    hwnd: Hwnd,
    hover_time: u32,
}

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hwnd: Hwnd,
        proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam, usize, usize) -> Lresult>,
        id: usize,
        data: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Lresult;
    fn RemoveWindowSubclass(
        hwnd: Hwnd,
        proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam, usize, usize) -> Lresult>,
        id: usize,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn TrackMouseEvent(event: *mut MouseTracking) -> i32;
    fn RedrawWindow(hwnd: Hwnd, rect: *const Rect, region: isize, flags: u32) -> i32;
}

pub unsafe fn redraw_tree(hwnd: Hwnd) {
    if hwnd != 0 {
        RedrawWindow(hwnd, null(), 0, 0x0085);
    }
}

unsafe extern "system" fn hover_proc(
    hwnd: Hwnd,
    msg: u32,
    w: Wparam,
    l: Lparam,
    _: usize,
    _: usize,
) -> Lresult {
    if msg == WM_MOUSEMOVE {
        let previous = HOVERED.swap(hwnd, Ordering::SeqCst);
        if previous != hwnd {
            if previous != 0 {
                InvalidateRect(previous, null(), 0);
            }
            InvalidateRect(hwnd, null(), 0);
            let mut event = MouseTracking {
                size: size_of::<MouseTracking>() as u32,
                flags: 2,
                hwnd,
                hover_time: 0,
            };
            TrackMouseEvent(&mut event);
        }
    } else if msg == 0x02A3 || msg == 0x0082 {
        if HOVERED
            .compare_exchange(hwnd, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            InvalidateRect(hwnd, null(), 0);
        }
        if msg == 0x0082 {
            RemoveWindowSubclass(hwnd, Some(hover_proc), 1);
        }
    }
    DefSubclassProc(hwnd, msg, w, l)
}

pub unsafe fn interactive(hwnd: Hwnd) {
    SetWindowSubclass(hwnd, Some(hover_proc), 1, 0);
}

pub unsafe fn field_frame(hwnd: Hwnd, id: i32, x: i32, y: i32, w: i32, h: i32) {
    let frame = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | SS_OWNERDRAW | 0x04000000,
        x,
        y,
        w,
        h,
        hwnd,
        FIELD_FRAME as Hmenu,
        0,
        null_mut(),
    );
    if hwnd == APP.hwnd {
        match id {
            ID_CREATE_ALL_BASE_TIME | ID_POSTOP_BASE_TIME => register_template_control(frame),
            ID_LOGIN_USER | ID_LOGIN_PASS | ID_CLINICAL_LOOP_COUNT => {
                register_shortcut_control(frame)
            }
            _ => register_api_control(frame),
        }
    }
}

pub unsafe fn draw_field(item: &DrawItemStruct) {
    FillRect(item.hdc, &item.rc_item, theme_brush());
    rounded(item.hdc, item.rc_item, theme_control_color(), border(), 12);
}

pub unsafe fn button_content(
    item: &DrawItemStruct,
    id: i32,
    text: &str,
    toolbar: bool,
    pressed: bool,
    color: u32,
) {
    let offset = if pressed { 1 } else { 0 };
    if toolbar {
        if let Some(kind) = button_icon(id) {
            icon(
                item.hdc,
                kind,
                (item.rc_item.right - 20) / 2 + offset,
                (item.rc_item.bottom - 20) / 2 + offset,
                20,
                color,
            );
        }
        return;
    }
    let multiline = text.contains('\n');
    let (title, shortcut) = text.split_once('\n').unwrap_or((text, ""));
    let dropdown = title.ends_with('▼') || title.ends_with('▲');
    let title = title.trim_end_matches(&[' ', '▼', '▲'][..]);
    let mut text_rect = item.rc_item;
    text_rect.left += 12 + offset;
    text_rect.right -= 10;
    if matches!(id, ID_SHORTCUT_SAVE_ORDER | ID_CLIPBOARD_AUTO) {
        text_rect.right -= 44;
    }
    text_rect.top += offset;
    if dropdown {
        text_rect.right -= 20;
        let x = item.rc_item.right - 25;
        let y = (item.rc_item.bottom - 14) / 2;
        icon(
            item.hdc,
            if text.ends_with('▲') {
                Icon::ChevronUp
            } else {
                Icon::Chevron
            },
            x,
            y,
            14,
            theme_secondary_text_color(),
        );
    }
    let kind = button_icon(id);
    let show_icon = kind.is_some() && id != ID_POST_SENIOR_FIRST;
    if show_icon {
        icon(
            item.hdc,
            kind.unwrap(),
            item.rc_item.left + 12 + offset,
            (item.rc_item.bottom - item.rc_item.top - 18) / 2 + offset,
            18,
            color,
        );
        text_rect.left += 27;
    }
    let old_font = SelectObject(item.hdc, BUTTON_FONT);
    let align = if show_icon { 0 } else { DT_CENTER };
    if multiline {
        text_rect.top += 7;
        text_rect.bottom = text_rect.top + 21;
    }
    DrawTextW(
        item.hdc,
        wide(title).as_ptr(),
        -1,
        &mut text_rect,
        align | DT_VCENTER | DT_SINGLELINE,
    );
    if multiline {
        SelectObject(item.hdc, NOTE_FONT);
        SetTextColor(item.hdc, theme_secondary_text_color());
        text_rect.top += 21;
        text_rect.bottom = item.rc_item.bottom - 4;
        DrawTextW(
            item.hdc,
            wide(shortcut).as_ptr(),
            -1,
            &mut text_rect,
            align | DT_VCENTER | DT_SINGLELINE,
        );
    }
    SelectObject(item.hdc, old_font);
    if matches!(id, ID_SHORTCUT_SAVE_ORDER | ID_CLIPBOARD_AUTO) {
        let checked = checkbox_checked(id);
        let x = item.rc_item.right - 46;
        let y = (item.rc_item.bottom - 18) / 2;
        let fill = if checked { rgb(39, 139, 105) } else { border() };
        rounded(
            item.hdc,
            Rect {
                left: x,
                top: y,
                right: x + 32,
                bottom: y + 18,
            },
            fill,
            fill,
            18,
        );
        let brush = CreateSolidBrush(rgb(255, 255, 255));
        let old_brush = SelectObject(item.hdc, brush);
        let old_pen = SelectObject(item.hdc, GetStockObject(NULL_PEN));
        let thumb = x + if checked { 17 } else { 3 };
        Ellipse(item.hdc, thumb, y + 3, thumb + 12, y + 15);
        SelectObject(item.hdc, old_pen);
        SelectObject(item.hdc, old_brush);
        DeleteObject(brush);
    }
}

pub unsafe fn settings_controls(hwnd: Hwnd) {
    let settings = load_settings();
    label(hwnd, "设置", 24, 20, 280, 30, true);
    note_label(hwnd, "启动程序", 24, 64, 180, 20);
    for (id, browse, name, value, default, y) in [
        (
            ID_SETTINGS_MEDICAL_PATH,
            ID_SETTINGS_BROWSE_MEDICAL,
            "病历系统",
            &settings.medical_system_path,
            default_medical_system_path(),
            94,
        ),
        (
            ID_SETTINGS_ORDER_PATH,
            ID_SETTINGS_BROWSE_ORDER,
            "医嘱系统",
            &settings.order_system_path,
            default_order_system_path(),
            138,
        ),
        (
            ID_SETTINGS_NURSING_PATH,
            ID_SETTINGS_BROWSE_NURSING,
            "护理系统",
            &settings.nursing_system_path,
            default_nursing_system_path(),
            182,
        ),
    ] {
        note_label(hwnd, name, 24, y + 7, 78, 20);
        let control = edit_box(hwnd, id, 110, y, 360, 30);
        SetWindowTextW(control, wide(&setting_or_default(value, default)).as_ptr());
        button(hwnd, browse, "选择启动文件", 486, y, 34, 30);
        match id {
            ID_SETTINGS_MEDICAL_PATH => SETTINGS_DIALOG.medical_path = control,
            ID_SETTINGS_ORDER_PATH => SETTINGS_DIALOG.order_path = control,
            _ => SETTINGS_DIALOG.nursing_path = control,
        }
    }
    note_label(hwnd, "签名服务", 24, 238, 180, 20);
    note_label(hwnd, "服务地址", 24, 275, 78, 20);
    SETTINGS_DIALOG.remote_sign_server =
        edit_box(hwnd, ID_SETTINGS_REMOTE_SIGN_SERVER, 110, 268, 222, 30);
    SetWindowTextW(
        SETTINGS_DIALOG.remote_sign_server,
        wide(&configured_remote_sign_server(&settings)).as_ptr(),
    );
    note_label(hwnd, "端口", 348, 275, 46, 20);
    SETTINGS_DIALOG.remote_sign_port =
        edit_box(hwnd, ID_SETTINGS_REMOTE_SIGN_PORT, 402, 268, 118, 30);
    SetWindowTextW(
        SETTINGS_DIALOG.remote_sign_port,
        wide(&configured_remote_sign_port(&settings).to_string()).as_ptr(),
    );
    note_label(hwnd, "窗口与自动化", 24, 324, 180, 20);
    note_label(hwnd, "自动隐藏延迟", 24, 365, 112, 20);
    SETTINGS_DIALOG.dock_hide_delay =
        edit_box(hwnd, ID_SETTINGS_DOCK_HIDE_DELAY, 160, 358, 100, 30);
    SetWindowTextW(
        SETTINGS_DIALOG.dock_hide_delay,
        wide(&settings.dock_hide_delay_ms.to_string()).as_ptr(),
    );
    note_label(hwnd, "毫秒", 268, 365, 48, 20);
    note_label(hwnd, "输入延迟", 326, 365, 78, 20);
    SETTINGS_DIALOG.typing_delay = edit_box(hwnd, ID_SETTINGS_TYPING_DELAY, 408, 358, 64, 30);
    SetWindowTextW(SETTINGS_DIALOG.typing_delay, wide(&(settings.input_start_delay_ms / 1000).to_string()).as_ptr());
    note_label(hwnd, "秒", 484, 365, 30, 20);
    note_label(hwnd, "临床路径分辨率", 24, 408, 126, 20);
    SETTINGS_DIALOG.clinical_res_1080 =
        button(hwnd, ID_SETTINGS_RES_1080, "1080p", 160, 400, 106, 32);
    SETTINGS_DIALOG.clinical_res_2160 =
        button(hwnd, ID_SETTINGS_RES_2160, "2160p", 274, 400, 106, 32);
    set_checkbox(
        ID_SETTINGS_RES_1080,
        SETTINGS_DIALOG.clinical_res_1080,
        settings.clinical_path_resolution_profile == 0,
    );
    set_checkbox(
        ID_SETTINGS_RES_2160,
        SETTINGS_DIALOG.clinical_res_2160,
        settings.clinical_path_resolution_profile == 1,
    );
    for (profile, y, label_text, ids) in [
        (0, 444, "1080p速度", SETTINGS_SPEED_1080_IDS),
        (1, 484, "2160p速度", SETTINGS_SPEED_2160_IDS),
    ] {
        note_label(hwnd, label_text, 24, y + 7, 126, 20);
        let mut controls = [0; 5];
        for (index, (id, text)) in ids
            .iter()
            .zip(["1 慢", "2", "3 标准", "4", "5 快"].iter())
            .enumerate()
        {
            controls[index] = button(hwnd, *id, text, 160 + index as i32 * 72, y, 68, 32);
        }
        if profile == 0 {
            SETTINGS_DIALOG.clinical_speed_1080 = controls;
            set_clinical_speed_buttons(
                &SETTINGS_SPEED_1080_IDS,
                &controls,
                settings.clinical_path_speed_1080,
            );
        } else {
            SETTINGS_DIALOG.clinical_speed_2160 = controls;
            set_clinical_speed_buttons(
                &SETTINGS_SPEED_2160_IDS,
                &controls,
                settings.clinical_path_speed_2160,
            );
        }
    }
    note_label(hwnd, "EMR注册界面", 24, 536, 126, 20);
    SETTINGS_DIALOG.launch_alt_f4 = checkbox(hwnd, ID_SETTINGS_ALT_F4, "有", 160, 528, 106, 32);
    SETTINGS_DIALOG.launch_alt_f4_no =
        checkbox(hwnd, ID_SETTINGS_ALT_F4_NO, "无", 274, 528, 106, 32);
    set_checkbox(
        ID_SETTINGS_ALT_F4,
        SETTINGS_DIALOG.launch_alt_f4,
        settings.launch_alt_f4,
    );
    set_checkbox(
        ID_SETTINGS_ALT_F4_NO,
        SETTINGS_DIALOG.launch_alt_f4_no,
        !settings.launch_alt_f4,
    );
    SETTINGS_DIALOG.startup_check =
        checkbox(hwnd, ID_STARTUP_CHECK, "开机自启动", 24, 580, 180, 26);
    set_checkbox(
        ID_STARTUP_CHECK,
        SETTINGS_DIALOG.startup_check,
        is_startup_enabled(),
    );
    SETTINGS_DIALOG.auto_remote_sign = checkbox(
        hwnd,
        ID_SETTINGS_AUTO_REMOTE_SIGN,
        "启动病历/医嘱后自动一键签名",
        24,
        616,
        420,
        26,
    );
    set_checkbox(
        ID_SETTINGS_AUTO_REMOTE_SIGN,
        SETTINGS_DIALOG.auto_remote_sign,
        settings.auto_remote_sign,
    );
    note_label(hwnd, "区域截图", 24, 658, 180, 20);
    note_label(hwnd, "保存方式", 24, 695, 78, 20);
    SETTINGS_DIALOG.screenshot_none = button(
        hwnd,
        ID_SETTINGS_SCREENSHOT_NONE,
        "仅剪贴板",
        110,
        686,
        116,
        32,
    );
    SETTINGS_DIALOG.screenshot_png =
        button(hwnd, ID_SETTINGS_SCREENSHOT_PNG, "PNG", 234, 686, 88, 32);
    SETTINGS_DIALOG.screenshot_jpg =
        button(hwnd, ID_SETTINGS_SCREENSHOT_JPG, "JPG", 330, 686, 88, 32);
    set_screenshot_format_buttons(&settings.screenshot_save_format);
    note_label(hwnd, "保存目录", 24, 739, 78, 20);
    SETTINGS_DIALOG.screenshot_folder =
        edit_box(hwnd, ID_SETTINGS_SCREENSHOT_FOLDER, 110, 730, 360, 30);
    let screenshot_folder = setting_or_default(
        &settings.screenshot_save_folder,
        &default_screenshot_folder().to_string_lossy(),
    );
    SetWindowTextW(
        SETTINGS_DIALOG.screenshot_folder,
        wide(&screenshot_folder).as_ptr(),
    );
    button(
        hwnd,
        ID_SETTINGS_BROWSE_SCREENSHOT_FOLDER,
        "选择截图目录",
        486,
        730,
        34,
        30,
    );
    button(hwnd, ID_SETTINGS_CANCEL, "取消", 312, 790, 96, 36);
    button(hwnd, ID_SETTINGS_SAVE, "保存设置", 420, 790, 100, 36);
    set_theme(DARK_THEME.load(Ordering::SeqCst));
}

pub fn accent() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(107, 171, 255)
    } else {
        rgb(34, 102, 204)
    }
}

pub fn border() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(65, 70, 77)
    } else {
        rgb(218, 224, 231)
    }
}

pub fn surface() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(39, 43, 48)
    } else {
        rgb(255, 255, 255)
    }
}

pub unsafe fn rounded(hdc: Hdc, rect: Rect, fill: u32, stroke: u32, radius: i32) {
    let pen = CreatePen(PS_SOLID, 1, stroke);
    let brush = CreateSolidBrush(fill);
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, brush);
    RoundRect(
        hdc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}

#[derive(Clone, Copy)]
pub enum Icon {
    Document,
    Visit,
    Clipboard,
    Discussion,
    Activity,
    Certificate,
    Batch,
    Hospital,
    Orders,
    Sign,
    People,
    Phone,
    Nursing,
    Play,
    Repeat,
    Magnet,
    Sun,
    Moon,
    Broom,
    Settings,
    Stop,
    Chevron,
    ChevronUp,
    Folder,
    Screenshot,
}

pub fn button_icon(id: i32) -> Option<Icon> {
    Some(match id {
        ID_TAB_TEMPLATES | ID_FIRST_COURSE | ID_POST_FIRST | ID_DISCHARGE_RECORD => Icon::Document,
        ID_TAB_SHORTCUTS | ID_SHORTCUT_VT => Icon::Play,
        ID_TAB_INFO => Icon::People,
        ID_SENIOR_FIRST | ID_POST_SENIOR_FIRST => Icon::Visit,
        ID_PREOP_SUMMARY | ID_CLIPBOARD_AUTO => Icon::Clipboard,
        ID_SCREENSHOT_HOTKEY => Icon::Screenshot,
        ID_PREOP_DISCUSSION => Icon::Discussion,
        ID_POST_DAILY => Icon::Activity,
        ID_DISCHARGE_CERT => Icon::Certificate,
        ID_SHORTCUT_CREATE_ALL | ID_SHORTCUT_CREATE_POSTOP => Icon::Batch,
        ID_SHORTCUT_MEDICAL_LAUNCH => Icon::Hospital,
        ID_SHORTCUT_ORDER_LAUNCH | ID_SHORTCUT_SAVE_ORDER => Icon::Orders,
        ID_SHORTCUT_REMOTE_SIGN => Icon::Sign,
        ID_ACCOUNT_QUERY | ID_SEARCH_PANEL => Icon::People,
        ID_PHONE_QUERY => Icon::Phone,
        ID_NURSING_LAUNCH => Icon::Nursing,
        ID_SHORTCUT_CLINICAL_CONTINUE => Icon::Repeat,
        ID_DOCK_TOGGLE => Icon::Magnet,
        ID_THEME_TOGGLE => {
            if DARK_THEME.load(Ordering::SeqCst) {
                Icon::Sun
            } else {
                Icon::Moon
            }
        }
        ID_CLEANUP_RUNNING_APPS => Icon::Broom,
        ID_SETTINGS_OPEN_MAIN => Icon::Settings,
        ID_STOP => Icon::Stop,
        ID_SETTINGS_BROWSE_MEDICAL
        | ID_SETTINGS_BROWSE_ORDER
        | ID_SETTINGS_BROWSE_NURSING
        | ID_SETTINGS_BROWSE_SCREENSHOT_FOLDER => Icon::Folder,
        _ => return None,
    })
}

pub unsafe fn icon(hdc: Hdc, kind: Icon, x: i32, y: i32, size: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, if size >= 18 { 2 } else { 1 }, color);
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, GetStockObject(5));
    let line = |points: &[(i32, i32)]| {
        if let Some(&(a, b)) = points.first() {
            MoveToEx(hdc, x + a * size / 24, y + b * size / 24, null_mut());
            for &(a, b) in &points[1..] {
                LineTo(hdc, x + a * size / 24, y + b * size / 24);
            }
        }
    };
    let circle = |a, b, c, d| {
        Ellipse(
            hdc,
            x + a * size / 24,
            y + b * size / 24,
            x + c * size / 24,
            y + d * size / 24,
        );
    };
    match kind {
        Icon::Document | Icon::Certificate | Icon::Batch => {
            line(&[(6, 3), (15, 3), (20, 8), (20, 21), (6, 21), (6, 3)]);
            line(&[(15, 3), (15, 8), (20, 8)]);
            line(&[(9, 12), (16, 12)]);
            line(&[(9, 16), (15, 16)]);
            if matches!(kind, Icon::Batch) {
                line(&[(3, 6), (3, 23), (16, 23)]);
            }
            if matches!(kind, Icon::Certificate) {
                circle(12, 14, 20, 22);
            }
        }
        Icon::Visit | Icon::People => {
            circle(7, 2, 15, 10);
            line(&[(3, 21), (3, 17), (6, 13), (16, 13), (19, 17), (19, 21)]);
            if matches!(kind, Icon::Visit) {
                line(&[(17, 7), (23, 7)]);
                line(&[(20, 4), (20, 10)]);
            } else {
                line(&[(18, 3), (21, 5), (21, 9)]);
                line(&[(21, 13), (23, 16), (23, 21)]);
            }
        }
        Icon::Phone => {
            line(&[
                (6, 3),
                (10, 3),
                (12, 8),
                (9, 11),
                (14, 16),
                (17, 13),
                (21, 15),
                (21, 19),
                (18, 22),
                (13, 22),
                (4, 13),
                (2, 8),
                (3, 4),
                (6, 3),
            ]);
        }
        Icon::Clipboard | Icon::Orders => {
            line(&[(7, 4), (4, 4), (4, 22), (20, 22), (20, 4), (17, 4)]);
            line(&[(8, 2), (16, 2), (16, 7), (8, 7), (8, 2)]);
            if matches!(kind, Icon::Orders) {
                line(&[(8, 14), (11, 17), (17, 11)]);
            } else {
                line(&[(8, 12), (16, 12)]);
                line(&[(8, 17), (14, 17)]);
            }
        }
        Icon::Discussion => {
            line(&[
                (3, 3),
                (21, 3),
                (21, 17),
                (10, 17),
                (5, 22),
                (5, 17),
                (3, 17),
                (3, 3),
            ]);
            line(&[(7, 8), (17, 8)]);
            line(&[(7, 12), (14, 12)]);
        }
        Icon::Activity => {
            line(&[(1, 12), (6, 12), (9, 4), (14, 20), (18, 12), (23, 12)]);
        }
        Icon::Hospital | Icon::Nursing => {
            line(&[(5, 22), (5, 3), (19, 3), (19, 22)]);
            line(&[(2, 22), (22, 22)]);
            line(&[(9, 8), (15, 8)]);
            line(&[(12, 5), (12, 11)]);
            line(&[(10, 22), (10, 16), (14, 16), (14, 22)]);
        }
        Icon::Sign => {
            line(&[
                (4, 17),
                (3, 22),
                (8, 21),
                (22, 7),
                (18, 3),
                (4, 17),
                (8, 21),
            ]);
            line(&[(15, 6), (19, 10)]);
            line(&[(12, 22), (23, 22)]);
        }
        Icon::Play => {
            line(&[(7, 3), (21, 12), (7, 21), (7, 3)]);
        }
        Icon::Repeat => {
            line(&[(3, 10), (3, 5), (20, 5), (16, 1)]);
            line(&[(20, 5), (16, 9)]);
            line(&[(21, 14), (21, 19), (4, 19), (8, 23)]);
            line(&[(4, 19), (8, 15)]);
        }
        Icon::Magnet => {
            line(&[
                (3, 3),
                (3, 14),
                (6, 20),
                (12, 22),
                (18, 20),
                (21, 14),
                (21, 3),
                (15, 3),
                (15, 14),
                (12, 16),
                (9, 14),
                (9, 3),
                (3, 3),
            ]);
            line(&[(3, 8), (9, 8)]);
            line(&[(15, 8), (21, 8)]);
        }
        Icon::Sun => {
            circle(7, 7, 17, 17);
            for (a, b, c, d) in [
                (12, 1, 12, 4),
                (12, 20, 12, 23),
                (1, 12, 4, 12),
                (20, 12, 23, 12),
                (4, 4, 6, 6),
                (18, 18, 20, 20),
                (4, 20, 6, 18),
                (18, 6, 20, 4),
            ] {
                line(&[(a, b), (c, d)]);
            }
        }
        Icon::Moon => {
            line(&[
                (17, 3),
                (12, 3),
                (7, 5),
                (4, 9),
                (3, 14),
                (5, 19),
                (10, 22),
                (15, 22),
                (20, 19),
                (22, 15),
                (17, 16),
                (12, 13),
                (11, 8),
                (13, 4),
                (17, 3),
            ]);
        }
        Icon::Broom => {
            line(&[(20, 2), (11, 12)]);
            line(&[(8, 10), (15, 16), (11, 22), (2, 18), (8, 10)]);
            line(&[(7, 14), (4, 19)]);
            line(&[(10, 16), (7, 20)]);
            line(&[(14, 22), (22, 22)]);
        }
        Icon::Settings => {
            circle(8, 8, 16, 16);
            line(&[
                (9, 2),
                (15, 2),
                (16, 6),
                (20, 7),
                (22, 11),
                (19, 14),
                (19, 18),
                (15, 21),
                (12, 19),
                (8, 21),
                (4, 18),
                (5, 14),
                (2, 11),
                (4, 7),
                (8, 6),
                (9, 2),
            ]);
        }
        Icon::Stop => {
            line(&[
                (6, 4),
                (18, 4),
                (21, 7),
                (21, 17),
                (18, 20),
                (6, 20),
                (3, 17),
                (3, 7),
                (6, 4),
            ]);
            line(&[(9, 8), (15, 8), (15, 16), (9, 16), (9, 8)]);
        }
        Icon::Chevron => {
            line(&[(4, 8), (12, 16), (20, 8)]);
        }
        Icon::ChevronUp => {
            line(&[(4, 16), (12, 8), (20, 16)]);
        }
        Icon::Folder => {
            line(&[(2, 20), (2, 4), (9, 4), (12, 7), (21, 7), (21, 10)]);
            line(&[(2, 20), (6, 10), (23, 10), (19, 20), (2, 20)]);
        }
        Icon::Screenshot => {
            line(&[(3, 9), (3, 3), (9, 3)]);
            line(&[(15, 3), (21, 3), (21, 9)]);
            line(&[(21, 15), (21, 21), (15, 21)]);
            line(&[(9, 21), (3, 21), (3, 15)]);
            line(&[(7, 8), (17, 8), (17, 17), (7, 17), (7, 8)]);
        }
    }
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

#[repr(C)]
struct ToolInfo {
    size: u32,
    flags: u32,
    hwnd: Hwnd,
    id: usize,
    rect: Rect,
    instance: Hinstance,
    text: *mut u16,
    param: Lparam,
    reserved: *mut std::ffi::c_void,
}

pub unsafe fn tooltip(owner: Hwnd, control: Hwnd, text: &str) {
    let tip = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide("tooltips_class32").as_ptr(),
        null(),
        WS_POPUP | 1,
        0,
        0,
        0,
        0,
        owner,
        0,
        0,
        null_mut(),
    );
    if tip == 0 {
        return;
    }
    let mut text = wide(text);
    let info = ToolInfo {
        size: size_of::<ToolInfo>() as u32,
        flags: 0x11,
        hwnd: owner,
        id: control as usize,
        rect: Rect::default(),
        instance: 0,
        text: text.as_mut_ptr(),
        param: 0,
        reserved: null_mut(),
    };
    SendMessageW(tip, 0x0432, 0, &info as *const _ as Lparam);
    SendMessageW(tip, 0x0418, 0, 280);
}

pub unsafe fn info_controls(hwnd: Hwnd) {
    register_info_control(note_label(hwnd, "数据查询", 20, 140, 180, 20));
    register_info_control(button(
        hwnd,
        ID_ACCOUNT_QUERY,
        "账号查询\n姓名 / 工号 · 全院人员",
        18,
        170,
        306,
        64,
    ));
    register_info_control(button(
        hwnd,
        ID_SEARCH_PANEL,
        "检验查询\n项目明细 · 检验室 / 模板",
        18,
        246,
        306,
        64,
    ));
    register_info_control(button(
        hwnd,
        ID_PHONE_QUERY,
        "院内电话\n科室 / 项目 · 电话号码",
        18,
        322,
        306,
        64,
    ));
    register_info_control(note_label(
        hwnd,
        "点击展开查询面板，再次点击收起。",
        20,
        404,
        306,
        20,
    ));
    register_info_control(note_label(
        hwnd,
        "查询面板打开期间主界面不会回缩。",
        20,
        430,
        306,
        20,
    ));
}

pub unsafe fn main_controls(hwnd: Hwnd) {
    for (id, text, x, y, w) in [
        (ID_FIRST_COURSE, "首次病程", 18, 156, 149),
        (ID_SENIOR_FIRST, "首次查房", 175, 156, 149),
        (ID_PREOP_SUMMARY, "术前小结", 18, 198, 149),
        (ID_PREOP_DISCUSSION, "术前讨论", 175, 198, 149),
        (ID_POST_FIRST, "术后首程", 18, 240, 149),
        (ID_POST_SENIOR_FIRST, "术后首次上级查房", 175, 240, 149),
        (ID_POST_DAILY, "术后日常", 18, 282, 306),
        (ID_DISCHARGE_CERT, "诊断证明", 18, 324, 149),
        (ID_DISCHARGE_RECORD, "出院记录", 175, 324, 149),
    ] {
        register_template_control(button(hwnd, id, text, x, y, w, 36));
    }
    APP.disease_toggle = button(hwnd, ID_DISEASE_TOGGLE, "疾病：通用 ▼", 18, 110, 306, 32);
    register_template_control(APP.disease_toggle);
    APP.disease_popup = selection_popup(hwnd, 276, 436);
    APP.disease_list = popup_listbox(APP.disease_popup, ID_DISEASE_LIST, 270, 430, &DISEASE_ITEMS);
    show_disease_dropdown(false);
    register_template_control(button(
        hwnd,
        ID_SHORTCUT_CREATE_ALL,
        "一键创建术前病程",
        18,
        380,
        306,
        38,
    ));
    register_template_control(note_label(hwnd, "入院日期", 20, 434, 74, 20));
    APP.create_all_base_time = date_picker(hwnd, ID_CREATE_ALL_BASE_TIME, 108, 426, 216, 30);
    register_template_control(APP.create_all_base_time);
    APP.attending_superior = button(
        hwnd,
        ID_ATTENDING_SUPERIOR,
        "主治：裴傲 ▼",
        18,
        466,
        149,
        32,
    );
    APP.chief_superior = button(hwnd, ID_CHIEF_SUPERIOR, "主任：裴傲 ▼", 175, 466, 149, 32);
    register_template_control(APP.attending_superior);
    register_template_control(APP.chief_superior);
    register_template_control(button(
        hwnd,
        ID_SHORTCUT_CREATE_POSTOP,
        "一键创建术后病程",
        18,
        510,
        306,
        38,
    ));
    register_template_control(note_label(hwnd, "手术日期", 20, 564, 74, 20));
    APP.postop_base_time = date_picker(hwnd, ID_POSTOP_BASE_TIME, 108, 556, 216, 30);
    register_template_control(APP.postop_base_time);
    register_template_control(note_label(hwnd, "病情选项", 20, 603, 120, 20));
    APP.htn = checkbox(hwnd, ID_HTN, "高血压", 18, 628, 140, 26);
    APP.dm = checkbox(hwnd, ID_DM, "糖尿病", 175, 628, 140, 26);
    APP.fast_hr = checkbox(hwnd, ID_FAST_HR, "心率快", 18, 656, 140, 26);
    APP.severe = checkbox(hwnd, ID_SEVERE, "病重", 175, 656, 140, 26);
    for control in [APP.htn, APP.dm, APP.fast_hr, APP.severe] {
        register_template_control(control);
    }
    APP.skip_reminder = checkbox(hwnd, ID_SKIP_REMINDER, "取消切换光标提醒", 18, 688, 240, 26);
    register_template_control(APP.skip_reminder);
    register_template_control(button(
        hwnd,
        ID_STOP,
        "停止输入  右Ctrl+右Alt",
        18,
        726,
        306,
        34,
    ));

    APP.save_order_hotkey = checkbox(
        hwnd,
        ID_SHORTCUT_SAVE_ORDER,
        "医嘱快捷保存 · 已关闭\nInsert",
        18,
        114,
        306,
        56,
    );
    APP.clipboard_auto = checkbox(
        hwnd,
        ID_CLIPBOARD_AUTO,
        "剪贴板自动输入 · 已关闭\nCtrl+Alt+V",
        18,
        178,
        306,
        56,
    );
    APP.screenshot_hotkey = checkbox(
        hwnd,
        ID_SCREENSHOT_HOTKEY,
        "区域截图 · 已关闭\nAlt+A",
        18,
        242,
        306,
        56,
    );
    register_shortcut_control(APP.save_order_hotkey);
    register_shortcut_control(APP.clipboard_auto);
    register_shortcut_control(APP.screenshot_hotkey);
    register_shortcut_control(note_label(hwnd, "临床路径", 20, 320, 180, 20));
    register_shortcut_control(button(
        hwnd,
        ID_SHORTCUT_VT,
        "单个\nAlt+F1",
        18,
        348,
        124,
        48,
    ));
    register_shortcut_control(button(
        hwnd,
        ID_SHORTCUT_CLINICAL_CONTINUE,
        "持续\nAlt+F2",
        150,
        348,
        124,
        48,
    ));
    APP.clinical_loop_count = edit_box(hwnd, ID_CLINICAL_LOOP_COUNT, 282, 358, 42, 28);
    register_shortcut_control(APP.clinical_loop_count);
    register_shortcut_control(note_label(hwnd, "系统启动", 20, 420, 180, 20));
    for (id, text, x, y, w) in [
        (ID_SHORTCUT_MEDICAL_LAUNCH, "病历系统", 18, 448, 149),
        (ID_SHORTCUT_ORDER_LAUNCH, "医嘱系统", 175, 448, 149),
        (ID_SHORTCUT_REMOTE_SIGN, "服务端一键签名", 18, 494, 306),
        (ID_NURSING_LAUNCH, "远卓护理", 18, 640, 149),
    ] {
        register_shortcut_control(button(hwnd, id, text, x, y, w, 38));
    }
    register_shortcut_control(note_label(hwnd, "账号", 20, 553, 66, 20));
    APP.login_user = edit_box(hwnd, ID_LOGIN_USER, 88, 546, 236, 30);
    register_shortcut_control(APP.login_user);
    register_shortcut_control(note_label(hwnd, "密码", 20, 595, 66, 20));
    APP.login_pass = edit_box(hwnd, ID_LOGIN_PASS, 88, 588, 236, 30);
    register_shortcut_control(APP.login_pass);
    register_shortcut_control(note_label(hwnd, "病房楼", 20, 704, 62, 20));
    APP.ward_building = button(hwnd, ID_WARD_BUILDING, "楼栋：C", 86, 696, 92, 32);
    register_shortcut_control(APP.ward_building);
    register_shortcut_control(note_label(hwnd, "层数", 194, 704, 42, 20));
    APP.ward_floor = button(hwnd, ID_WARD_FLOOR, "5楼", 240, 696, 84, 32);
    register_shortcut_control(APP.ward_floor);
    APP.startup_check = 0;
}
