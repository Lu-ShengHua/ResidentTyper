use super::*;

// extracted from main.rs lines 6421-6945
pub unsafe fn queue_open_program_flow(username: String, password: String, target: OpenLaunchTarget) {
    let start_worker = OPEN_PROGRAM_QUEUE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .enqueue(target, LoginCredentials { username, password });
    STOP_TYPING.store(false, Ordering::SeqCst);
    set_status("已加入启动队列，1.5 秒后执行...");
    if !start_worker {
        return;
    }

    thread::spawn(move || {
        loop {
            sleep_interruptible(1500);
            let batch = {
                let mut queue = OPEN_PROGRAM_QUEUE
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                if STOP_TYPING.load(Ordering::SeqCst) {
                    queue.cancel();
                    return;
                }
                queue.take_batch()
            };
            let Some((order, medical)) = batch else {
                break;
            };
            if let Some(credentials) = order {
                run_order_system_flow(credentials.username, credentials.password);
                if medical.is_some() {
                    sleep_interruptible(2000);
                }
            }
            if let Some(credentials) = medical {
                if !STOP_TYPING.load(Ordering::SeqCst) {
                    run_medical_system_flow(credentials.username);
                }
            }
        }
        if !STOP_TYPING.load(Ordering::SeqCst) {
            let settings = load_settings();
            if settings.auto_remote_sign {
                unsafe {
                    start_remote_sign_flow(settings);
                }
            }
        }
    });
}

pub unsafe fn start_remote_sign_flow(settings: Settings) {
    if REMOTE_SIGN_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("服务端一键签名请求正在进行中...");
        return;
    }

    let host = configured_remote_sign_server(&settings);
    let port = configured_remote_sign_port(&settings);
    set_status(&format!("正在请求服务端 {}:{} 启动一键签名...", host, port));
    thread::spawn(move || {
        let result = request_remote_signature_launch(&host, port);
        REMOTE_SIGN_RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            match result {
                Ok(message) => {
                    log_event(&format!("服务端一键签名已启动：{}", message));
                    set_status("服务端一键签名已启动。");
                }
                Err(error) => {
                    log_event(&format!("服务端一键签名失败：{}", error));
                    set_status(&format!("服务端一键签名失败：{}", error));
                }
            }
        }
    });
}

pub fn request_remote_signature_launch(host: &str, port: u16) -> Result<String, String> {
    let endpoint = format!("{}:{}", host.trim(), port);
    let address: SocketAddr = endpoint
        .to_socket_addrs()
        .map_err(|error| format!("服务器地址无效：{}", error))?
        .next()
        .ok_or_else(|| "服务器地址未解析到可用 IP。".to_string())?;
    let mut stream =
        TcpStream::connect_timeout(&address, Duration::from_secs(3)).map_err(|error| {
            log_event(&format!(
                "签名服务连接失败，目标={}，错误={}",
                endpoint, error
            ));
            match error.kind() {
                std::io::ErrorKind::TimedOut => {
                    format!("连接 {} 超时，请检查服务端监听与防火墙。", endpoint)
                }
                std::io::ErrorKind::ConnectionRefused => {
                    format!("{} 未接受连接，请启动签名监听。", endpoint)
                }
                _ => format!("无法连接 {}：{}", endpoint, error),
            }
        })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| format!("设置服务端读取超时失败：{}", error))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| format!("设置服务端写入超时失败：{}", error))?;
    stream
        .write_all(b"RUN_SIGNATURE\n")
        .map_err(|error| format!("发送服务端请求失败：{}", error))?;
    read_signature_response(&mut stream)
}

