use super::*;

// extracted from main.rs lines 1688-2330
pub unsafe fn create_controls(hwnd: Hwnd) {
    APP.logo = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_ICON,
        18,
        20,
        20,
        20,
        hwnd,
        0,
        0,
        null_mut(),
    );
    let logo_icon = LoadImageW(
        GetModuleHandleW(null()),
        1usize as *const u16,
        IMAGE_ICON,
        20,
        20,
        0,
    );
    SendMessageW(APP.logo, STM_SETICON, logo_icon as Wparam, 0);
    APP.header = label(hwnd, "神外小助手", 46, 18, 150, 26, true);
    apply_font(APP.header, TITLE_FONT);
    APP.dock_toggle = button(hwnd, ID_DOCK_TOGGLE, "吸附", 248, 16, 34, 34);
    APP.theme_toggle = button(hwnd, ID_THEME_TOGGLE, "日间 / 夜间", 290, 16, 34, 34);
    APP.cleanup_button = button(hwnd, ID_CLEANUP_RUNNING_APPS, "清理程序", 248, 810, 34, 30);
    APP.settings_button = button(hwnd, ID_SETTINGS_OPEN_MAIN, "设置", 290, 810, 34, 30);
    APP.tab_templates = tab_button(hwnd, ID_TAB_TEMPLATES, "病程模板", 18, 64, 108, 34, true);
    APP.tab_shortcuts = tab_button(hwnd, ID_TAB_SHORTCUTS, "快捷键", 130, 64, 108, 34, false);
    APP.tab_info = tab_button(hwnd, ID_TAB_INFO, "信息查询", 242, 64, 108, 34, false);
    APP.tab_api = 0;
    APP.divider = label(hwnd, "", 20, 101, 320, 18, false);

    ui::main_controls(hwnd);
    ui::info_controls(hwnd);

    register_api_control(note_label(hwnd, "患者", 24, 122, 42, 18));
    APP.api_patient = edit_box(hwnd, ID_API_PATIENT, 68, 116, 150, 28);
    register_api_control(APP.api_patient);
    APP.api_patient_new = button(hwnd, ID_API_PATIENT_NEW, "新建", 228, 116, 58, 28);
    register_api_control(APP.api_patient_new);
    register_api_control(button(hwnd, ID_API_PATIENT_ADD, "增加", 294, 116, 58, 28));
    register_api_control(button(
        hwnd,
        ID_API_PATIENT_DELETE,
        "删除",
        360,
        116,
        58,
        28,
    ));
    register_api_control(note_label(hwnd, "文书", 24, 158, 42, 18));
    APP.api_doc_type = edit_box(hwnd, ID_API_DOC_TYPE, 68, 152, 170, 28);
    register_api_control(APP.api_doc_type);
    SetWindowTextW(APP.api_doc_type, wide("首次病程记录").as_ptr());
    register_api_control(note_label(hwnd, "口语化描述", 24, 196, 100, 18));
    APP.api_description = multiline_edit_box(hwnd, ID_API_DESCRIPTION, 24, 218, 286, 176);
    register_api_control(APP.api_description);
    register_api_control(note_label(hwnd, "提示词模板", 24, 410, 100, 18));
    APP.api_template_prompt = multiline_edit_box(hwnd, ID_API_TEMPLATE_PROMPT, 24, 432, 286, 164);
    register_api_control(APP.api_template_prompt);
    APP.api_send = button(hwnd, ID_API_SEND, "生成全部模板", 24, 612, 138, 34);
    register_api_control(APP.api_send);
    APP.api_type_result = button(hwnd, ID_API_TYPE_RESULT, "写回选中模板", 172, 612, 138, 34);
    register_api_control(APP.api_type_result);
    register_api_control(note_label(hwnd, "模板生成状态", 338, 158, 150, 18));
    for index in 0..API_DOC_COUNT {
        let row = button(
            hwnd,
            ID_API_DOC_BASE + index as i32,
            &api_doc_row_text(index, false),
            338,
            184 + index as i32 * 44,
            360,
            36,
        );
        APP.api_doc_rows[index] = row;
        register_api_control(row);
    }

    let superior_names: Vec<String> = ACCOUNT_QUERY_ROWS
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    APP.superior_header = 0;
    APP.superior_popup = selection_popup(hwnd, 276, 332);
    APP.superior_list = popup_listbox(
        APP.superior_popup,
        ID_SUPERIOR_LIST,
        270,
        326,
        &superior_names,
    );
    show_superior_panel(false);
    APP.account_popup = create_account_query_popup(hwnd);
    ShowWindow(APP.account_popup, 0);

    APP.status = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide("就绪").as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_OWNERDRAW,
        20,
        588,
        270,
        34,
        hwnd,
        ID_STATUS as Hmenu,
        0,
        null_mut(),
    );
    apply_font(APP.status, NOTE_FONT);
    APP.version = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        wide(&format!("{}  更新：{}", APP_VERSION, APP_UPDATED_AT)).as_ptr(),
        WS_CHILD | WS_VISIBLE,
        20,
        626,
        270,
        20,
        hwnd,
        ID_VERSION as Hmenu,
        0,
        null_mut(),
    );
    apply_font(APP.version, NOTE_FONT);
    load_settings_into_ui();
    show_template_page(true);
    layout_footer(hwnd);
}

