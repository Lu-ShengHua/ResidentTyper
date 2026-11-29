use super::*;

// extracted from main.rs lines 2343-2845
pub unsafe fn set_screenshot_format_buttons(format: &str) {
    let selected = normalized_screenshot_format(format);
    for (id, control, value) in [
        (
            ID_SETTINGS_SCREENSHOT_NONE,
            SETTINGS_DIALOG.screenshot_none,
            "none",
        ),
        (
            ID_SETTINGS_SCREENSHOT_PNG,
            SETTINGS_DIALOG.screenshot_png,
            "png",
        ),
        (
            ID_SETTINGS_SCREENSHOT_JPG,
            SETTINGS_DIALOG.screenshot_jpg,
            "jpg",
        ),
    ] {
        set_checkbox(id, control, selected == value);
    }
}

pub fn selected_screenshot_format() -> &'static str {
    if checkbox_checked(ID_SETTINGS_SCREENSHOT_PNG) {
        "png"
    } else if checkbox_checked(ID_SETTINGS_SCREENSHOT_JPG) {
        "jpg"
    } else {
        "none"
    }
}

pub fn default_screenshot_folder() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("截图")
}

pub unsafe fn choose_executable_file(owner: Hwnd, title: &str, current: &str) -> Option<String> {
    let mut file_buf = [0u16; 1024];
    let current_wide: Vec<u16> = OsStr::new(current).encode_wide().collect();
    let count = current_wide.len().min(file_buf.len() - 1);
    file_buf[..count].copy_from_slice(&current_wide[..count]);

    let filter = wide_double_null(&[
        "程序或脚本 (*.exe;*.bat;*.cmd)",
        "*.exe;*.bat;*.cmd",
        "所有文件 (*.*)",
        "*.*",
    ]);
    let title_w = wide(title);
    let mut ofn: OpenFileNameW = zeroed();
    ofn.l_struct_size = size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.lpstr_filter = filter.as_ptr();
    ofn.lpstr_file = file_buf.as_mut_ptr();
    ofn.n_max_file = file_buf.len() as u32;
    ofn.lpstr_title = title_w.as_ptr();
    ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    if GetOpenFileNameW(&mut ofn) == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&ch| ch == 0).unwrap_or(0);
    Some(
        OsString::from_wide(&file_buf[..len])
            .to_string_lossy()
            .to_string(),
    )
}

pub unsafe fn choose_folder(owner: Hwnd, title: &str) -> Option<String> {
    let mut display_name = [0u16; 260];
    let title_w = wide(title);
    let mut info = BrowseInfoW {
        hwnd_owner: owner,
        pidl_root: 0,
        psz_display_name: display_name.as_mut_ptr(),
        lpsz_title: title_w.as_ptr(),
        flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        callback: null_mut(),
        l_param: 0,
        image: 0,
    };
    let item = SHBrowseForFolderW(&mut info);
    if item == 0 {
        return None;
    }
    let mut path = [0u16; 1024];
    let ok = SHGetPathFromIDListW(item, path.as_mut_ptr()) != 0;
    CoTaskMemFree(item as *mut _);
    if !ok {
        return None;
    }
    let len = path.iter().position(|value| *value == 0).unwrap_or(0);
    Some(
        OsString::from_wide(&path[..len])
            .to_string_lossy()
            .to_string(),
    )
}

pub unsafe fn date_picker(hwnd: Hwnd, id: i32, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    ui::field_frame(hwnd, id, x, y, w, h);
    let control = CreateWindowExW(
        0,
        wide("SysDateTimePick32").as_ptr(),
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        x + 6,
        y + 3,
        w - 12,
        h - 6,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, MAIN_FONT);
    let format = wide("yyyy-MM-dd");
    SendMessageW(control, DTM_SETFORMATW, 0, format.as_ptr() as Lparam);
    apply_rounded_region(control, w - 12, h - 6, 8);
    SetWindowPos(
        control,
        HWND_TOP,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    control
}

pub unsafe fn selection_popup(owner: Hwnd, w: i32, h: i32) -> Hwnd {
    let popup = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide(SELECTION_POPUP_CLASS).as_ptr(),
        wide("").as_ptr(),
        WS_POPUP,
        0,
        0,
        w,
        h,
        owner,
        0,
        0,
        null_mut(),
    );
    let corner = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        popup,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        size_of::<i32>() as u32,
    );
    apply_rounded_region(popup, w, h, 14);
    popup
}