pub fn read_signature_response(reader: &mut impl Read) -> Result<String, String> {
    let mut response = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let count = reader
            .read(&mut byte)
            .map_err(|error| format!("读取服务端响应失败：{}", error))?;
        if count == 0 || byte[0] == b'\n' {
            break;
        }
        if response.len() >= 512 {
            return Err("服务端响应过长。".to_string());
        }
        response.push(byte[0]);
    }
    let message = String::from_utf8_lossy(&response).trim().to_string();
    if message == "OK" || message.starts_with("OK ") {
        Ok(message)
    } else if message.is_empty() {
        Err("服务端未返回确认消息。".to_string())
    } else {
        Err(message)
    }
}

pub fn run_medical_system_flow(username: String) {
    let username = if username.trim().is_empty() {
        "Y05275".to_string()
    } else {
        username
    };
    let points = launch_points();

    spawn_with_program_directory(&configured_medical_system_path());
    sleep_interruptible(4000);
    mouse_move(points.medical_focus.0, points.medical_focus.1);
    mouse_left_click();
    sleep_interruptible(500);
    if load_settings().launch_alt_f4 {
        unsafe {
            send_virtual_key(0x12, false);
            send_virtual_key(0x73, false);
            send_virtual_key(0x73, true);
            send_virtual_key(0x12, true);
        }
        sleep_interruptible(600);
    }
    click_login_checkbox_by_name("CA登录", None, 2500);
    sleep_interruptible(500);
    mouse_move(points.medical_login.0, points.medical_login.1);
    mouse_left_click();
    sleep_interruptible(250);
    press_ctrl_a();
    type_literal_text(&username);
    sleep_interruptible(120);
    press_named_key("Enter");
    sleep_interruptible(150);
    press_named_key("Enter");
    sleep_interruptible(1200);
}

pub fn run_order_system_flow(username: String, password: String) {
    let username = if username.trim().is_empty() {
        "Y05275".to_string()
    } else {
        username
    };
    let password = if password.is_empty() {
        "Aa123456".to_string()
    } else {
        password
    };

    spawn_with_program_directory(&configured_order_system_path());
    sleep_interruptible(1200);
    press_ctrl_a();
    type_literal_text(&username);
    sleep_interruptible(120);
    press_named_key("Tab");
    sleep_interruptible(120);
    press_ctrl_a();
    type_literal_text(&password);
    sleep_interruptible(1300);
    click_login_checkbox_by_name("扫码签名", None, 2500);
    sleep_interruptible(180);
    click_login_button_by_name("确定", None, 2500);
}

pub fn click_login_checkbox_by_name(name: &str, fallback: Option<(i32, i32)>, timeout_ms: u64) -> bool {
    if unsafe { click_visible_checkbox_by_uia(name, timeout_ms) }.is_ok() {
        log_event(&format!("登录流程已通过控件查找点击复选框：{}", name));
        return true;
    }
    if let Some((x, y)) = fallback {
        log_event(&format!(
            "登录流程未找到复选框“{}”，使用分辨率点位兜底：({}, {})",
            name, x, y
        ));
        mouse_move(x, y);
        mouse_left_click();
        return true;
    }
    log_event(&format!("登录流程未找到复选框“{}”，且没有兜底点位", name));
    false
}

pub fn click_login_button_by_name(name: &str, fallback: Option<(i32, i32)>, timeout_ms: u64) -> bool {
    if unsafe { click_visible_button_by_uia(name, timeout_ms) }.is_ok() {
        log_event(&format!("登录流程已通过控件查找调用按钮：{}", name));
        return true;
    }
    if let Some((x, y)) = fallback {
        log_event(&format!(
            "登录流程未找到按钮“{}”，使用分辨率点位兜底：({}, {})",
            name, x, y
        ));
        mouse_move(x, y);
        mouse_left_click();
        return true;
    }
    log_event(&format!("登录流程未找到按钮“{}”，且没有兜底点位", name));
    false
}

