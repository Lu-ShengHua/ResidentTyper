use super::*;

// extracted from main.rs lines 3073-3676
pub unsafe fn dock_to_edge(visible: bool) {
    if APP.hwnd == 0 {
        return;
    }
    let mut rect = Rect::default();
    let (x, y) = dock_target_position(
        visible,
        if GetWindowRect(APP.hwnd, &mut rect) != 0 {
            Some(rect)
        } else {
            None
        },
    );
    SetWindowPos(
        APP.hwnd,
        HWND_TOP,
        x,
        y,
        DEFAULT_WINDOW_W,
        DEFAULT_WINDOW_H,
        0,
    );
    update_main_dock_region(visible, DEFAULT_WINDOW_H);
    DOCK_VISIBLE.store(visible, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(visible, Ordering::SeqCst);
    update_dock_button();
}

pub unsafe fn update_dock_state() {
    if !DOCK_ENABLED.load(Ordering::SeqCst) {
        hide_dock_handle_window();
        return;
    }
    sync_dock_to_current_display();
    if APP.hwnd == 0 || selection_popup_is_open() || search_panel_visible() {
        DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
        DOCK_VISIBLE.store(true, Ordering::SeqCst);
        DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
        animate_dock_step(true);
        return;
    }
    if DOCK_HANDLE_HWND != 0 && IsWindowVisible(DOCK_HANDLE_HWND) != 0 {
        return;
    }
    if IsWindowVisible(APP.hwnd) == 0 {
        return;
    }
    if SETTINGS_DIALOG.hwnd != 0 && IsWindowVisible(SETTINGS_DIALOG.hwnd) != 0 {
        DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
        DOCK_VISIBLE.store(true, Ordering::SeqCst);
        DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
        animate_dock_step(true);
        return;
    }
    if current_epoch_millis() < DOCK_SUSPEND_UNTIL_MS.load(Ordering::SeqCst) {
        DOCK_VISIBLE.store(true, Ordering::SeqCst);
        DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
        animate_dock_step(true);
        return;
    }
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let mut cursor = Point { x: 0, y: 0 };
    if GetCursorPos(&mut cursor) == 0 {
        return;
    }
    let mut rect = Rect::default();
    if GetWindowRect(APP.hwnd, &mut rect) == 0 {
        return;
    }
    update_dock_edge_from_position(rect);
    let hidden_or_hiding = !DOCK_TARGET_VISIBLE.load(Ordering::SeqCst);
    let expanded_keep_zone = DOCK_VISIBLE.load(Ordering::SeqCst)
        && cursor.x >= rect.left
        && cursor.x <= (rect.right + DOCK_PEEK_W).min(screen_w)
        && cursor.y >= rect.top
        && cursor.y <= rect.bottom;
    let inside_window = (!hidden_or_hiding
        && cursor.x >= rect.left
        && cursor.x <= rect.right
        && cursor.y >= rect.top
        && cursor.y <= rect.bottom)
        || expanded_keep_zone;
    let edge = DOCK_EDGE.load(Ordering::SeqCst);
    let cursor_wants_show = inside_window || cursor_in_dock_hot_zone(edge, cursor, rect, screen_w);
    let should_show = if cursor_wants_show {
        DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
        true
    } else {
        let delay = DOCK_HIDE_DELAY_MS.load(Ordering::SeqCst);
        if delay == 0 {
            DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
            false
        } else {
            let now = current_epoch_millis();
            let deadline = DOCK_HIDE_DEADLINE_MS.load(Ordering::SeqCst);
            if deadline == 0 {
                DOCK_HIDE_DEADLINE_MS.store(now.saturating_add(delay), Ordering::SeqCst);
                true
            } else {
                now < deadline
            }
        }
    };
    if !should_show && edge == DOCK_EDGE_RIGHT {
        hide_main_to_dock_handle();
        return;
    }
    DOCK_TARGET_VISIBLE.store(should_show, Ordering::SeqCst);
    animate_dock_step(should_show);
}

pub unsafe fn sync_dock_to_current_display() {
    let screen_w = GetSystemMetrics(SM_CXSCREEN).max(1);
    let screen_h = GetSystemMetrics(SM_CYSCREEN).max(1);
    let previous_w = DOCK_LAST_SCREEN_W.swap(screen_w, Ordering::SeqCst);
    let previous_h = DOCK_LAST_SCREEN_H.swap(screen_h, Ordering::SeqCst);
    if previous_w == 0 || previous_h == 0 || (previous_w == screen_w && previous_h == screen_h) {
        return;
    }

    DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
    log_event(&format!(
        "检测到显示器尺寸变化：{}x{} -> {}x{}，已重新计算右侧吸附位置",
        previous_w, previous_h, screen_w, screen_h
    ));

    if DOCK_HANDLE_HWND != 0 && IsWindowVisible(DOCK_HANDLE_HWND) != 0 {
        show_dock_handle_window();
        return;
    }
    if APP.hwnd == 0 {
        return;
    }
    let mut rect = Rect::default();
    let (x, y) = dock_target_position(
        DOCK_TARGET_VISIBLE.load(Ordering::SeqCst),
        if GetWindowRect(APP.hwnd, &mut rect) != 0 {
            Some(rect)
        } else {
            None
        },
    );
    SetWindowPos(
        APP.hwnd,
        HWND_TOP,
        x,
        y,
        DEFAULT_WINDOW_W,
        DEFAULT_WINDOW_H,
        0,
    );
}

pub fn cleanup_old_executables() {
    let Ok(root) = std::env::current_dir() else {
        return;
    };
    for file in [
        "resident_typer_update.exe",
        "resident_typer_update_pending.exe",
        "resident_typer_v1.3.28.exe",
        "resident_typer_v1.3.29.exe",
        "resident_typer_v1.3.30.exe",
        "resident_typer_v1.3.31.exe",
        "resident_typer_v1.3.32.exe",
        "resident_typer_v1.3.33.exe",
        "resident_typer_v1.3.34.exe",
        "resident_typer_v1.3.35.exe",
    ] {
        let _ = fs::remove_file(root.join(file));
    }
}

pub unsafe fn close_previous_instance() {
    let class_name = wide(APP_CLASS);
    let previous = FindWindowW(class_name.as_ptr(), null());
    if previous == 0 {
        return;
    }

    PostMessageW(previous, WM_CLOSE, 0, 0);
    for _ in 0..20 {
        if IsWindow(previous) == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

pub fn cursor_in_dock_hot_zone(edge: i32, cursor: Point, window: Rect, screen_w: i32) -> bool {
    match edge {
        DOCK_EDGE_TOP => {
            cursor.y <= DOCK_HOT_ZONE && cursor.x >= window.left && cursor.x <= window.right
        }
        _ => {
            // Only the visible handle span can wake a hidden right-docked window.
            // Once expanded, update_dock_state separately keeps the window body open.
            let tail_h = DOCK_TAIL_H.min((window.bottom - window.top).max(1));
            let tail_top = window.top + ((window.bottom - window.top - tail_h).max(0) / 2);
            cursor.x >= screen_w - DOCK_HOT_ZONE
                && cursor.y >= tail_top
                && cursor.y <= tail_top + tail_h
        }
    }
}

pub unsafe fn ensure_dock_handle_window() -> Hwnd {
    if DOCK_HANDLE_HWND != 0 && IsWindow(DOCK_HANDLE_HWND) != 0 {
        return DOCK_HANDLE_HWND;
    }
    DOCK_HANDLE_HWND = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide(DOCK_HANDLE_CLASS).as_ptr(),
        wide("").as_ptr(),
        WS_POPUP,
        0,
        0,
        DOCK_HANDLE_W,
        DOCK_HANDLE_H,
        0,
        0,
        GetModuleHandleW(null()),
        null_mut(),
    );
    DOCK_HANDLE_HWND
}

pub unsafe fn show_dock_handle_window() {
    let hwnd = ensure_dock_handle_window();
    if hwnd == 0 {
        return;
    }
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    MoveWindow(
        hwnd,
        (screen_w - DOCK_HANDLE_W).max(0),
        ((screen_h - DOCK_HANDLE_H) / 2).max(0),
        DOCK_HANDLE_W,
        DOCK_HANDLE_H,
        1,
    );
    ShowWindow(hwnd, SW_SHOW);
    BringWindowToTop(hwnd);
}

pub unsafe fn hide_dock_handle_window() {
    if DOCK_HANDLE_HWND != 0 && IsWindow(DOCK_HANDLE_HWND) != 0 {
        ShowWindow(DOCK_HANDLE_HWND, SW_HIDE);
    }
}

pub unsafe fn hide_main_to_dock_handle() {
    show_disease_dropdown(false);
    show_superior_panel(false);
    hide_dock_handle_window();
    ShowWindow(APP.hwnd, SW_HIDE);
    DOCK_VISIBLE.store(false, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(false, Ordering::SeqCst);
    show_dock_handle_window();
}

pub unsafe fn restore_main_from_dock_handle() {
    hide_dock_handle_window();
    DOCK_VISIBLE.store(true, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
    SetWindowRgn(APP.hwnd, 0, 1);
    set_dock_hidden_chrome(false);
    set_main_controls_visible(true);
    dock_to_edge(true);
    ShowWindow(APP.hwnd, SW_SHOW);
    InvalidateRect(APP.hwnd, null(), 1);
}

pub fn current_epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn suspend_docking_after_selection() {
    const PAUSE_MS: u64 = 4_000;
    DOCK_SUSPEND_UNTIL_MS.store(
        current_epoch_millis().saturating_add(PAUSE_MS),
        Ordering::SeqCst,
    );
    DOCK_VISIBLE.store(true, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
}

pub fn selection_popup_is_open() -> bool {
    DISEASE_DROPDOWN_OPEN.load(Ordering::SeqCst)
        || SUPERIOR_PANEL_OPEN.load(Ordering::SeqCst)
        || unsafe { APP.account_popup != 0 && IsWindowVisible(APP.account_popup) != 0 }
}

pub unsafe fn animate_dock_step(show: bool) -> bool {
    let mut rect = Rect::default();
    if GetWindowRect(APP.hwnd, &mut rect) == 0 {
        return false;
    }
    let (target_x, target_y) = dock_target_position(show, Some(rect));
    let current_x = rect.left;
    let current_y = rect.top;
    if current_x == target_x && current_y == target_y {
        DOCK_VISIBLE.store(show, Ordering::SeqCst);
        return true;
    }
    let next_x = smooth_step(current_x, target_x);
    let next_y = smooth_step(current_y, target_y);
    SetWindowPos(
        APP.hwnd,
        HWND_TOP,
        next_x,
        next_y,
        DEFAULT_WINDOW_W,
        rect.bottom - rect.top,
        0,
    );
    // Keep the normal window chrome during the slide. The independent handle
    // replaces the main window only after it has fully moved off-screen.
    update_main_dock_region(true, rect.bottom - rect.top);
    false
}

pub unsafe fn update_dock_edge_from_position(rect: Rect) {
    if !DOCK_TARGET_VISIBLE.load(Ordering::SeqCst) {
        return;
    }
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    if rect.top <= 24 {
        DOCK_EDGE.store(DOCK_EDGE_TOP, Ordering::SeqCst);
    } else if screen_w - rect.right <= 24 {
        DOCK_EDGE.store(DOCK_EDGE_RIGHT, Ordering::SeqCst);
    }
}

pub unsafe fn dock_target_position(visible: bool, current: Option<Rect>) -> (i32, i32) {
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let edge = DOCK_EDGE.load(Ordering::SeqCst);
    match edge {
        DOCK_EDGE_TOP => {
            let x = current
                .map(|r| r.left)
                .unwrap_or(DEFAULT_WINDOW_X)
                .clamp(0, (screen_w - DEFAULT_WINDOW_W).max(0));
            let y = if visible {
                0
            } else {
                -(DEFAULT_WINDOW_H - DOCK_PEEK_W)
            };
            (x, y)
        }
        _ => {
            let x = if visible {
                screen_w - DEFAULT_WINDOW_W
            } else {
                screen_w
            };
            let y = current
                .map(|r| r.top)
                .unwrap_or(DEFAULT_WINDOW_Y)
                .clamp(0, (screen_h - DEFAULT_WINDOW_H).max(0));
            (x.max(0), y)
        }
    }
}

pub unsafe fn update_main_dock_region(show: bool, height: i32) {
    if APP.hwnd == 0 {
        return;
    }
    let edge = DOCK_EDGE.load(Ordering::SeqCst);
    if show || edge != DOCK_EDGE_RIGHT {
        set_dock_hidden_chrome(false);
        if DOCK_REGION_HIDDEN.swap(false, Ordering::SeqCst) {
            SetWindowRgn(APP.hwnd, 0, 1);
            set_main_controls_visible(true);
            InvalidateRect(APP.hwnd, null(), 1);
            UpdateWindow(APP.hwnd);
        }
        return;
    }
    let tail_h = DOCK_TAIL_H.min(height.max(1));
    let tail_top = ((height - tail_h).max(0)) / 2;
    let region = CreateRoundRectRgn(0, tail_top, DOCK_PEEK_W + 1, tail_top + tail_h + 1, 18, 18);
    if region != 0 {
        // Set the state before applying the region: Windows may synchronously
        // repaint while SetWindowRgn is running.
        if !DOCK_REGION_HIDDEN.swap(true, Ordering::SeqCst) {
            set_main_controls_visible(false);
        }
        set_dock_hidden_chrome(true);
        SetWindowRgn(APP.hwnd, region, 1);
        InvalidateRect(APP.hwnd, null(), 1);
    }
}

pub unsafe fn register_dock_handle_class(h_instance: Hinstance) {
    let class_name = wide(DOCK_HANDLE_CLASS);
    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: dock_handle_proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: LoadCursorW(0, IDC_ARROW),
        hbr_background: 0,
        lpsz_menu_name: null(),
        lpsz_class_name: class_name.as_ptr(),
    };
    RegisterClassW(&wc);
}

pub extern "system" fn dock_handle_proc(
    hwnd: Hwnd,
    msg: u32,
    _w_param: Wparam,
    _l_param: Lparam,
) -> Lresult {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut paint = PaintStruct {
                    hdc: 0,
                    erase: 0,
                    rc_paint: Rect::default(),
                    restore: 0,
                    inc_update: 0,
                    reserved: [0; 32],
                };
                let hdc = BeginPaint(hwnd, &mut paint);
                if hdc != 0 {
                    draw_dock_handle(hdc, hwnd);
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_ERASEBKGND => 1,
            WM_LBUTTONDOWN => {
                restore_main_from_dock_handle();
                0
            }
            WM_DESTROY => {
                DOCK_HANDLE_HWND = 0;
                0
            }
            _ => DefWindowProcW(hwnd, msg, _w_param, _l_param),
        }
    }
}

pub unsafe fn set_main_controls_visible(visible: bool) {
    let mode = if visible { SW_SHOW } else { SW_HIDE };
    for hwnd in [
        APP.logo,
        APP.header,
        APP.divider,
        APP.status,
        APP.version,
        APP.tab_templates,
        APP.tab_shortcuts,
        APP.tab_info,
        APP.tab_api,
        APP.settings_button,
        APP.cleanup_button,
        APP.theme_toggle,
        APP.dock_toggle,
    ] {
        if hwnd != 0 {
            ShowWindow(hwnd, mode);
        }
    }
    for i in 0..TEMPLATE_CONTROL_COUNT {
        if TEMPLATE_CONTROLS[i] != 0 {
            ShowWindow(
                TEMPLATE_CONTROLS[i],
                if visible && TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst) {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }
    for i in 0..SHORTCUT_CONTROL_COUNT {
        if SHORTCUT_CONTROLS[i] != 0 {
            ShowWindow(
                SHORTCUT_CONTROLS[i],
                if visible
                    && !TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst)
                    && !INFO_PAGE_VISIBLE.load(Ordering::SeqCst)
                    && !API_PAGE_VISIBLE.load(Ordering::SeqCst)
                {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }
    for i in 0..INFO_CONTROL_COUNT {
        if INFO_CONTROLS[i] != 0 {
            ShowWindow(
                INFO_CONTROLS[i],
                if visible && INFO_PAGE_VISIBLE.load(Ordering::SeqCst) && !API_PAGE_VISIBLE.load(Ordering::SeqCst) {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }
    for i in 0..API_CONTROL_COUNT {
        if API_CONTROLS[i] != 0 {
            ShowWindow(
                API_CONTROLS[i],
                if visible && API_PAGE_VISIBLE.load(Ordering::SeqCst) {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    }
    if !visible {
        show_disease_dropdown(false);
        show_superior_panel(false);
    }
}

pub unsafe fn set_dock_hidden_chrome(hidden: bool) {
    if APP.hwnd == 0 || DOCK_CHROMELESS_HIDDEN.swap(hidden, Ordering::SeqCst) == hidden {
        return;
    }
    let style = if hidden {
        WS_POPUP | WS_VISIBLE
    } else {
        WS_OVERLAPPEDWINDOW | WS_VISIBLE | 0x02000000
    };
    SetWindowLongPtrW(APP.hwnd, GWL_STYLE, style as isize);
    SetWindowPos(
        APP.hwnd,
        HWND_TOP,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
}

pub unsafe fn draw_dock_handle(hdc: Hdc, hwnd: Hwnd) {
    let mut rect = Rect::default();
    GetClientRect(hwnd, &mut rect);
    rect.left += 1;
    rect.top += 3;
    rect.right -= 1;
    rect.bottom -= 3;
    ui::rounded(hdc, rect, rgb(34, 102, 204), rgb(34, 102, 204), 14);
    let center_x = (rect.left + rect.right) / 2;
    let center_y = (rect.top + rect.bottom) / 2;
    let pen = CreatePen(PS_SOLID, 2, rgb(255, 255, 255));
    let old_pen = SelectObject(hdc, pen);
    MoveToEx(hdc, center_x + 4, center_y - 8, null_mut());
    LineTo(hdc, center_x - 4, center_y);
    LineTo(hdc, center_x + 4, center_y + 8);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

pub fn smooth_step(current: i32, target: i32) -> i32 {
    let delta = target - current;
    if delta == 0 {
        return current;
    }
    let distance = delta.abs();
    let step = ((distance + 5) / 6).clamp(DOCK_ANIM_MIN_STEP, DOCK_ANIM_MAX_STEP);
    if delta > 0 {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

pub unsafe fn set_dock_enabled(enabled: bool) {
    DOCK_ENABLED.store(enabled, Ordering::SeqCst);
    if enabled {
        hide_dock_handle_window();
        if IsWindowVisible(APP.hwnd) == 0 {
            ShowWindow(APP.hwnd, SW_SHOW);
        }
        let mut rect = Rect::default();
        if GetWindowRect(APP.hwnd, &mut rect) != 0 {
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            if rect.top <= screen_w - rect.right {
                DOCK_EDGE.store(DOCK_EDGE_TOP, Ordering::SeqCst);
            } else {
                DOCK_EDGE.store(DOCK_EDGE_RIGHT, Ordering::SeqCst);
            }
        }
        dock_to_edge(true);
    } else {
        hide_dock_handle_window();
        if IsWindowVisible(APP.hwnd) == 0 {
            ShowWindow(APP.hwnd, SW_SHOW);
        }
        DOCK_VISIBLE.store(true, Ordering::SeqCst);
        DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
        update_dock_button();
    }
}

pub unsafe fn update_dock_button() {
    if APP.dock_toggle != 0 {
        InvalidateRect(APP.dock_toggle, null(), 1);
    }
}


