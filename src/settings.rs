use super::*;

// extracted from main.rs lines 563-606
#[derive(Default, Clone)]
pub struct Settings {
    pub username: String,
    pub password: String,
    pub skip_reminder: bool,
    pub window_x: i32,
    pub window_y: i32,
    pub window_w: i32,
    pub window_h: i32,
    pub disease_index: usize,
    pub dark_theme: bool,
    pub dock_enabled: bool,
    pub taskbar_visible: bool,
    pub startup_enabled: bool,
    pub clinical_loop_count: String,
    pub create_all_base_time: String,
    pub attending_superior: String,
    pub chief_superior: String,
    pub clipboard_auto: bool,
    pub screenshot_enabled: bool,
    pub screenshot_save_format: String,
    pub screenshot_save_folder: String,
    pub save_order_hotkey: bool,
    pub postop_base_time: String,
    pub ward_building_index: usize,
    pub ward_floor: u32,
    pub medical_system_path: String,
    pub order_system_path: String,
    pub nursing_system_path: String,
    pub remote_sign_server: String,
    pub remote_sign_port: u16,
    pub auto_remote_sign: bool,
    pub dock_hide_delay_ms: u64,
    pub input_start_delay_ms: u64,
    pub launch_resolution_profile: usize,
    pub clinical_path_resolution_profile: usize,
    pub clinical_path_speed_1080: usize,
    pub clinical_path_speed_2160: usize,
    pub launch_alt_f4: bool,
    pub api_mode_enabled: bool,
    pub deepseek_api_key: String,
    pub api_prompt_text: String,
}


// extracted from main.rs lines 2331-2342
pub fn normalized_dock_hide_delay(value: &str) -> u64 {
    value.trim().parse::<u64>().unwrap_or(0).min(5_000)
}

pub fn normalized_screenshot_format(value: &str) -> &'static str {
    match value.trim().to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpg",
        _ => "none",
    }
}


// extracted from main.rs lines 4779-4813
pub fn clinical_speed_option(id: i32) -> Option<(usize, usize)> {
    SETTINGS_SPEED_1080_IDS
        .iter()
        .position(|candidate| *candidate == id)
        .map(|index| (0, index + 1))
        .or_else(|| {
            SETTINGS_SPEED_2160_IDS
                .iter()
                .position(|candidate| *candidate == id)
                .map(|index| (1, index + 1))
        })
}

pub fn normalized_clinical_speed_level(level: usize) -> usize {
    if (1..=5).contains(&level) {
        level
    } else {
        3
    }
}

pub unsafe fn set_clinical_speed_buttons(ids: &[i32; 5], controls: &[Hwnd; 5], level: usize) {
    let selected = normalized_clinical_speed_level(level);
    for (index, (id, control)) in ids.iter().zip(controls.iter()).enumerate() {
        set_checkbox(*id, *control, index + 1 == selected);
    }
}

pub fn selected_clinical_speed(ids: &[i32; 5]) -> usize {
    ids.iter()
        .position(|id| checkbox_checked(*id))
        .map(|index| index + 1)
        .unwrap_or(3)
}


