use super::*;

// extracted from main.rs lines 3844-4400
pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn theme_bg_color() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(27, 30, 34)
    } else {
        rgb(246, 248, 250)
    }
}

pub fn theme_text_color() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(245, 245, 247)
    } else {
        rgb(37, 44, 54)
    }
}

pub fn theme_secondary_text_color() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(174, 174, 178)
    } else {
        rgb(112, 123, 137)
    }
}

pub fn theme_control_color() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(45, 50, 56)
    } else {
        rgb(237, 242, 247)
    }
}

pub fn theme_popup_bg_color() -> u32 {
    if DARK_THEME.load(Ordering::SeqCst) {
        rgb(35, 39, 44)
    } else {
        rgb(250, 252, 255)
    }
}

pub unsafe fn theme_brush() -> Hbrush {
    if DARK_THEME.load(Ordering::SeqCst) {
        NIGHT_BRUSH
    } else {
        DAY_BRUSH
    }
}

pub unsafe fn theme_control_brush() -> Hbrush {
    if DARK_THEME.load(Ordering::SeqCst) {
        NIGHT_CONTROL_BRUSH
    } else {
        DAY_CONTROL_BRUSH
    }
}

pub unsafe fn theme_popup_brush() -> Hbrush {
    if DARK_THEME.load(Ordering::SeqCst) {
        NIGHT_POPUP_BRUSH
    } else {
        DAY_POPUP_BRUSH
    }
}

pub unsafe fn apply_theme_to_dc(hdc: Hdc) {
    SetTextColor(hdc, theme_text_color());
    SetBkColor(hdc, theme_bg_color());
}

pub unsafe fn apply_control_theme_to_dc(hdc: Hdc) {
    SetTextColor(hdc, theme_text_color());
    SetBkColor(hdc, theme_control_color());
}

pub unsafe fn apply_popup_theme_to_dc(hdc: Hdc) {
    SetTextColor(hdc, theme_text_color());
    SetBkColor(
        hdc,
        if DARK_THEME.load(Ordering::SeqCst) {
            rgb(35, 39, 44)
        } else {
            rgb(250, 252, 255)
        },
    );
}

pub unsafe fn apply_static_theme_to_dc(hdc: Hdc, control: Hwnd) {
    let secondary = control == APP.version || control == APP.divider;
    SetTextColor(
        hdc,
        if secondary {
            theme_secondary_text_color()
        } else {
            theme_text_color()
        },
    );
    SetBkColor(hdc, theme_bg_color());
}

pub unsafe fn apply_window_chrome(dark: bool) {
    if APP.hwnd == 0 {
        return;
    }
    let dark_value: i32 = if dark { 1 } else { 0 };
    let corner = DWMWCP_ROUND;
    let caption = if dark {
        rgb(44, 44, 46)
    } else {
        rgb(246, 248, 250)
    };
    let border = if dark {
        rgb(72, 72, 74)
    } else {
        rgb(209, 209, 214)
    };
    let text = if dark {
        rgb(245, 245, 247)
    } else {
        rgb(37, 44, 54)
    };
    let int_size = size_of::<i32>() as u32;
    let color_size = size_of::<u32>() as u32;
    DwmSetWindowAttribute(
        APP.hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark_value as *const _ as *const _,
        int_size,
    );
    DwmSetWindowAttribute(
        APP.hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        int_size,
    );
    DwmSetWindowAttribute(
        APP.hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const _ as *const _,
        color_size,
    );
    DwmSetWindowAttribute(
        APP.hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const _ as *const _,
        color_size,
    );
    DwmSetWindowAttribute(
        APP.hwnd,
        DWMWA_TEXT_COLOR,
        &text as *const _ as *const _,
        color_size,
    );
}

pub unsafe fn apply_settings_window_chrome(hwnd: Hwnd, dark: bool) {
    if hwnd == 0 {
        return;
    }
    let dark_value: i32 = if dark { 1 } else { 0 };
    let corner = DWMWCP_ROUND;
    let caption = if dark {
        rgb(44, 44, 46)
    } else {
        rgb(246, 248, 250)
    };
    let border = if dark {
        rgb(72, 72, 74)
    } else {
        rgb(209, 209, 214)
    };
    let text = if dark {
        rgb(245, 245, 247)
    } else {
        rgb(37, 44, 54)
    };
    let int_size = size_of::<i32>() as u32;
    let color_size = size_of::<u32>() as u32;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark_value as *const _ as *const _,
        int_size,
    );
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        int_size,
    );
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const _ as *const _,
        color_size,
    );
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const _ as *const _,
        color_size,
    );
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &text as *const _ as *const _,
        color_size,
    );
}

