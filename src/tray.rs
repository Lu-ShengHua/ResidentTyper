use super::*;

// extracted from main.rs lines 2846-3072
pub unsafe fn add_tray_icon(hwnd: Hwnd, icon: isize) {
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = hwnd;
    data.id = TRAY_ICON_ID;
    data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.callback_message = WM_TRAY_ICON;
    data.icon = icon;
    copy_wide_to_fixed(APP_TITLE, &mut data.tip);
    if Shell_NotifyIconW(NIM_ADD, &mut data) != 0 {
        TRAY_ICON_ADDED.store(true, Ordering::SeqCst);
        data.timeout_or_version = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &mut data);
    }
}

pub unsafe fn remove_tray_icon(hwnd: Hwnd) {
    if !TRAY_ICON_ADDED.swap(false, Ordering::SeqCst) {
        return;
    }
    let mut data: NotifyIconDataW = zeroed();
    data.cb_size = size_of::<NotifyIconDataW>() as u32;
    data.hwnd = hwnd;
    data.id = TRAY_ICON_ID;
    Shell_NotifyIconW(NIM_DELETE, &mut data);
}

pub fn copy_wide_to_fixed<const N: usize>(text: &str, target: &mut [u16; N]) {
    let encoded: Vec<u16> = OsStr::new(text).encode_wide().collect();
    let count = encoded.len().min(N.saturating_sub(1));
    target[..count].copy_from_slice(&encoded[..count]);
    target[count] = 0;
}

pub unsafe fn minimize_to_tray() {
    if APP.hwnd == 0 {
        return;
    }
    DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
    SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
    show_disease_dropdown(false);
    show_superior_panel(false);
    hide_search_panel();
    if APP.account_popup != 0 {
        ShowWindow(APP.account_popup, SW_HIDE);
    }
    ShowWindow(APP.hwnd, SW_HIDE);
    log_event("主窗口已最小化到系统托盘");
}

pub unsafe fn restore_main_window() {
    if APP.hwnd == 0 {
        return;
    }
    ShowWindow(APP.hwnd, SW_RESTORE);
    ShowWindow(APP.hwnd, SW_SHOW);
    if DOCK_ENABLED.load(Ordering::SeqCst) {
        dock_to_edge(true);
    }
    BringWindowToTop(APP.hwnd);
    SetForegroundWindow(APP.hwnd);
    SetFocus(APP.hwnd);
    set_status("已从系统托盘恢复。");
}

pub unsafe fn set_taskbar_visible(visible: bool, save: bool) {
    TASKBAR_VISIBLE.store(visible, Ordering::SeqCst);
    if APP.hwnd == 0 {
        return;
    }
    let current = GetWindowLongPtrW(APP.hwnd, GWL_EXSTYLE) as u32;
    let next = if visible {
        (current | WS_EX_APPWINDOW) & !WS_EX_TOOLWINDOW
    } else {
        (current | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
    };
    if current != next {
        let was_visible = IsWindowVisible(APP.hwnd) != 0;
        if was_visible {
            ShowWindow(APP.hwnd, SW_HIDE);
        }
        SetWindowLongPtrW(APP.hwnd, GWL_EXSTYLE, next as isize);
        SetWindowPos(
            APP.hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        if was_visible {
            ShowWindow(APP.hwnd, SW_SHOW);
        }
    }
    if save {
        save_settings(&read_settings_from_ui());
    }
}

pub unsafe fn append_tray_menu_item(menu: Hmenu, id: i32, text: &str) {
    AppendMenuW(menu, MF_STRING, id as usize, wide(text).as_ptr());
}

pub unsafe fn check_tray_menu_item(menu: Hmenu, id: i32, checked: bool) {
    if checked {
        CheckMenuItem(menu, id as u32, MF_CHECKED);
    }
}

pub unsafe fn show_tray_menu() {
    if APP.hwnd == 0 {
        return;
    }
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    append_tray_menu_item(menu, ID_TRAY_SHOW, "显示窗口");
    append_tray_menu_item(menu, ID_TRAY_SETTINGS, "设置...");
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    append_tray_menu_item(menu, ID_TRAY_TASKBAR, "在任务栏显示");
    CheckMenuItem(
        menu,
        ID_TRAY_TASKBAR as u32,
        if TASKBAR_VISIBLE.load(Ordering::SeqCst) {
            MF_CHECKED
        } else {
            0
        },
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    append_tray_menu_item(menu, ID_TRAY_DOCK, "启用吸附");
    check_tray_menu_item(menu, ID_TRAY_DOCK, DOCK_ENABLED.load(Ordering::SeqCst));
    append_tray_menu_item(menu, ID_TRAY_DAY, "日间模式");
    append_tray_menu_item(menu, ID_TRAY_NIGHT, "夜间模式");
    check_tray_menu_item(menu, ID_TRAY_DAY, !DARK_THEME.load(Ordering::SeqCst));
    check_tray_menu_item(menu, ID_TRAY_NIGHT, DARK_THEME.load(Ordering::SeqCst));
    append_tray_menu_item(menu, ID_TRAY_STARTUP, "开机启动");
    check_tray_menu_item(menu, ID_TRAY_STARTUP, is_startup_enabled());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    append_tray_menu_item(menu, ID_TRAY_EXIT, "退出");

    let mut cursor = Point { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    SetForegroundWindow(APP.hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD,
        cursor.x,
        cursor.y,
        0,
        APP.hwnd,
        null(),
    );
    DestroyMenu(menu);

    match command {
        ID_TRAY_SHOW => restore_main_window(),
        ID_TRAY_SETTINGS => {
            show_settings_window();
        }
        ID_TRAY_TASKBAR => {
            let visible = !TASKBAR_VISIBLE.load(Ordering::SeqCst);
            set_taskbar_visible(visible, true);
            set_status(if visible {
                "已允许主窗口显示在任务栏。"
            } else {
                "已隐藏主窗口的任务栏按钮。"
            });
        }
        ID_TRAY_DOCK => {
            let enabled = !DOCK_ENABLED.load(Ordering::SeqCst);
            set_dock_enabled(enabled);
            save_settings(&read_settings_from_ui());
        }
        ID_TRAY_DAY => {
            set_theme(false);
            save_settings(&read_settings_from_ui());
        }
        ID_TRAY_NIGHT => {
            set_theme(true);
            save_settings(&read_settings_from_ui());
        }
        ID_TRAY_STARTUP => {
            let enabled = !is_startup_enabled();
            if set_startup_enabled(enabled) {
                set_checkbox(ID_STARTUP_CHECK, APP.startup_check, enabled);
                save_settings(&read_settings_from_ui());
            } else {
                set_status("开机自启动设置失败。");
            }
        }
        ID_TRAY_EXIT => {
            PostMessageW(APP.hwnd, WM_CLOSE, 0, 0);
        }
        _ => {}
    }
}

pub unsafe fn api_doc_index_from_hwnd(hwnd: Hwnd) -> Option<usize> {
    (0..API_DOC_COUNT).find(|&index| APP.api_doc_rows[index] == hwnd)
}

pub unsafe fn show_api_doc_context_menu(index: usize) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    append_tray_menu_item(menu, ID_API_CONTEXT_WRITEBACK, "写回病历系统");
    let mut cursor = Point { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    SetForegroundWindow(APP.hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD,
        cursor.x,
        cursor.y,
        0,
        APP.hwnd,
        null(),
    );
    DestroyMenu(menu);
    if command == ID_API_CONTEXT_WRITEBACK {
        writeback_api_doc(index);
    }
}