// extracted from main.rs lines 4865-4991
pub unsafe fn load_settings_into_ui() {
    let settings = load_settings();
    SetWindowTextW(APP.login_user, wide(&settings.username).as_ptr());
    SetWindowTextW(APP.login_pass, wide(&settings.password).as_ptr());
    SetWindowTextW(
        APP.clinical_loop_count,
        wide(&settings.clinical_loop_count).as_ptr(),
    );
    let base_time = if settings.create_all_base_time.trim().is_empty() {
        default_create_all_base_time()
    } else {
        settings.create_all_base_time
    };
    set_date_picker_value(APP.create_all_base_time, &base_time);
    let postop_time = if settings.postop_base_time.trim().is_empty() {
        default_create_all_base_time()
    } else {
        settings.postop_base_time
    };
    set_date_picker_value(APP.postop_base_time, &postop_time);
    let course_config = load_create_courses_config();
    let attending = if settings.attending_superior.trim().is_empty() {
        course_config.attending_superior
    } else {
        settings.attending_superior
    };
    let chief = if settings.chief_superior.trim().is_empty() {
        course_config.chief_superior
    } else {
        settings.chief_superior
    };
    set_superior_button_text(0, &attending, false);
    set_superior_button_text(1, &chief, false);
    set_checkbox(ID_SKIP_REMINDER, APP.skip_reminder, settings.skip_reminder);
    let startup_enabled = is_startup_enabled();
    set_checkbox(ID_STARTUP_CHECK, APP.startup_check, startup_enabled);
    set_checkbox(
        ID_CLIPBOARD_AUTO,
        APP.clipboard_auto,
        settings.clipboard_auto,
    );
    set_checkbox(
        ID_SHORTCUT_SAVE_ORDER,
        APP.save_order_hotkey,
        settings.save_order_hotkey,
    );
    set_checkbox(
        ID_SCREENSHOT_HOTKEY,
        APP.screenshot_hotkey,
        settings.screenshot_enabled,
    );
    update_feature_toggle_text(ID_CLIPBOARD_AUTO, settings.clipboard_auto);
    update_feature_toggle_text(ID_SHORTCUT_SAVE_ORDER, settings.save_order_hotkey);
    update_feature_toggle_text(ID_SCREENSHOT_HOTKEY, settings.screenshot_enabled);
    set_selected_disease(settings.disease_index);
    set_ward_selection(settings.ward_building_index, settings.ward_floor);
    set_theme(settings.dark_theme);
    update_api_mode_visibility(settings.api_mode_enabled);
    DOCK_ENABLED.store(settings.dock_enabled, Ordering::SeqCst);
    DOCK_HIDE_DELAY_MS.store(settings.dock_hide_delay_ms, Ordering::SeqCst);
    INPUT_START_DELAY_MS.store(settings.input_start_delay_ms, Ordering::SeqCst);
    LAUNCH_RESOLUTION_PROFILE.store(settings.launch_resolution_profile.min(1), Ordering::SeqCst);
    CLINICAL_PATH_RESOLUTION_PROFILE.store(
        settings.clinical_path_resolution_profile.min(1),
        Ordering::SeqCst,
    );
    CLINICAL_PATH_SPEED_1080.store(settings.clinical_path_speed_1080, Ordering::SeqCst);
    CLINICAL_PATH_SPEED_2160.store(settings.clinical_path_speed_2160, Ordering::SeqCst);
    TASKBAR_VISIBLE.store(settings.taskbar_visible, Ordering::SeqCst);
    DOCK_EDGE.store(DOCK_EDGE_RIGHT, Ordering::SeqCst);
    DOCK_VISIBLE.store(true, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
    update_dock_button();
}

pub unsafe fn update_api_mode_visibility(enabled: bool) {
    let _ = enabled;
    show_template_page(true);
}

pub unsafe fn read_settings_from_ui() -> Settings {
    let (window_x, window_y, window_w, window_h) = current_window_bounds();
    let existing = load_settings();
    Settings {
        username: get_window_text(APP.login_user),
        password: get_window_text(APP.login_pass),
        skip_reminder: checkbox_checked(ID_SKIP_REMINDER),
        window_x,
        window_y,
        window_w,
        window_h,
        disease_index: selected_disease_index(),
        dark_theme: DARK_THEME.load(Ordering::SeqCst),
        dock_enabled: DOCK_ENABLED.load(Ordering::SeqCst),
        taskbar_visible: TASKBAR_VISIBLE.load(Ordering::SeqCst),
        startup_enabled: checkbox_checked(ID_STARTUP_CHECK),
        clipboard_auto: checkbox_checked(ID_CLIPBOARD_AUTO),
        save_order_hotkey: checkbox_checked(ID_SHORTCUT_SAVE_ORDER),
        screenshot_enabled: checkbox_checked(ID_SCREENSHOT_HOTKEY),
        screenshot_save_format: existing.screenshot_save_format,
        screenshot_save_folder: existing.screenshot_save_folder,
        clinical_loop_count: normalized_loop_count_text(&get_window_text(APP.clinical_loop_count)),
        create_all_base_time: get_date_picker_value(APP.create_all_base_time),
        postop_base_time: get_date_picker_value(APP.postop_base_time),
        attending_superior: selected_superior_name(0),
        chief_superior: selected_superior_name(1),
        ward_building_index: selected_ward_building_index(),
        ward_floor: selected_ward_floor(),
        medical_system_path: existing.medical_system_path,
        order_system_path: existing.order_system_path,
        nursing_system_path: existing.nursing_system_path,
        remote_sign_server: existing.remote_sign_server,
        remote_sign_port: existing.remote_sign_port,
        auto_remote_sign: existing.auto_remote_sign,
        dock_hide_delay_ms: existing.dock_hide_delay_ms,
        input_start_delay_ms: existing.input_start_delay_ms,
        launch_resolution_profile: existing.launch_resolution_profile.min(1),
        clinical_path_resolution_profile: existing.clinical_path_resolution_profile.min(1),
        clinical_path_speed_1080: existing.clinical_path_speed_1080,
        clinical_path_speed_2160: existing.clinical_path_speed_2160,
        launch_alt_f4: existing.launch_alt_f4,
        api_mode_enabled: existing.api_mode_enabled,
        deepseek_api_key: existing.deepseek_api_key,
        api_prompt_text: existing.api_prompt_text,
    }
}


// extracted from main.rs lines 5060-5370
pub fn load_settings() -> Settings {
    let mut settings = Settings::default();
    settings.clinical_path_speed_1080 = 3;
    settings.clinical_path_speed_2160 = 3;
    settings.input_start_delay_ms = 3000;
    if let Ok(text) = fs::read_to_string(settings_path()) {
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "username" => settings.username = decode_setting(value),
                    "password" => settings.password = decode_setting(value),
                    "skip_reminder" => settings.skip_reminder = value.trim() == "1",
                    "window_x" => settings.window_x = value.trim().parse().unwrap_or(0),
                    "window_y" => settings.window_y = value.trim().parse().unwrap_or(0),
                    "window_w" => settings.window_w = value.trim().parse().unwrap_or(0),
                    "window_h" => settings.window_h = value.trim().parse().unwrap_or(0),
                    "disease_index" => settings.disease_index = value.trim().parse().unwrap_or(0),
                    "dark_theme" => settings.dark_theme = value.trim() == "1",
                    "dock_enabled" => settings.dock_enabled = value.trim() != "0",
                    "taskbar_visible" => settings.taskbar_visible = value.trim() != "0",
                    "startup_enabled" => settings.startup_enabled = value.trim() == "1",
                    "clipboard_auto" => settings.clipboard_auto = value.trim() == "1",
                    "save_order_hotkey" => settings.save_order_hotkey = value.trim() == "1",
                    "screenshot_enabled" => settings.screenshot_enabled = value.trim() == "1",
                    "screenshot_save_format" => {
                        settings.screenshot_save_format =
                            normalized_screenshot_format(value).to_string()
                    }
                    "screenshot_save_folder" => {
                        settings.screenshot_save_folder = decode_setting(value)
                    }
                    "clinical_loop_count" => {
                        settings.clinical_loop_count =
                            normalized_loop_count_text(&decode_setting(value))
                    }
                    "create_all_base_time" => settings.create_all_base_time = decode_setting(value),
                    "postop_base_time" => settings.postop_base_time = decode_setting(value),
                    "attending_superior" => settings.attending_superior = decode_setting(value),
                    "chief_superior" => settings.chief_superior = decode_setting(value),
                    "ward_building_index" => {
                        settings.ward_building_index = value.trim().parse().unwrap_or(2)
                    }
                    "ward_floor" => settings.ward_floor = value.trim().parse().unwrap_or(5),
                    "medical_system_path" => settings.medical_system_path = decode_setting(value),
                    "order_system_path" => settings.order_system_path = decode_setting(value),
                    "nursing_system_path" => settings.nursing_system_path = decode_setting(value),
                    "remote_sign_server" => settings.remote_sign_server = decode_setting(value),
                    "remote_sign_port" => {
                        settings.remote_sign_port = normalized_remote_sign_port(value)
                    }
                    "auto_remote_sign" => settings.auto_remote_sign = value.trim() == "1",
                    "dock_hide_delay_ms" => {
                        settings.dock_hide_delay_ms = normalized_dock_hide_delay(value)
                    }
                    "input_start_delay_ms" => {
                        settings.input_start_delay_ms = value.trim().parse::<u64>().ok().filter(|ms| *ms <= 60_000).unwrap_or(3000);
                    }
                    "launch_resolution_profile" => {
                        settings.launch_resolution_profile =
                            value.trim().parse::<usize>().unwrap_or(0).min(1)
                    }
                    "clinical_path_resolution_profile" => {
                        settings.clinical_path_resolution_profile =
                            value.trim().parse::<usize>().unwrap_or(0).min(1)
                    }
                    "clinical_path_speed_1080" => {
                        settings.clinical_path_speed_1080 = normalized_clinical_speed_level(
                            value.trim().parse::<usize>().unwrap_or(3),
                        )
                    }
                    "clinical_path_speed_2160" => {
                        settings.clinical_path_speed_2160 = normalized_clinical_speed_level(
                            value.trim().parse::<usize>().unwrap_or(3),
                        )
                    }
                    "launch_alt_f4" => settings.launch_alt_f4 = value.trim() == "1",
                    "api_mode_enabled" => settings.api_mode_enabled = value.trim() == "1",
                    "deepseek_api_key" => settings.deepseek_api_key = decode_setting(value),
                    "api_prompt_text" => settings.api_prompt_text = decode_setting(value),
                    _ => {}
                }
            }
        }
    }
    if !text_contains_key(
        "dock_enabled",
        &fs::read_to_string(settings_path()).unwrap_or_default(),
    ) {
        settings.dock_enabled = true;
    }
    if !text_contains_key(
        "taskbar_visible",
        &fs::read_to_string(settings_path()).unwrap_or_default(),
    ) {
        settings.taskbar_visible = true;
    }
    settings.screenshot_save_format =
        normalized_screenshot_format(&settings.screenshot_save_format).to_string();
    settings
}