pub unsafe fn popup_listbox<S: AsRef<str>>(popup: Hwnd, id: i32, w: i32, h: i32, items: &[S]) -> Hwnd {
    let control = CreateWindowExW(
        0,
        wide("LISTBOX").as_ptr(),
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT,
        3,
        3,
        w,
        h,
        popup,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, MAIN_FONT);
    apply_rounded_region(control, w, h, 10);
    for item in items {
        let text = wide(item.as_ref());
        SendMessageW(control, LB_ADDSTRING, 0, text.as_ptr() as Lparam);
    }
    SendMessageW(control, LB_SETCURSEL, 0, 0);
    control
}

pub unsafe fn apply_rounded_region(hwnd: Hwnd, width: i32, height: i32, radius: i32) {
    if hwnd == 0 || width <= 0 || height <= 0 {
        return;
    }
    let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
    if region != 0 {
        SetWindowRgn(hwnd, region, 1);
    }
}

pub unsafe fn label(hwnd: Hwnd, text: &str, x: i32, y: i32, w: i32, h: i32, title: bool) -> Hwnd {
    let control = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        h,
        hwnd,
        0,
        0,
        null_mut(),
    );
    apply_font(control, if title { TITLE_FONT } else { MAIN_FONT });
    control
}

pub unsafe fn note_label(hwnd: Hwnd, text: &str, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    let control = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        h,
        hwnd,
        0,
        0,
        null_mut(),
    );
    apply_font(control, NOTE_FONT);
    control
}

pub unsafe fn register_template_control(hwnd: Hwnd) {
    if TEMPLATE_CONTROL_COUNT < TEMPLATE_CONTROL_LIMIT {
        TEMPLATE_CONTROLS[TEMPLATE_CONTROL_COUNT] = hwnd;
        TEMPLATE_CONTROL_COUNT += 1;
    }
}

pub unsafe fn register_shortcut_control(hwnd: Hwnd) {
    if SHORTCUT_CONTROL_COUNT < SHORTCUT_CONTROL_LIMIT {
        SHORTCUT_CONTROLS[SHORTCUT_CONTROL_COUNT] = hwnd;
        SHORTCUT_CONTROL_COUNT += 1;
    }
}

pub unsafe fn register_info_control(hwnd: Hwnd) {
    if INFO_CONTROL_COUNT < INFO_CONTROL_LIMIT {
        INFO_CONTROLS[INFO_CONTROL_COUNT] = hwnd;
        INFO_CONTROL_COUNT += 1;
    }
}

pub unsafe fn register_api_control(hwnd: Hwnd) {
    if API_CONTROL_COUNT < API_CONTROL_LIMIT {
        API_CONTROLS[API_CONTROL_COUNT] = hwnd;
        API_CONTROL_COUNT += 1;
    }
}

pub fn api_doc_row_text(index: usize, generated: bool) -> String {
    let name = API_DOC_NAMES.get(index).copied().unwrap_or("模板");
    format!(
        "{}    {}",
        name,
        if generated { "已生成" } else { "未生成" }
    )
}

pub fn api_doc_is_generated(index: usize) -> bool {
    API_DOC_GENERATED_MASK.load(Ordering::SeqCst) & (1 << index) != 0
}

pub unsafe fn refresh_api_doc_rows() {
    for index in 0..API_DOC_COUNT {
        let hwnd = APP.api_doc_rows[index];
        if hwnd != 0 {
            SetWindowTextW(
                hwnd,
                wide(&api_doc_row_text(index, api_doc_is_generated(index))).as_ptr(),
            );
            InvalidateRect(hwnd, null(), 1);
        }
    }
}

pub unsafe fn reset_api_patient_workspace() {
    API_DOC_GENERATED_MASK.store(0, Ordering::SeqCst);
    API_CONTEXT_DOC_INDEX.store(-1, Ordering::SeqCst);
    refresh_api_doc_rows();
}

pub fn generated_api_doc_text(index: usize) -> String {
    let name = API_DOC_NAMES.get(index).copied().unwrap_or("模板");
    format!("【{}】\r\n此处将写入 API 生成后的针对性病历内容。", name)
}

pub unsafe fn writeback_api_doc(index: usize) {
    if index >= API_DOC_COUNT {
        return;
    }
    if !api_doc_is_generated(index) {
        set_status("该模板尚未生成，不能写回。");
        return;
    }
    let text = generated_api_doc_text(index);
    STOP_TYPING.store(false, Ordering::SeqCst);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(2));
        type_text(&text);
    });
    set_status("2 秒后写回选中的 API 模板。");
}