pub unsafe fn button(hwnd: Hwnd, id: i32, text: &str, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    let control = CreateWindowExW(
        0,
        wide("BUTTON").as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
        x,
        y,
        w,
        h,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, BUTTON_FONT);
    ui::interactive(control);
    if is_toggle_button_id(id) {
        register_toggle_button(id, control);
    }
    if matches!(
        id,
        ID_SEARCH_PANEL
            | ID_DOCK_TOGGLE
            | ID_THEME_TOGGLE
            | ID_CLEANUP_RUNNING_APPS
            | ID_SETTINGS_OPEN_MAIN
            | ID_SETTINGS_BROWSE_MEDICAL
            | ID_SETTINGS_BROWSE_ORDER
            | ID_SETTINGS_BROWSE_NURSING
            | ID_SETTINGS_BROWSE_SCREENSHOT_FOLDER
    ) {
        ui::tooltip(hwnd, control, text);
    }
    control
}

pub unsafe fn tab_button(
    hwnd: Hwnd,
    id: i32,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    first: bool,
) -> Hwnd {
    let group_style = if first { WS_GROUP } else { 0 };
    let control = CreateWindowExW(
        0,
        wide("BUTTON").as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | group_style | BS_OWNERDRAW,
        x,
        y,
        w,
        h,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, BUTTON_FONT);
    ui::interactive(control);
    control
}

pub unsafe fn checkbox(hwnd: Hwnd, id: i32, text: &str, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    let control = CreateWindowExW(
        0,
        wide("BUTTON").as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
        x,
        y,
        w,
        h,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, MAIN_FONT);
    ui::interactive(control);
    control
}

pub unsafe fn edit_box(hwnd: Hwnd, id: i32, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    ui::field_frame(hwnd, id, x, y, w, h);
    let control = CreateWindowExW(
        0,
        wide("EDIT").as_ptr(),
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_LEFT,
        x + 8,
        y + (h - 18) / 2,
        w - 16,
        18,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, MAIN_FONT);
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

pub unsafe fn multiline_edit_box(hwnd: Hwnd, id: i32, x: i32, y: i32, w: i32, h: i32) -> Hwnd {
    let control = CreateWindowExW(
        WS_EX_STATICEDGE,
        wide("EDIT").as_ptr(),
        wide("").as_ptr(),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_VSCROLL
            | ES_LEFT
            | ES_MULTILINE
            | ES_AUTOVSCROLL
            | ES_WANTRETURN,
        x,
        y,
        w,
        h,
        hwnd,
        id as Hmenu,
        0,
        null_mut(),
    );
    apply_font(control, MAIN_FONT);
    let margins = 7u32 | (7u32 << 16);
    SendMessageW(
        control,
        EM_SETMARGINS,
        (EC_LEFTMARGIN | EC_RIGHTMARGIN) as Wparam,
        margins as Lparam,
    );
    apply_rounded_region(control, w, h, 10);
    control
}

pub unsafe fn create_account_query_popup(owner: Hwnd) -> Hwnd {
    let width = 350;
    let height = 456;
    let popup = selection_popup(owner, width, height);
    label(popup, "账号查询", 20, 14, 200, 28, true);
    note_label(popup, "神经外科", 244, 20, 84, 20);
    let name_header = label(popup, "姓名", 38, 52, 110, 24, false);
    let code_header = label(popup, "工号", 218, 52, 92, 24, false);
    apply_font(name_header, BUTTON_FONT);
    apply_font(code_header, BUTTON_FONT);

    for (index, (name, code)) in ACCOUNT_QUERY_ROWS.iter().enumerate() {
        let y = 80 + index as i32 * 23;
        label(popup, name, 38, y, 120, 22, false);
        label(popup, code, 218, y, 92, 22, false);
    }

    button(popup, ID_ACCOUNT_DIALOG_CLOSE, "关闭", 116, 412, 118, 32);
    popup
}

pub unsafe fn create_settings_controls(hwnd: Hwnd) {
    ui::settings_controls(hwnd);
}

pub unsafe fn show_settings_window() {
    let w = 560;
    let h = 880;
    if SETTINGS_DIALOG.hwnd != 0 && IsWindow(SETTINGS_DIALOG.hwnd) != 0 {
        refresh_settings_window_values();
        ShowWindow(SETTINGS_DIALOG.hwnd, SW_SHOW);
        BringWindowToTop(SETTINGS_DIALOG.hwnd);
        SetForegroundWindow(SETTINGS_DIALOG.hwnd);
        return;
    }

    let mut parent_rect = Rect::default();
    let (x, y) = if APP.hwnd != 0 && GetWindowRect(APP.hwnd, &mut parent_rect) != 0 {
        (parent_rect.left - w - 14, (parent_rect.top + 80).max(20))
    } else {
        (120, 120)
    };
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let y = y.min((screen_h - h - 12).max(12)).max(12);
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide(SETTINGS_WINDOW_CLASS).as_ptr(),
        wide("神外小助手设置").as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE | 0x02000000,
        x.max(20),
        y,
        w,
        h,
        APP.hwnd,
        0,
        0,
        null_mut(),
    );
    if hwnd != 0 {
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<i32>() as u32,
        );
        apply_settings_window_chrome(hwnd, DARK_THEME.load(Ordering::SeqCst));
        SetForegroundWindow(hwnd);
    }
}