pub fn save_settings(settings: &Settings) {
    let text = format!(
        "username={}\npassword={}\nskip_reminder={}\nwindow_x={}\nwindow_y={}\nwindow_w={}\nwindow_h={}\ndisease_index={}\ndark_theme={}\ndock_enabled={}\ntaskbar_visible={}\nstartup_enabled={}\nclipboard_auto={}\nsave_order_hotkey={}\nscreenshot_enabled={}\nscreenshot_save_format={}\nscreenshot_save_folder={}\nclinical_loop_count={}\ncreate_all_base_time={}\npostop_base_time={}\nattending_superior={}\nchief_superior={}\nward_building_index={}\nward_floor={}\nmedical_system_path={}\norder_system_path={}\nnursing_system_path={}\nremote_sign_server={}\nremote_sign_port={}\nauto_remote_sign={}\ndock_hide_delay_ms={}\nlaunch_resolution_profile={}\nclinical_path_resolution_profile={}\nclinical_path_speed_1080={}\nclinical_path_speed_2160={}\nlaunch_alt_f4={}\napi_mode_enabled={}\ndeepseek_api_key={}\napi_prompt_text={}\n",
        encode_setting(&settings.username),
        encode_setting(&settings.password),
        if settings.skip_reminder { "1" } else { "0" },
        settings.window_x,
        settings.window_y,
        settings.window_w,
        settings.window_h,
        settings.disease_index.min(DISEASE_ITEMS.len() - 1),
        if settings.dark_theme { "1" } else { "0" },
        if settings.dock_enabled { "1" } else { "0" },
        if settings.taskbar_visible { "1" } else { "0" },
        if settings.startup_enabled { "1" } else { "0" },
        if settings.clipboard_auto { "1" } else { "0" },
        if settings.save_order_hotkey { "1" } else { "0" },
        if settings.screenshot_enabled { "1" } else { "0" },
        normalized_screenshot_format(&settings.screenshot_save_format),
        encode_setting(&settings.screenshot_save_folder),
        encode_setting(&settings.clinical_loop_count),
        encode_setting(&settings.create_all_base_time),
        encode_setting(&settings.postop_base_time),
        encode_setting(&settings.attending_superior),
        encode_setting(&settings.chief_superior),
        settings.ward_building_index.min(WARD_BUILDINGS.len() - 1),
        settings.ward_floor.clamp(2, 10),
        encode_setting(&settings.medical_system_path),
        encode_setting(&settings.order_system_path),
        encode_setting(&settings.nursing_system_path),
        encode_setting(&settings.remote_sign_server),
        normalized_remote_sign_port(&settings.remote_sign_port.to_string()),
        if settings.auto_remote_sign { "1" } else { "0" },
        settings.dock_hide_delay_ms.min(5_000),
        settings.launch_resolution_profile.min(1),
        settings.clinical_path_resolution_profile.min(1),
        normalized_clinical_speed_level(settings.clinical_path_speed_1080),
        normalized_clinical_speed_level(settings.clinical_path_speed_2160),
        if settings.launch_alt_f4 { "1" } else { "0" },
        if settings.api_mode_enabled { "1" } else { "0" },
        encode_setting(&settings.deepseek_api_key),
        encode_setting(&settings.api_prompt_text)
    );
    let text = format!("{}input_start_delay_ms={}\n", text, settings.input_start_delay_ms.min(60_000));
    let _ = fs::write(settings_path(), text);
}