pub unsafe fn set_theme(dark: bool) {
    DARK_THEME.store(dark, Ordering::SeqCst);
    if APP.theme_toggle != 0 {
        InvalidateRect(APP.theme_toggle, null(), 1);
    }
    if APP.hwnd != 0 {
        apply_window_chrome(dark);
        SetClassLongPtrW(APP.hwnd, GCLP_HBRBACKGROUND, theme_brush());
        InvalidateRect(APP.hwnd, null(), 1);
    }
    if SETTINGS_DIALOG.hwnd != 0 {
        apply_settings_window_chrome(SETTINGS_DIALOG.hwnd, dark);
        SetClassLongPtrW(SETTINGS_DIALOG.hwnd, GCLP_HBRBACKGROUND, theme_brush());
        InvalidateRect(SETTINGS_DIALOG.hwnd, null(), 1);
    }
    for popup in [APP.disease_popup, APP.superior_popup, APP.account_popup] {
        if popup != 0 {
            InvalidateRect(popup, null(), 1);
        }
    }
    for list in [APP.disease_list, APP.superior_list] {
        if list != 0 {
            InvalidateRect(list, null(), 1);
        }
    }
    for hwnd in [
        APP.hwnd,
        SETTINGS_DIALOG.hwnd,
        APP.disease_popup,
        APP.superior_popup,
        APP.account_popup,
    ] {
        ui::redraw_tree(hwnd);
    }
    refresh_search_theme();
}

pub unsafe fn draw_owner_button(draw: *const DrawItemStruct) {
    if draw.is_null() {
        return;
    }
    let item = &*draw;
    let id = item.ctl_id as i32;
    if id == ui::FIELD_FRAME {
        ui::draw_field(item);
        return;
    }
    let dark = DARK_THEME.load(Ordering::SeqCst);
    let pressed = item.item_state & ODS_SELECTED != 0;
    let focused = item.item_state & ODS_FOCUS != 0;
    let is_tab = id == ID_TAB_TEMPLATES
        || id == ID_TAB_SHORTCUTS
        || id == ID_TAB_INFO
        || id == ID_TAB_API;
    let checked = if is_checkbox_id(id) {
        checkbox_checked(id)
    } else if id == ID_TAB_TEMPLATES {
        TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst)
    } else if id == ID_TAB_SHORTCUTS {
        !TEMPLATE_PAGE_VISIBLE.load(Ordering::SeqCst)
            && !INFO_PAGE_VISIBLE.load(Ordering::SeqCst)
            && !API_PAGE_VISIBLE.load(Ordering::SeqCst)
    } else if id == ID_TAB_INFO {
        INFO_PAGE_VISIBLE.load(Ordering::SeqCst)
    } else if id == ID_TAB_API {
        API_PAGE_VISIBLE.load(Ordering::SeqCst)
    } else if id == ID_SETTINGS_API_MODE {
        SETTINGS_API_MODE_CHECKED.load(Ordering::SeqCst)
    } else {
        item.item_state & ODS_CHECKED != 0
            || SendMessageW(item.hwnd_item, BM_GETCHECK, 0, 0) == BST_CHECKED
    };
    let is_stop = id == ID_STOP;
    let toggle_active = TOGGLE_ACTIVE_ID.load(Ordering::SeqCst) == id;
    let is_toolbar = matches!(
        id,
        ID_DOCK_TOGGLE
            | ID_THEME_TOGGLE
            | ID_CLEANUP_RUNNING_APPS
            | ID_SETTINGS_OPEN_MAIN
            | ID_SETTINGS_BROWSE_MEDICAL
            | ID_SETTINGS_BROWSE_ORDER
            | ID_SETTINGS_BROWSE_NURSING
            | ID_SEARCH_CLOSE
            | ID_SEARCH_CLEAR
            | ID_SEARCH_RELOAD
    );
    let is_segment_option = is_settings_segment_option_id(id);
    let is_feature_toggle = id == ID_CLIPBOARD_AUTO
        || id == ID_SHORTCUT_SAVE_ORDER
        || id == ID_SCREENSHOT_HOTKEY
        || is_segment_option
        || matches!(id, ID_SETTINGS_ALT_F4 | ID_SETTINGS_ALT_F4_NO);
    if is_checkbox_id(id) && !is_feature_toggle {
        draw_owner_checkbox(item, checked, focused);
        return;
    }

    let primary = matches!(
        id,
        ID_SHORTCUT_CREATE_ALL | ID_SETTINGS_SAVE | ID_SEARCH_RUN
    );
    let secondary = id == ID_SHORTCUT_CREATE_POSTOP;
    let active = checked || toggle_active || (id == ID_DOCK_TOGGLE && DOCK_ENABLED.load(Ordering::SeqCst));
    let (bg, border, text_color) = if is_stop {
        if dark {
            (rgb(57, 36, 40), rgb(105, 57, 65), rgb(255, 151, 155))
        } else {
            (rgb(255, 246, 246), rgb(239, 206, 208), rgb(184, 63, 75))
        }
    } else if primary {
        let color = if pressed {
            rgb(27, 79, 158)
        } else {
            rgb(34, 102, 204)
        };
        (color, color, rgb(255, 255, 255))
    } else if (is_feature_toggle && active) || secondary {
        if dark {
            (rgb(30, 60, 56), rgb(59, 115, 99), rgb(143, 221, 194))
        } else {
            (rgb(233, 247, 241), rgb(163, 206, 187), rgb(30, 119, 88))
        }
    } else if (is_tab || is_toolbar || toggle_active) && active {
        if dark {
            (rgb(39, 58, 81), rgb(74, 108, 152), ui::accent())
        } else {
            (rgb(229, 239, 253), rgb(174, 200, 237), ui::accent())
        }
    } else if pressed || ui::HOVERED.load(Ordering::SeqCst) == item.hwnd_item {
        if dark {
            (rgb(55, 61, 70), ui::accent(), theme_text_color())
        } else {
            (rgb(233, 240, 249), ui::accent(), theme_text_color())
        }
    } else if is_toolbar || is_tab {
        (
            theme_bg_color(),
            theme_bg_color(),
            theme_secondary_text_color(),
        )
    } else {
        (ui::surface(), ui::border(), theme_text_color())
    };

    let canvas_brush = CreateSolidBrush(theme_bg_color());
    FillRect(item.hdc, &item.rc_item, canvas_brush);
    DeleteObject(canvas_brush);

    let old_pen = SelectObject(item.hdc, GetStockObject(NULL_PEN));
    let outer_brush = CreateSolidBrush(if focused { rgb(0, 122, 255) } else { border });
    let old_brush = SelectObject(item.hdc, outer_brush);
    let radius = 12;
    RoundRect(
        item.hdc,
        item.rc_item.left,
        item.rc_item.top,
        item.rc_item.right,
        item.rc_item.bottom,
        radius,
        radius,
    );

    let inset = if focused { 2 } else { 1 };
    let inner_brush = CreateSolidBrush(bg);
    SelectObject(item.hdc, inner_brush);
    RoundRect(
        item.hdc,
        item.rc_item.left + inset,
        item.rc_item.top + inset,
        item.rc_item.right - inset,
        item.rc_item.bottom - inset,
        (radius - 2).max(4),
        (radius - 2).max(4),
    );
    SelectObject(item.hdc, old_brush);
    SelectObject(item.hdc, old_pen);
    DeleteObject(inner_brush);
    DeleteObject(outer_brush);

    SetBkMode(item.hdc, TRANSPARENT);
    SetTextColor(item.hdc, text_color);
    let raw_text = get_window_text(item.hwnd_item);
    ui::button_content(item, id, &raw_text, is_toolbar, pressed, text_color);
}