pub unsafe fn refresh_settings_window_values() {
    let settings = load_settings();
    if SETTINGS_DIALOG.medical_path != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.medical_path,
            wide(&setting_or_default(
                &settings.medical_system_path,
                default_medical_system_path(),
            ))
            .as_ptr(),
        );
    }
    if SETTINGS_DIALOG.order_path != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.order_path,
            wide(&setting_or_default(
                &settings.order_system_path,
                default_order_system_path(),
            ))
            .as_ptr(),
        );
    }
    if SETTINGS_DIALOG.nursing_path != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.nursing_path,
            wide(&setting_or_default(
                &settings.nursing_system_path,
                default_nursing_system_path(),
            ))
            .as_ptr(),
        );
    }
    if SETTINGS_DIALOG.remote_sign_server != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.remote_sign_server,
            wide(&configured_remote_sign_server(&settings)).as_ptr(),
        );
    }
    if SETTINGS_DIALOG.remote_sign_port != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.remote_sign_port,
            wide(&configured_remote_sign_port(&settings).to_string()).as_ptr(),
        );
    }
    if SETTINGS_DIALOG.dock_hide_delay != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.dock_hide_delay,
            wide(&settings.dock_hide_delay_ms.to_string()).as_ptr(),
        );
    }
    if SETTINGS_DIALOG.typing_delay != 0 {
        SetWindowTextW(SETTINGS_DIALOG.typing_delay, wide(&(settings.input_start_delay_ms / 1000).to_string()).as_ptr());
    }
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
    let speed_1080_controls = SETTINGS_DIALOG.clinical_speed_1080;
    let speed_2160_controls = SETTINGS_DIALOG.clinical_speed_2160;
    set_clinical_speed_buttons(
        &SETTINGS_SPEED_1080_IDS,
        &speed_1080_controls,
        settings.clinical_path_speed_1080,
    );
    set_clinical_speed_buttons(
        &SETTINGS_SPEED_2160_IDS,
        &speed_2160_controls,
        settings.clinical_path_speed_2160,
    );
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
    set_checkbox(
        ID_STARTUP_CHECK,
        SETTINGS_DIALOG.startup_check,
        is_startup_enabled(),
    );
    set_checkbox(
        ID_SETTINGS_AUTO_REMOTE_SIGN,
        SETTINGS_DIALOG.auto_remote_sign,
        settings.auto_remote_sign,
    );
    set_screenshot_format_buttons(&settings.screenshot_save_format);
    if SETTINGS_DIALOG.screenshot_folder != 0 {
        SetWindowTextW(
            SETTINGS_DIALOG.screenshot_folder,
            wide(&setting_or_default(
                &settings.screenshot_save_folder,
                &default_screenshot_folder().to_string_lossy(),
            ))
            .as_ptr(),
        );
    }
}