pub unsafe fn click_visible_checkbox_by_uia(name: &str, timeout_ms: u64) -> Result<(), String> {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED)
        .ok()
        .map_err(|error| format!("初始化UIA失败：{}", error))?;
    let result = (|| {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("创建UIA失败：{}", error))?;
        let root = automation
            .GetRootElement()
            .map_err(|error| format!("获取桌面根控件失败：{}", error))?;
        let checkbox = wait_for_named_control(
            &automation,
            &root,
            name,
            UIA_CheckBoxControlTypeId.0,
            timeout_ms,
        )?;
        let rect = checkbox
            .CurrentBoundingRectangle()
            .map_err(|error| format!("读取复选框“{}”位置失败：{}", name, error))?;
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return Err(format!("复选框“{}”没有有效屏幕位置", name));
        }
        let x = rect.left + (rect.right - rect.left) / 2;
        let y = rect.top + (rect.bottom - rect.top) / 2;
        let _ = checkbox.SetFocus();
        SetCursorPos(x, y);
        course_sleep(100);
        mouse_left_click();
        Ok(())
    })();
    CoUninitialize();
    result
}

pub unsafe fn click_visible_button_by_uia(name: &str, timeout_ms: u64) -> Result<(), String> {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED)
        .ok()
        .map_err(|error| format!("初始化UIA失败：{}", error))?;
    let result = (|| {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("创建UIA失败：{}", error))?;
        let root = automation
            .GetRootElement()
            .map_err(|error| format!("获取桌面根控件失败：{}", error))?;
        let button = wait_for_named_control(
            &automation,
            &root,
            name,
            UIA_ButtonControlTypeId.0,
            timeout_ms,
        )?;
        let rect = button
            .CurrentBoundingRectangle()
            .map_err(|error| format!("读取按钮“{}”位置失败：{}", name, error))?;
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return Err(format!("按钮“{}”没有有效屏幕位置", name));
        }
        let x = rect.left + (rect.right - rect.left) / 2;
        let y = rect.top + (rect.bottom - rect.top) / 2;
        let _ = button.SetFocus();
        SetCursorPos(x, y);
        course_sleep(80);
        if let Ok(invoke) =
            button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
        {
            invoke
                .Invoke()
                .map_err(|error| format!("调用按钮“{}”失败：{}", name, error))?;
        } else {
            mouse_left_click();
        }
        Ok(())
    })();
    CoUninitialize();
    result
}

pub fn default_medical_system_path() -> &'static str {
    r"C:\JHEMR\JHEMRCentral.Win.exe"
}

pub fn default_order_system_path() -> &'static str {
    r"D:\doctor\doctws.exe"
}

pub fn default_nursing_system_path() -> &'static str {
    r"D:\cmis-6.0\bin\MinimaxNIS.exe"
}

pub fn setting_or_default(value: &str, default_value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        default_value.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn configured_medical_system_path() -> String {
    let settings = load_settings();
    setting_or_default(&settings.medical_system_path, default_medical_system_path())
}

pub fn configured_order_system_path() -> String {
    let settings = load_settings();
    setting_or_default(&settings.order_system_path, default_order_system_path())
}

pub fn configured_nursing_system_path() -> String {
    let settings = load_settings();
    setting_or_default(&settings.nursing_system_path, default_nursing_system_path())
}

pub fn configured_remote_sign_server(settings: &Settings) -> String {
    setting_or_default(&settings.remote_sign_server, DEFAULT_REMOTE_SIGN_SERVER)
}

pub fn configured_remote_sign_port(settings: &Settings) -> u16 {
    if settings.remote_sign_port == 0 {
        DEFAULT_REMOTE_SIGN_PORT
    } else {
        settings.remote_sign_port
    }
}

pub fn normalized_remote_sign_port(value: &str) -> u16 {
    value
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .unwrap_or(DEFAULT_REMOTE_SIGN_PORT)
}

pub fn launch_points() -> LaunchPoints {
    match LAUNCH_RESOLUTION_PROFILE.load(Ordering::SeqCst).min(1) {
        1 => launch_points_2160(),
        _ => launch_points_1080(),
    }
}

pub fn launch_points_1080() -> LaunchPoints {
    LaunchPoints {
        medical_focus: (1038, 492),
        medical_login: (1023, 677),
    }
}

pub fn launch_points_2160() -> LaunchPoints {
    LaunchPoints {
        medical_focus: (1255, 485),
        medical_login: (1433, 316),
    }
}

pub unsafe fn start_cleanup_running_apps() {
    if CLEANUP_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("正在清理已运行程序...");
        return;
    }
    set_status("正在清理病历、住院医生站、Edge 和 Chrome...");
    thread::spawn(|| {
        let requested = cleanup_running_apps();
        CLEANUP_RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            set_status(&format!("已发送 {} 项程序清理请求。", requested));
        }
    });
}