pub fn is_checkbox_id(id: i32) -> bool {
    matches!(
        id,
        ID_HTN
            | ID_DM
            | ID_FAST_HR
            | ID_SEVERE
            | ID_SKIP_REMINDER
            | ID_STARTUP_CHECK
            | ID_CLIPBOARD_AUTO
            | ID_SHORTCUT_SAVE_ORDER
            | ID_SCREENSHOT_HOTKEY
            | ID_SETTINGS_ALT_F4
            | ID_SETTINGS_ALT_F4_NO
            | ID_SETTINGS_RES_1080
            | ID_SETTINGS_RES_2160
            | ID_SETTINGS_SPEED_1080_1
            | ID_SETTINGS_SPEED_1080_2
            | ID_SETTINGS_SPEED_1080_3
            | ID_SETTINGS_SPEED_1080_4
            | ID_SETTINGS_SPEED_1080_5
            | ID_SETTINGS_SPEED_2160_1
            | ID_SETTINGS_SPEED_2160_2
            | ID_SETTINGS_SPEED_2160_3
            | ID_SETTINGS_SPEED_2160_4
            | ID_SETTINGS_SPEED_2160_5
            | ID_SETTINGS_AUTO_REMOTE_SIGN
            | ID_SETTINGS_SCREENSHOT_NONE
            | ID_SETTINGS_SCREENSHOT_PNG
            | ID_SETTINGS_SCREENSHOT_JPG
    )
}

pub fn is_settings_segment_option_id(id: i32) -> bool {
    id == ID_SETTINGS_RES_1080
        || id == ID_SETTINGS_RES_2160
        || matches!(
            id,
            ID_SETTINGS_SCREENSHOT_NONE | ID_SETTINGS_SCREENSHOT_PNG | ID_SETTINGS_SCREENSHOT_JPG
        )
        || clinical_speed_option(id).is_some()
}