pub unsafe fn show_template_page(show_templates: bool) {
    resize_main_window_for_page(DEFAULT_WINDOW_W, DEFAULT_WINDOW_H);
    API_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    INFO_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    TEMPLATE_PAGE_VISIBLE.store(show_templates, Ordering::SeqCst);
    ShowWindow(APP.tab_templates, 5);
    ShowWindow(APP.tab_shortcuts, 5);
    ShowWindow(APP.tab_info, 5);
    ShowWindow(APP.tab_api, 0);
    ShowWindow(APP.divider, 5);
    SendMessageW(
        APP.tab_templates,
        BM_SETCHECK,
        if show_templates { 1 } else { 0 },
        0,
    );
    SendMessageW(
        APP.tab_shortcuts,
        BM_SETCHECK,
        if show_templates { 0 } else { 1 },
        0,
    );
    SendMessageW(APP.tab_info, BM_SETCHECK, 0, 0);
    InvalidateRect(APP.tab_templates, null(), 1);
    InvalidateRect(APP.tab_shortcuts, null(), 1);
    InvalidateRect(APP.tab_info, null(), 1);
    InvalidateRect(APP.tab_api, null(), 1);
    for i in 0..TEMPLATE_CONTROL_COUNT {
        ShowWindow(TEMPLATE_CONTROLS[i], if show_templates { 5 } else { 0 });
    }
    for i in 0..SHORTCUT_CONTROL_COUNT {
        ShowWindow(SHORTCUT_CONTROLS[i], if show_templates { 0 } else { 5 });
    }
    for i in 0..INFO_CONTROL_COUNT {
        ShowWindow(INFO_CONTROLS[i], 0);
    }
    for i in 0..API_CONTROL_COUNT {
        ShowWindow(API_CONTROLS[i], 0);
    }
    DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
    SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
    show_disease_dropdown(false);
    show_superior_panel(false);
}

pub unsafe fn show_info_page() {
    resize_main_window_for_page(DEFAULT_WINDOW_W, DEFAULT_WINDOW_H);
    API_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    TEMPLATE_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    INFO_PAGE_VISIBLE.store(true, Ordering::SeqCst);
    ShowWindow(APP.tab_templates, 5);
    ShowWindow(APP.tab_shortcuts, 5);
    ShowWindow(APP.tab_info, 5);
    ShowWindow(APP.tab_api, 0);
    ShowWindow(APP.divider, 5);
    SendMessageW(APP.tab_templates, BM_SETCHECK, 0, 0);
    SendMessageW(APP.tab_shortcuts, BM_SETCHECK, 0, 0);
    SendMessageW(APP.tab_info, BM_SETCHECK, 1, 0);
    SendMessageW(APP.tab_api, BM_SETCHECK, 0, 0);
    InvalidateRect(APP.tab_templates, null(), 1);
    InvalidateRect(APP.tab_shortcuts, null(), 1);
    InvalidateRect(APP.tab_info, null(), 1);
    InvalidateRect(APP.tab_api, null(), 1);
    for i in 0..TEMPLATE_CONTROL_COUNT {
        ShowWindow(TEMPLATE_CONTROLS[i], 0);
    }
    for i in 0..SHORTCUT_CONTROL_COUNT {
        ShowWindow(SHORTCUT_CONTROLS[i], 0);
    }
    for i in 0..INFO_CONTROL_COUNT {
        ShowWindow(INFO_CONTROLS[i], 5);
    }
    for i in 0..API_CONTROL_COUNT {
        ShowWindow(API_CONTROLS[i], 0);
    }
    DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
    SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
    show_disease_dropdown(false);
    show_superior_panel(false);
}