pub fn text_contains_key(key: &str, text: &str) -> bool {
    text.lines().any(|line| {
        line.split_once('=')
            .map(|(left, _)| left == key)
            .unwrap_or(false)
    })
}

pub fn startup_registry_path() -> &'static str {
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
}

pub fn startup_exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn is_startup_enabled() -> bool {
    Command::new("reg")
        .args(["query", startup_registry_path(), "/v", STARTUP_VALUE_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn set_startup_enabled(enabled: bool) -> bool {
    if enabled {
        let Some(path) = startup_exe_path() else {
            return false;
        };
        let value = format!("\"{}\"", path.display());
        Command::new("reg")
            .arg("add")
            .arg(startup_registry_path())
            .arg("/v")
            .arg(STARTUP_VALUE_NAME)
            .arg("/t")
            .arg("REG_SZ")
            .arg("/d")
            .arg(value)
            .arg("/f")
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    } else {
        Command::new("reg")
            .args([
                "delete",
                startup_registry_path(),
                "/v",
                STARTUP_VALUE_NAME,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|status| status.success())
            .unwrap_or(true)
    }
}

pub fn normalized_loop_count_text(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    match value.parse::<u32>() {
        Ok(count) if (1..=99).contains(&count) => count.to_string(),
        _ => String::new(),
    }
}

pub fn parse_clinical_loop_count(value: &str) -> Result<Option<u32>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    match value.parse::<u32>() {
        Ok(count) if (1..=99).contains(&count) => Ok(Some(count)),
        _ => Err("循环次数请输入 1–99；留空表示持续运行。".to_string()),
    }
}

pub unsafe fn clinical_loop_count_limit() -> Result<Option<u32>, String> {
    parse_clinical_loop_count(&get_window_text(APP.clinical_loop_count))
}

pub fn encode_setting(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('\n', "%0A")
        .replace('\r', "%0D")
        .replace('=', "%3D")
}

pub fn decode_setting(value: &str) -> String {
    value
        .replace("%3D", "=")
        .replace("%0D", "\r")
        .replace("%0A", "\n")
        .replace("%25", "%")
}

pub fn settings_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("settings.txt");
        }
    }
    PathBuf::from("settings.txt")
}

pub fn error_log_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("error.log")))
        .unwrap_or_else(|| PathBuf::from("error.log"))
}

pub fn log_timestamp() -> String {
    let local_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64 + 8 * 3600)
        .unwrap_or(0);
    let date = date_from_unix_days(local_seconds.div_euclid(86_400));
    let seconds = local_seconds.rem_euclid(86_400);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        date.year,
        date.month,
        date.day,
        seconds / 3600,
        (seconds % 3600) / 60,
        seconds % 60
    )
}

pub fn log_event(message: &str) {
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(error_log_path())
    {
        let _ = writeln!(file, "[{}] {}", log_timestamp(), message);
    }
}

pub fn create_courses_config_path() -> PathBuf {
    editable_text_path("create_courses_config.txt")
}

pub fn default_create_all_base_time() -> String {
    let local_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64 + 8 * 3600)
        .unwrap_or(0);
    let date = date_from_unix_days(local_seconds.div_euclid(86_400));
    format!(
        "{:04}-{:02}-{:02} 20:00:00",
        date.year, date.month, date.day
    )
}