pub unsafe fn draw_owner_checkbox(item: &DrawItemStruct, checked: bool, focused: bool) {
    let dark = DARK_THEME.load(Ordering::SeqCst);
    let canvas_brush = CreateSolidBrush(theme_bg_color());
    FillRect(item.hdc, &item.rc_item, canvas_brush);
    DeleteObject(canvas_brush);

    let size = 16;
    let left = item.rc_item.left + 2;
    let top = item.rc_item.top + ((item.rc_item.bottom - item.rc_item.top - size) / 2);
    let border = if focused {
        rgb(0, 122, 255)
    } else if dark {
        rgb(99, 99, 102)
    } else {
        rgb(174, 174, 178)
    };
    let fill = if checked {
        if dark {
            rgb(10, 132, 255)
        } else {
            rgb(0, 122, 255)
        }
    } else if dark {
        rgb(44, 44, 46)
    } else {
        rgb(255, 255, 255)
    };

    let old_pen = SelectObject(item.hdc, GetStockObject(NULL_PEN));
    let border_brush = CreateSolidBrush(border);
    let old_brush = SelectObject(item.hdc, border_brush);
    RoundRect(item.hdc, left, top, left + size, top + size, 6, 6);
    let fill_brush = CreateSolidBrush(fill);
    SelectObject(item.hdc, fill_brush);
    RoundRect(
        item.hdc,
        left + 1,
        top + 1,
        left + size - 1,
        top + size - 1,
        5,
        5,
    );
    SelectObject(item.hdc, old_brush);
    SelectObject(item.hdc, old_pen);
    DeleteObject(fill_brush);
    DeleteObject(border_brush);

    if checked {
        let pen = CreatePen(PS_SOLID, 2, rgb(255, 255, 255));
        let previous_pen = SelectObject(item.hdc, pen);
        MoveToEx(item.hdc, left + 4, top + 8, null_mut());
        LineTo(item.hdc, left + 7, top + 11);
        LineTo(item.hdc, left + 13, top + 5);
        SelectObject(item.hdc, previous_pen);
        DeleteObject(pen);
    }

    SetBkMode(item.hdc, TRANSPARENT);
    SetTextColor(item.hdc, theme_text_color());
    let old_font = SelectObject(item.hdc, MAIN_FONT);
    let mut text_rect = item.rc_item;
    text_rect.left += 25;
    let text = wide(&get_window_text(item.hwnd_item));
    DrawTextW(
        item.hdc,
        text.as_ptr(),
        -1,
        &mut text_rect,
        DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(item.hdc, old_font);
}

pub unsafe fn draw_status_panel(item: &DrawItemStruct) {
    FillRect(item.hdc, &item.rc_item, theme_brush());
    let pen = CreatePen(PS_SOLID, 1, ui::border());
    let previous_pen = SelectObject(item.hdc, pen);
    MoveToEx(item.hdc, item.rc_item.left, item.rc_item.top, null_mut());
    LineTo(item.hdc, item.rc_item.right, item.rc_item.top);
    SelectObject(item.hdc, previous_pen);
    DeleteObject(pen);
    ui::icon(item.hdc, ui::Icon::Activity, 1, 12, 14, ui::accent());
    SetBkMode(item.hdc, TRANSPARENT);
    SetTextColor(item.hdc, theme_secondary_text_color());
    let old_font = SelectObject(item.hdc, NOTE_FONT);
    let mut rect = item.rc_item;
    rect.left += 23;
    rect.top += 5;
    rect.right -= 2;
    DrawTextW(
        item.hdc,
        wide(&get_window_text(item.hwnd_item)).as_ptr(),
        -1,
        &mut rect,
        DT_WORDBREAK,
    );
    SelectObject(item.hdc, old_font);
}

pub unsafe fn layout_footer(hwnd: Hwnd) {
    let mut rect = Rect::default();
    if GetClientRect(hwnd, &mut rect) == 0 {
        return;
    }
    let height = rect.bottom - rect.top;
    if APP.status != 0 {
        MoveWindow(APP.status, ui::CONTENT_X, height - 78, ui::CONTENT_W, 38, 1);
    }
    if APP.version != 0 {
        MoveWindow(APP.version, ui::CONTENT_X, height - 27, 224, 20, 1);
    }
    if APP.settings_button != 0 {
        MoveWindow(APP.settings_button, 290, height - 34, 34, 30, 1);
    }
    if APP.cleanup_button != 0 {
        MoveWindow(APP.cleanup_button, 248, height - 34, 34, 30, 1);
    }
}

#[repr(C)]
pub struct PaintStruct {
    pub hdc: Hdc,
    pub erase: i32,
    pub rc_paint: Rect,
    pub restore: i32,
    pub inc_update: i32,
    pub reserved: [u8; 32],
}