pub unsafe fn show_api_page() {
    resize_main_window_for_page(API_WINDOW_W, API_WINDOW_H);
    API_PAGE_VISIBLE.store(true, Ordering::SeqCst);
    TEMPLATE_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    INFO_PAGE_VISIBLE.store(false, Ordering::SeqCst);
    ShowWindow(APP.tab_templates, 0);
    ShowWindow(APP.tab_shortcuts, 0);
    ShowWindow(APP.tab_info, 0);
    ShowWindow(APP.tab_api, 0);
    ShowWindow(APP.divider, 0);
    DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
    SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
    show_disease_dropdown(false);
    show_superior_panel(false);
    SendMessageW(APP.tab_templates, BM_SETCHECK, 0, 0);
    SendMessageW(APP.tab_shortcuts, BM_SETCHECK, 0, 0);
    SendMessageW(APP.tab_info, BM_SETCHECK, 0, 0);
    SendMessageW(APP.tab_api, BM_SETCHECK, 1, 0);
    InvalidateRect(APP.tab_templates, null(), 1);
    InvalidateRect(APP.tab_shortcuts, null(), 1);
    InvalidateRect(APP.tab_info, null(), 1);
    InvalidateRect(APP.tab_api, null(), 1);
    for i in 0..TEMPLATE_CONTROL_COUNT {
        ShowWindow(TEMPLATE_CONTROLS[i], 0);
    }
    for i in 0..SHORTCUT_CONTROL_COUNT {
        ShowWindow(SHORTCUT_CONTROLS[i], 0);
    }
    for i in 0..INFO_CONTROL_COUNT {
        ShowWindow(INFO_CONTROLS[i], 0);
    }
    for i in 0..API_CONTROL_COUNT {
        ShowWindow(API_CONTROLS[i], 5);
    }
    refresh_api_doc_rows();
}

pub unsafe fn resize_main_window_for_page(width: i32, height: i32) {
    if APP.hwnd == 0 {
        return;
    }
    let mut rect = Rect::default();
    if GetWindowRect(APP.hwnd, &mut rect) == 0 {
        return;
    }
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let right = rect.right.min(screen_w);
    let x = if DOCK_EDGE.load(Ordering::SeqCst) == DOCK_EDGE_RIGHT {
        (right - width).max(0)
    } else {
        rect.left.max(0)
    };
    SetWindowPos(APP.hwnd, HWND_TOP, x, rect.top.max(0), width, height, 0);
    update_main_dock_region(true, height);
}

pub unsafe fn show_disease_dropdown(show: bool) {
    let show = show && TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst);
    if show {
        SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
        show_superior_panel(false);
    }
    if APP.disease_popup != 0 {
        if show {
            position_selection_popup(APP.disease_popup, APP.disease_toggle, 276, 436);
            ShowWindow(APP.disease_popup, 5);
            SetWindowPos(
                APP.disease_popup,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            SetFocus(APP.disease_list);
        } else {
            ShowWindow(APP.disease_popup, 0);
        }
    }
    if APP.disease_toggle != 0 {
        update_disease_button(show);
    }
}

pub unsafe fn show_superior_panel(show: bool) {
    let show = superior_panel_should_show(show, TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst));
    if show {
        DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
        show_disease_dropdown(false);
    }
    if APP.superior_popup != 0 {
        if show {
            let anchor = if SUPERIOR_TARGET.load(Ordering::SeqCst) == 0 {
                APP.attending_superior
            } else {
                APP.chief_superior
            };
            position_selection_popup(APP.superior_popup, anchor, 276, 332);
            ShowWindow(APP.superior_popup, 5);
            SetWindowPos(
                APP.superior_popup,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            SetFocus(APP.superior_list);
        } else {
            ShowWindow(APP.superior_popup, 0);
        }
    }
    if !show && APP.attending_superior != 0 && APP.chief_superior != 0 {
        set_superior_button_text(0, &selected_superior_name(0), false);
        set_superior_button_text(1, &selected_superior_name(1), false);
    }
}

pub fn superior_panel_should_show(requested: bool, template_page_visible: bool) -> bool {
    requested && template_page_visible
}

pub unsafe fn position_selection_popup(popup: Hwnd, anchor: Hwnd, popup_w: i32, popup_h: i32) {
    if anchor == 0 || popup == 0 {
        return;
    }

    let mut anchor_rect = Rect::default();
    if GetWindowRect(anchor, &mut anchor_rect) == 0 {
        return;
    }
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let (x, y) = selection_popup_origin(anchor_rect, screen_w, screen_h, popup_w, popup_h);
    SetWindowPos(popup, HWND_TOP, x, y, popup_w, popup_h, 0);
}

pub fn selection_popup_origin(
    anchor_rect: Rect,
    screen_w: i32,
    screen_h: i32,
    popup_w: i32,
    popup_h: i32,
) -> (i32, i32) {
    let max_x = (screen_w - popup_w - 4).max(4);
    let x = if anchor_rect.left + popup_w > screen_w - 4 {
        (anchor_rect.right - popup_w).clamp(4, max_x)
    } else {
        anchor_rect.left.clamp(4, max_x)
    };
    let below = anchor_rect.bottom + 4;
    let y = if below + popup_h <= screen_h - 4 {
        below
    } else {
        (anchor_rect.top - popup_h - 4).max(4)
    };
    (x, y)
}