pub fn cleanup_running_apps() -> usize {
    let mut image_names = vec![
        "msedge.exe".to_string(),
        "chrome.exe".to_string(),
        "JHEMRCentral.Win.exe".to_string(),
        "doctws.exe".to_string(),
        "EMR-Release.exe".to_string(),
    ];
    for path in [
        configured_medical_system_path(),
        configured_order_system_path(),
    ] {
        if let Some(name) = Path::new(&path)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.trim().is_empty())
        {
            if !image_names
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(name))
            {
                image_names.push(name.to_string());
            }
        }
    }

    let mut requested = 0;
    for image_name in image_names {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/IM", &image_name])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        requested += 1;
    }
    for window_title in ["EMR-Release 增加登录类型*", "卫生部北京医院住院医生站系统*"]
    {
        let filter = format!("WINDOWTITLE eq {}", window_title);
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/FI", &filter])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        requested += 1;
    }
    log_event("已执行运行程序清理：病历系统、住院医生站、Edge、Chrome。");
    requested
}

pub unsafe fn start_nursing_flow(account: String) {
    STOP_TYPING.store(false, Ordering::SeqCst);
    set_status("正在启动远卓护理，约 5 秒后自动输入账号密码...");
    thread::spawn(move || {
        run_nursing_flow(account);
    });
}

pub fn run_nursing_flow(account: String) {
    let _ = Command::new("taskkill")
        .args(["/IM", "MinimaxNIS.exe", "/F"])
        .status();
    sleep_interruptible(600);
    spawn_with_program_directory(&configured_nursing_system_path());
    sleep_interruptible(4000);
    let screen_x = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_y = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    mouse_move(screen_x / 2, screen_y * 2 / 3);
    mouse_left_click();
    sleep_interruptible(1000);
    press_named_key("Tab");
    sleep_interruptible(180);
    type_literal_text(&account);
    sleep_interruptible(180);
    press_named_key("Tab");
    sleep_interruptible(180);
    type_literal_text(&account);
    sleep_interruptible(180);
    press_named_key("Enter");
}

pub unsafe fn start_save_order_flow() {
    if SAVE_ORDER_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("医嘱自动保存正在执行。");
        return;
    }
    STOP_TYPING.store(false, Ordering::SeqCst);
    set_status("正在执行医嘱自动保存...");
    thread::spawn(|| {
        run_save_order_flow();
        SAVE_ORDER_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn run_save_order_flow() {
    press_alt_combo(0x53);
    sleep_interruptible(350);
    press_alt_combo(0x54);
    sleep_interruptible(350);
    press_alt_combo(0x59);
    sleep_interruptible(350);
    press_named_key("Enter");
}

pub unsafe fn show_vte_stall_alert() {
    if VTE_ALERT_SHOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    STOP_TYPING.store(true, Ordering::SeqCst);
    set_status("入院记录创建已停止；请确认是否完成VTE评估。");
    log_event("入院记录创建超时或失败，已终止流程并提示确认VTE评估");
    MessageBoxW(
        APP.hwnd,
        wide("请确认是否完成VTE评估").as_ptr(),
        wide("入院记录创建提醒").as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}