pub unsafe fn handle_settings_command(id: i32) {
    match id {
        ID_SETTINGS_RES_1080 => {
            set_checkbox(
                ID_SETTINGS_RES_1080,
                SETTINGS_DIALOG.clinical_res_1080,
                true,
            );
            set_checkbox(
                ID_SETTINGS_RES_2160,
                SETTINGS_DIALOG.clinical_res_2160,
                false,
            );
        }
        ID_SETTINGS_RES_2160 => {
            set_checkbox(
                ID_SETTINGS_RES_1080,
                SETTINGS_DIALOG.clinical_res_1080,
                false,
            );
            set_checkbox(
                ID_SETTINGS_RES_2160,
                SETTINGS_DIALOG.clinical_res_2160,
                true,
            );
        }
        _ if clinical_speed_option(id).is_some() => {
            let (profile, level) = clinical_speed_option(id).unwrap();
            if profile == 0 {
                let controls = SETTINGS_DIALOG.clinical_speed_1080;
                set_clinical_speed_buttons(&SETTINGS_SPEED_1080_IDS, &controls, level);
            } else {
                let controls = SETTINGS_DIALOG.clinical_speed_2160;
                set_clinical_speed_buttons(&SETTINGS_SPEED_2160_IDS, &controls, level);
            }
        }
        ID_SETTINGS_ALT_F4 => {
            set_checkbox(ID_SETTINGS_ALT_F4, SETTINGS_DIALOG.launch_alt_f4, true);
            set_checkbox(
                ID_SETTINGS_ALT_F4_NO,
                SETTINGS_DIALOG.launch_alt_f4_no,
                false,
            );
        }
        ID_SETTINGS_ALT_F4_NO => {
            set_checkbox(ID_SETTINGS_ALT_F4, SETTINGS_DIALOG.launch_alt_f4, false);
            set_checkbox(
                ID_SETTINGS_ALT_F4_NO,
                SETTINGS_DIALOG.launch_alt_f4_no,
                true,
            );
        }
        ID_STARTUP_CHECK => {
            let enabled = !is_startup_enabled();
            if set_startup_enabled(enabled) {
                set_checkbox(ID_STARTUP_CHECK, SETTINGS_DIALOG.startup_check, enabled);
            }
        }
        ID_SETTINGS_AUTO_REMOTE_SIGN => {
            let enabled = !checkbox_checked(ID_SETTINGS_AUTO_REMOTE_SIGN);
            set_checkbox(
                ID_SETTINGS_AUTO_REMOTE_SIGN,
                SETTINGS_DIALOG.auto_remote_sign,
                enabled,
            );
        }
        ID_SETTINGS_SCREENSHOT_NONE | ID_SETTINGS_SCREENSHOT_PNG | ID_SETTINGS_SCREENSHOT_JPG => {
            let format = match id {
                ID_SETTINGS_SCREENSHOT_PNG => "png",
                ID_SETTINGS_SCREENSHOT_JPG => "jpg",
                _ => "none",
            };
            set_screenshot_format_buttons(format);
        }
        ID_SETTINGS_BROWSE_MEDICAL => {
            if let Some(path) = choose_executable_file(
                SETTINGS_DIALOG.hwnd,
                "选择病历系统启动文件",
                &get_window_text(SETTINGS_DIALOG.medical_path),
            ) {
                SetWindowTextW(SETTINGS_DIALOG.medical_path, wide(&path).as_ptr());
            }
        }
        ID_SETTINGS_BROWSE_ORDER => {
            if let Some(path) = choose_executable_file(
                SETTINGS_DIALOG.hwnd,
                "选择医嘱系统启动文件",
                &get_window_text(SETTINGS_DIALOG.order_path),
            ) {
                SetWindowTextW(SETTINGS_DIALOG.order_path, wide(&path).as_ptr());
            }
        }
        ID_SETTINGS_BROWSE_NURSING => {
            if let Some(path) = choose_executable_file(
                SETTINGS_DIALOG.hwnd,
                "选择护理系统启动文件",
                &get_window_text(SETTINGS_DIALOG.nursing_path),
            ) {
                SetWindowTextW(SETTINGS_DIALOG.nursing_path, wide(&path).as_ptr());
            }
        }
        ID_SETTINGS_BROWSE_SCREENSHOT_FOLDER => {
            if let Some(path) = choose_folder(SETTINGS_DIALOG.hwnd, "选择截图保存目录") {
                SetWindowTextW(SETTINGS_DIALOG.screenshot_folder, wide(&path).as_ptr());
            }
        }
        ID_SETTINGS_SAVE => {
            let delay = match parse_input_start_delay(&get_window_text(SETTINGS_DIALOG.typing_delay)) {
                Ok(value) => value,
                Err(error) => {
                    MessageBoxW(SETTINGS_DIALOG.hwnd, wide(error).as_ptr(), wide("输入开始延迟").as_ptr(), MB_OK);
                    return;
                }
            };
            let mut settings = if APP.hwnd != 0 {
                read_settings_from_ui()
            } else {
                load_settings()
            };
            settings.medical_system_path = get_window_text(SETTINGS_DIALOG.medical_path);
            settings.order_system_path = get_window_text(SETTINGS_DIALOG.order_path);
            settings.nursing_system_path = get_window_text(SETTINGS_DIALOG.nursing_path);
            settings.remote_sign_server = get_window_text(SETTINGS_DIALOG.remote_sign_server);
            settings.remote_sign_port =
                normalized_remote_sign_port(&get_window_text(SETTINGS_DIALOG.remote_sign_port));
            settings.auto_remote_sign = checkbox_checked(ID_SETTINGS_AUTO_REMOTE_SIGN);
            settings.dock_hide_delay_ms =
                normalized_dock_hide_delay(&get_window_text(SETTINGS_DIALOG.dock_hide_delay));
            settings.input_start_delay_ms = delay;
            INPUT_START_DELAY_MS.store(delay, Ordering::SeqCst);
            settings.clinical_path_resolution_profile =
                usize::from(checkbox_checked(ID_SETTINGS_RES_2160));
            settings.clinical_path_speed_1080 = selected_clinical_speed(&SETTINGS_SPEED_1080_IDS);
            settings.clinical_path_speed_2160 = selected_clinical_speed(&SETTINGS_SPEED_2160_IDS);
            settings.launch_alt_f4 = checkbox_checked(ID_SETTINGS_ALT_F4);
            settings.screenshot_save_format = selected_screenshot_format().to_string();
            settings.screenshot_save_folder = get_window_text(SETTINGS_DIALOG.screenshot_folder);
            settings.startup_enabled = checkbox_checked(ID_STARTUP_CHECK);
            DOCK_HIDE_DELAY_MS.store(settings.dock_hide_delay_ms, Ordering::SeqCst);
            CLINICAL_PATH_RESOLUTION_PROFILE
                .store(settings.clinical_path_resolution_profile, Ordering::SeqCst);
            CLINICAL_PATH_SPEED_1080.store(settings.clinical_path_speed_1080, Ordering::SeqCst);
            CLINICAL_PATH_SPEED_2160.store(settings.clinical_path_speed_2160, Ordering::SeqCst);
            set_startup_enabled(settings.startup_enabled);
            save_settings(&settings);
            ShowWindow(SETTINGS_DIALOG.hwnd, SW_HIDE);
            set_status("设置已保存。");
        }
        ID_SETTINGS_CANCEL => {
            ShowWindow(SETTINGS_DIALOG.hwnd, SW_HIDE);
        }
        _ => {}
    }
}

pub unsafe fn hwnd_checked(hwnd: Hwnd) -> bool {
    if hwnd == SETTINGS_DIALOG.api_mode {
        return SETTINGS_API_MODE_CHECKED.load(Ordering::SeqCst);
    }
    hwnd != 0 && SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED
}

pub unsafe fn set_hwnd_checked(hwnd: Hwnd, checked: bool) {
    if hwnd == 0 {
        return;
    }
    if hwnd == SETTINGS_DIALOG.api_mode {
        SETTINGS_API_MODE_CHECKED.store(checked, Ordering::SeqCst);
        SetWindowTextW(
            hwnd,
            wide(if checked {
                "API模式：打开"
            } else {
                "API模式：关闭"
            })
            .as_ptr(),
        );
        InvalidateRect(hwnd, null(), 1);
        return;
    }
    let check = if checked { BST_CHECKED as Wparam } else { 0 };
    SendMessageW(hwnd, BM_SETCHECK, check, 0);
    InvalidateRect(hwnd, null(), 1);
}


