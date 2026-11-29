use super::*;

// extracted from main.rs lines 7338-7405
pub fn parse_input_start_delay(value: &str) -> Result<u64, &'static str> {
    value.trim().parse::<u64>().ok().filter(|seconds| *seconds <= 60)
        .map(|seconds| seconds * 1000).ok_or("请输入 0–60 秒的整数。")
}

pub unsafe fn input_target(hwnd: Hwnd) -> Option<TypingTarget> {
    let mut process = 0;
    let thread = GetWindowThreadProcessId(hwnd, &mut process);
    if hwnd == 0 || thread == 0 || process == std::process::id() { return None; }
    let mut info = GuiThreadInfo { size: size_of::<GuiThreadInfo>() as u32, ..Default::default() };
    if GetGUIThreadInfo(thread, &mut info) == 0 || info.focus == 0 { return None; }
    Some(TypingTarget { window: hwnd, focus: info.focus })
}

pub unsafe fn remember_input_window(hwnd: Hwnd) {
    if let Some(target) = input_target(hwnd) {
        LAST_INPUT_WINDOW.store(target.window, Ordering::SeqCst);
        LAST_INPUT_FOCUS.store(target.focus, Ordering::SeqCst);
    }
}

pub unsafe fn target_has_focus(target: TypingTarget) -> bool {
    GetForegroundWindow() == target.window
        && input_target(target.window).map(|current| current.focus == target.focus).unwrap_or(false)
}

pub unsafe fn restore_clipboard_target_window(target: TypingTarget) -> bool {
    let hwnd = target.window;
    if hwnd == 0 || IsWindow(hwnd) == 0 || IsWindow(target.focus) == 0 {
        return false;
    }

    let current_thread = GetCurrentThreadId();
    let target_thread = GetWindowThreadProcessId(hwnd, null_mut());
    let foreground = GetForegroundWindow();
    let foreground_thread = if foreground != 0 {
        GetWindowThreadProcessId(foreground, null_mut())
    } else {
        0
    };

    let attached_target = target_thread != 0
        && target_thread != current_thread
        && AttachThreadInput(current_thread, target_thread, 1) != 0;
    let attached_foreground = foreground_thread != 0
        && foreground_thread != current_thread
        && foreground_thread != target_thread
        && AttachThreadInput(current_thread, foreground_thread, 1) != 0;

    ShowWindow(hwnd, SW_RESTORE);
    BringWindowToTop(hwnd);
    SetForegroundWindow(hwnd);
    SetActiveWindow(hwnd);

    if attached_target || target_thread == current_thread {
        SetFocus(target.focus);
    }
    let restored = target_has_focus(target);

    if attached_foreground {
        AttachThreadInput(current_thread, foreground_thread, 0);
    }
    if attached_target {
        AttachThreadInput(current_thread, target_thread, 0);
    }
    restored
}


// extracted from main.rs lines 8578-8962
pub fn press_alt_combo(vk: u16) {
    unsafe {
        send_virtual_key(0x12, false);
        sleep_interruptible(60);
        send_virtual_key(vk, false);
        sleep_interruptible(60);
        send_virtual_key(vk, true);
        sleep_interruptible(60);
        send_virtual_key(0x12, true);
    }
}

pub fn press_ctrl_a() {
    unsafe {
        send_virtual_key(0x11, false);
        sleep_interruptible(60);
        send_virtual_key(0x41, false);
        sleep_interruptible(60);
        send_virtual_key(0x41, true);
        sleep_interruptible(60);
        send_virtual_key(0x11, true);
    }
}

pub unsafe fn start_clinical_path_flow() {
    if CLINICAL_PATH_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("临床路径正在执行。");
        return;
    }
    STOP_TYPING.store(false, Ordering::SeqCst);
    set_status("正在执行临床路径...");
    thread::spawn(|| {
        run_clinical_path_flow();
        CLINICAL_PATH_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub unsafe fn start_clinical_path_continuous_flow() {
    if CLINICAL_PATH_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("临床路径正在执行。");
        return;
    }
    let loop_limit = match clinical_loop_count_limit() {
        Ok(limit) => limit,
        Err(message) => {
            CLINICAL_PATH_RUNNING.store(false, Ordering::SeqCst);
            set_status(&message);
            return;
        }
    };
    save_settings(&read_settings_from_ui());
    STOP_TYPING.store(false, Ordering::SeqCst);
    if let Some(limit) = loop_limit {
        set_status(&format!(
            "正在持续执行临床路径，共 {} 次；右Ctrl+右Alt可终止。",
            limit
        ));
    } else {
        set_status("正在持续执行临床路径；右Ctrl+右Alt终止。");
    }
    thread::spawn(move || {
        let mut completed = 0u32;
        while !STOP_TYPING.load(Ordering::SeqCst) {
            run_clinical_path_flow();
            completed += 1;
            if STOP_TYPING.load(Ordering::SeqCst) {
                break;
            }
            if loop_limit.map(|limit| completed >= limit).unwrap_or(false) {
                break;
            }
            clinical_path_next_item();
        }
        CLINICAL_PATH_RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            if STOP_TYPING.load(Ordering::SeqCst) {
                set_status(&format!("临床路径已停止，本次完成 {} 次。", completed));
            } else {
                set_status(&format!("临床路径已完成，共 {} 次。", completed));
            }
        }
    });
}

pub fn run_clinical_path_flow() {
    let profile = CLINICAL_PATH_RESOLUTION_PROFILE
        .load(Ordering::SeqCst)
        .min(1);
    let speed_level = clinical_path_speed_level(profile);
    if profile == 0 {
        mouse_move(730, 820);
        clinical_path_sleep(450, speed_level);
        mouse_move(815, 826);
        clinical_path_sleep(450, speed_level);
    }
    let script_name = if profile == 1 {
        "\u{4e34}\u{5e8a}\u{8def}\u{5f84}2160p.Q"
    } else {
        "\u{4e34}\u{5e8a}\u{8def}\u{5f84}.Q"
    };
    let text = fs::read_to_string(script_path(script_name))
        .or_else(|_| fs::read_to_string(asset_path("scripts", script_name)))
        .or_else(|_| match profile {
            0 => fs::read_to_string(r"C:\Users\卢盛华\Desktop\DeskShare\互通\vibeC\临床路径.Q"),
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no legacy 2160p script",
            )),
        })
        .or_else(|_| {
            fs::read_to_string(
                Path::new(r"C:\Users\卢盛华\Desktop\DeskShare\互通\resident_typer\scripts")
                    .join(script_name),
            )
        });
    let script = text.unwrap_or_else(|_| match profile {
        1 => String::from_utf8_lossy(include_bytes!("../scripts/临床路径2160p.Q")).into_owned(),
        _ => String::from_utf8_lossy(include_bytes!("../scripts/临床路径.Q")).into_owned(),
    });
    if profile == 0 {
        mouse_move(730, 820);
        clinical_path_sleep(450, speed_level);
    }
    run_q_mouse_keyboard_script(&script, true, speed_level);
}

pub fn clinical_path_next_item() {
    let profile = CLINICAL_PATH_RESOLUTION_PROFILE
        .load(Ordering::SeqCst)
        .min(1);
    let speed_level = clinical_path_speed_level(profile);
    press_named_key("Tab");
    clinical_path_sleep(180, speed_level);
    press_named_key("Tab");
    clinical_path_sleep(180, speed_level);
    press_named_key("Down");
    clinical_path_sleep(180, speed_level);
    press_named_key("Down");
    clinical_path_sleep(260, speed_level);
}

pub fn run_q_mouse_keyboard_script(script: &str, slow: bool, speed_level: usize) {
    for raw in script.lines() {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('\'') || line.starts_with('[') {
            continue;
        }
        if let Some(ms) = parse_delay(line) {
            sleep_interruptible(scaled_script_delay(ms, slow, speed_level));
        } else if let Some((x, y)) = parse_move_to(line) {
            mouse_move(x, y);
            if slow {
                clinical_path_sleep(100, speed_level);
            }
        } else if line.starts_with("LeftClick") {
            clinical_path_mouse_left_click(speed_level);
            if slow {
                clinical_path_sleep(350, speed_level);
            }
        } else if line.starts_with("LeftDown") {
            mouse_left_down();
            if slow {
                clinical_path_sleep(140, speed_level);
            }
        } else if line.starts_with("LeftUp") {
            mouse_left_up();
            if slow {
                clinical_path_sleep(200, speed_level);
            }
        } else if let Some((key, count)) = parse_key_command(line, "KeyPress") {
            for _ in 0..count {
                press_macro_key(&key);
                if slow {
                    clinical_path_sleep(140, speed_level);
                }
            }
        } else if let Some((key, count)) = parse_key_command(line, "KeyDown") {
            for _ in 0..count {
                if let Some(vk) = macro_key_to_vk(&key) {
                    unsafe { send_virtual_key(vk, false) };
                    if slow {
                        clinical_path_sleep(100, speed_level);
                    }
                }
            }
        } else if let Some((key, count)) = parse_key_command(line, "KeyUp") {
            for _ in 0..count {
                if let Some(vk) = macro_key_to_vk(&key) {
                    unsafe { send_virtual_key(vk, true) };
                    if slow {
                        clinical_path_sleep(125, speed_level);
                    }
                }
            }
        } else if let Some(text) = parse_say_string(line) {
            type_text(&text);
            if slow {
                clinical_path_sleep(200, speed_level);
            }
        } else if let Some(path) = parse_run_app(line) {
            spawn_with_program_directory(&path);
            if slow {
                clinical_path_sleep(540, speed_level);
            }
        }
    }
}

pub fn scaled_script_delay(ms: u64, slow: bool, speed_level: usize) -> u64 {
    let baseline = if slow {
        (((ms as f64) * 0.77).round() as u64).clamp(120, 1800)
    } else {
        ms
    };
    scaled_clinical_path_delay(baseline, speed_level)
}

pub fn clinical_path_speed_level(profile: usize) -> usize {
    clinical_path_speed_for_profile(
        profile,
        CLINICAL_PATH_SPEED_1080.load(Ordering::SeqCst),
        CLINICAL_PATH_SPEED_2160.load(Ordering::SeqCst),
    )
}

pub fn clinical_path_speed_for_profile(profile: usize, speed_1080: usize, speed_2160: usize) -> usize {
    normalized_clinical_speed_level(if profile == 1 { speed_2160 } else { speed_1080 })
}

pub fn clinical_path_speed_percent(level: usize) -> u64 {
    70 + (normalized_clinical_speed_level(level) as u64 - 1) * 15
}

pub fn scaled_clinical_path_delay(ms: u64, level: usize) -> u64 {
    let speed_percent = clinical_path_speed_percent(level);
    ((ms.saturating_mul(100) + speed_percent - 1) / speed_percent).max(1)
}

pub fn clinical_path_sleep(ms: u64, speed_level: usize) {
    sleep_interruptible(scaled_clinical_path_delay(ms, speed_level));
}

pub fn clinical_path_mouse_left_click(speed_level: usize) {
    mouse_left_down();
    clinical_path_sleep(40, speed_level);
    mouse_left_up();
}

pub fn parse_delay(line: &str) -> Option<u64> {
    line.strip_prefix("Delay ")?.trim().parse::<u64>().ok()
}

pub fn parse_move_to(line: &str) -> Option<(i32, i32)> {
    let rest = line.strip_prefix("MoveTo ")?.trim();
    let (x, y) = rest.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

pub fn parse_key_command(line: &str, command: &str) -> Option<(String, usize)> {
    let rest = line.strip_prefix(command)?.trim();
    if let Some(first_quote) = rest.find('"') {
        let after_first = &rest[first_quote + 1..];
        let second_quote = after_first.find('"')?;
        let key = after_first[..second_quote].to_string();
        let count = after_first[second_quote + 1..]
            .split(',')
            .nth(1)
            .and_then(|n| n.trim().parse::<usize>().ok())
            .unwrap_or(1);
        return Some((key, count));
    }
    let (key, count) = rest.split_once(',').unwrap_or((rest, "1"));
    Some((key.trim().to_string(), count.trim().parse().unwrap_or(1)))
}

pub fn parse_say_string(line: &str) -> Option<String> {
    let rest = line.strip_prefix("SayString ")?.trim();
    let first_quote = rest.find('"')?;
    let after_first = &rest[first_quote + 1..];
    let second_quote = after_first.find('"')?;
    Some(after_first[..second_quote].to_string())
}

pub fn parse_run_app(line: &str) -> Option<String> {
    let rest = line.strip_prefix("RunApp ")?.trim();
    let first_quote = rest.find('"')?;
    let after_first = &rest[first_quote + 1..];
    let second_quote = after_first.find('"')?;
    Some(after_first[..second_quote].to_string())
}

pub fn press_macro_key(key: &str) {
    if let Some(vk) = macro_key_to_vk(key) {
        unsafe {
            send_virtual_key(vk, false);
            sleep_interruptible(35);
            send_virtual_key(vk, true);
        }
        sleep_interruptible(60);
    } else {
        type_text(key);
    }
}

pub fn macro_key_to_vk(key: &str) -> Option<u16> {
    if let Ok(vk) = key.parse::<u16>() {
        return Some(vk);
    }
    key_to_vk(key).or_else(|| {
        if key.len() == 1 {
            let ch = key.chars().next().unwrap();
            if ch.is_ascii_alphanumeric() {
                return Some(ch.to_ascii_uppercase() as u16);
            }
        }
        None
    })
}

pub fn mouse_move(x: i32, y: i32) {
    unsafe {
        SetCursorPos(x, y);
        send_mouse_input(x, y, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
    }
}

pub fn mouse_left_down() {
    unsafe {
        send_mouse_button(MOUSEEVENTF_LEFTDOWN);
    }
}

pub fn mouse_left_up() {
    unsafe {
        send_mouse_button(MOUSEEVENTF_LEFTUP);
    }
}

pub fn mouse_left_click() {
    mouse_left_down();
    sleep_interruptible(40);
    mouse_left_up();
}

pub unsafe fn send_mouse_input(x: i32, y: i32, flags: u32) {
    let width = GetSystemMetrics(SM_CXSCREEN).max(1) - 1;
    let height = GetSystemMetrics(SM_CYSCREEN).max(1) - 1;
    let absolute_x = (x.clamp(0, width) * 65535) / width.max(1);
    let absolute_y = (y.clamp(0, height) * 65535) / height.max(1);
    let input = Input {
        input_type: INPUT_MOUSE,
        u: InputUnion {
            mi: MouseInput {
                dx: absolute_x,
                dy: absolute_y,
                mouse_data: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32);
}

pub unsafe fn send_mouse_button(flags: u32) {
    let input = Input {
        input_type: INPUT_MOUSE,
        u: InputUnion {
            mi: MouseInput {
                dx: 0,
                dy: 0,
                mouse_data: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32);
}


// extracted from main.rs lines 9057-9358
pub unsafe fn start_clipboard_typing_flow() {
    if TEMPLATE_TYPING_RUNNING.load(Ordering::SeqCst) {
        set_status("模板正在等待或输入，请先停止。");
        return;
    }
    if CLIPBOARD_TYPING_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("剪贴板内容正在输入。");
        return;
    }
    STOP_TYPING.store(false, Ordering::SeqCst);
    let target = TypingTarget {
        window: CLIPBOARD_TARGET_WINDOW.load(Ordering::SeqCst),
        focus: CLIPBOARD_TARGET_FOCUS.load(Ordering::SeqCst),
    };
    let delay = INPUT_START_DELAY_MS.load(Ordering::SeqCst);
    set_status("已读取快捷键；松开 Ctrl 和 Alt 后开始逐字输入。");
    thread::spawn(move || {
        let text = unsafe { read_clipboard_unicode_text() };
        let result = match text {
            Ok(text) if text.is_empty() => Err("剪贴板中没有文字".to_string()),
            Ok(text) => {
                let mut waited = 0;
                while activation_keys_held() && waited < 5000 && !STOP_TYPING.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(20));
                    waited += 20;
                }
                sleep_interruptible(delay);
                if STOP_TYPING.load(Ordering::SeqCst) {
                    Err("输入已取消".to_string())
                } else if activation_keys_held() {
                    Err("快捷键尚未松开，请松开后重试".to_string())
                } else if !restore_clipboard_target_window(target) {
                    Err("无法恢复原输入框焦点，请重新放置光标后重试".to_string())
                } else {
                    sleep_interruptible(120);
                    type_clipboard_text_fast(&text, target)
                }
            }
            Err(error) => Err(error),
        };
        CLIPBOARD_TYPING_RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            if STOP_TYPING.load(Ordering::SeqCst) {
                set_status("剪贴板逐字输入已停止。");
            } else if let Err(error) = result {
                set_status(&format!("剪贴板自动输入失败：{}", error));
            } else {
                set_status("剪贴板内容已逐字输入完成。");
            }
        }
    });
}

pub fn activation_keys_held() -> bool {
    unsafe { [0x11, 0x12, 0x56].iter().any(|key| GetAsyncKeyState(*key) < 0) }
}

pub unsafe fn read_clipboard_unicode_text() -> Result<String, String> {
    if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
        return Err("剪贴板中没有 Unicode 文本".to_string());
    }
    let mut opened = false;
    for _ in 0..8 {
        if OpenClipboard(0) != 0 {
            opened = true;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    if !opened {
        return Err("剪贴板正被其他程序占用".to_string());
    }

    let handle = GetClipboardData(CF_UNICODETEXT);
    if handle == 0 {
        CloseClipboard();
        return Err("无法读取剪贴板文本".to_string());
    }
    let pointer = GlobalLock(handle) as *const u16;
    if pointer.is_null() {
        CloseClipboard();
        return Err("无法锁定剪贴板文本".to_string());
    }

    let mut length = 0usize;
    const MAX_CLIPBOARD_UNITS: usize = 2_000_000;
    while length < MAX_CLIPBOARD_UNITS && *pointer.add(length) != 0 {
        length += 1;
    }
    let text = String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length));
    GlobalUnlock(handle);
    CloseClipboard();
    Ok(text)
}

pub fn type_clipboard_text_fast(text: &str, mut target: TypingTarget) -> Result<(), String> {
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Err("输入已停止".to_string());
        }
        if unsafe { !target_has_focus(target) } {
            return Err("输入框焦点发生变化，已停止输入".to_string());
        }
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                press_named_key("Enter");
                thread::sleep(Duration::from_millis(35));
            }
            '\n' => {
                press_named_key("Enter");
                thread::sleep(Duration::from_millis(35));
            }
            '\t' => {
                press_named_key("Tab");
                thread::sleep(Duration::from_millis(35));
            }
            _ => {
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    unsafe {
                        send_unicode_key(*unit, false);
                        send_unicode_key(*unit, true);
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
        if matches!(ch, '\r' | '\n' | '\t') {
            if let Some(current) = unsafe { input_target(target.window) } {
                target.focus = current.focus;
            }
        }
    }
    Ok(())
}

pub fn type_text(text: &str) {
    for ch in text.chars() {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }
        match ch {
            '\r' => continue,
            '\n' => press_named_key("Enter"),
            '\t' => press_named_key("Tab"),
            _ => unsafe {
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    send_unicode_key(*unit, false);
                    send_unicode_key(*unit, true);
                }
            },
        }
        thread::sleep(Duration::from_millis(25));
    }
}

pub fn type_literal_text(text: &str) {
    for ch in text.chars() {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }
        for unit in ch.encode_utf16(&mut [0; 2]) {
            unsafe {
                send_unicode_key(*unit, false);
                send_unicode_key(*unit, true);
            }
            thread::sleep(Duration::from_millis(70));
        }
    }
}

pub fn press_named_key(key: &str) {
    if let Some(vk) = key_to_vk(key) {
        unsafe {
            send_virtual_key(vk, false);
            thread::sleep(Duration::from_millis(50));
            send_virtual_key(vk, true);
        }
    }
}

pub fn press_shift_repeat_key(key: &str, count: usize) {
    if let Some(vk) = key_to_vk(key) {
        unsafe {
            send_virtual_key(0x10, false);
            thread::sleep(Duration::from_millis(60));
            for _ in 0..count {
                if STOP_TYPING.load(Ordering::SeqCst) {
                    break;
                }
                send_virtual_key(vk, false);
                thread::sleep(Duration::from_millis(55));
                send_virtual_key(vk, true);
                thread::sleep(Duration::from_millis(110));
            }
            send_virtual_key(0x10, true);
        }
    }
}

pub fn sleep_interruptible(ms: u64) {
    let mut remaining = ms;
    while remaining > 0 {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }
        let step = remaining.min(50);
        thread::sleep(Duration::from_millis(step));
        remaining -= step;
    }
}

pub fn scaled_course_delay(ms: u64) -> u64 {
    ((ms * COURSE_SPEED_PERCENT + 99) / 100).max(15)
}

pub fn course_sleep(ms: u64) {
    sleep_interruptible(scaled_course_delay(ms));
}

pub fn spawn_with_program_directory(path: &str) {
    let program = PathBuf::from(path);
    let is_script = matches!(
        program.extension().and_then(|value| value.to_str()),
        Some("bat") | Some("BAT") | Some("cmd") | Some("CMD")
    );
    let mut command = if is_script {
        let mut command = Command::new("cmd.exe");
        command.args(["/D", "/S", "/C", path]);
        command
    } else {
        Command::new(&program)
    };
    if let Some(parent) = program.parent() {
        command.current_dir(parent);
    }
    let _ = command.spawn();
}

pub fn key_to_vk(key: &str) -> Option<u16> {
    match key.to_ascii_lowercase().as_str() {
        "tab" => Some(0x09),
        "enter" => Some(0x0D),
        "backspace" => Some(0x08),
        "delete" | "del" => Some(0x2E),
        "right" => Some(0x27),
        "left" => Some(0x25),
        "up" => Some(0x26),
        "down" => Some(0x28),
        "space" => Some(0x20),
        "f4" => Some(0x73),
        "esc" | "escape" => Some(0x1B),
        "shift" => Some(0x10),
        "ctrl" | "control" => Some(0x11),
        "alt" => Some(0x12),
        _ => None,
    }
}

pub unsafe fn send_unicode_key(ch: u16, key_up: bool) {
    let flags = KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 };
    let input = Input {
        input_type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: 0,
                w_scan: ch,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32);
}

pub unsafe fn send_virtual_key(vk: u16, key_up: bool) {
    let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
    let extended = matches!(
        vk,
        0x21 | 0x22 | 0x23 | 0x24 | 0x25 | 0x26 | 0x27 | 0x28 | 0x2D | 0x2E
    );
    let input = Input {
        input_type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: 0,
                w_scan: scan,
                dw_flags: KEYEVENTF_SCANCODE
                    | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }
                    | if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dw_extra_info: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32);
}


// extracted from main.rs lines 9429-9532
pub extern "system" fn keyboard_proc(n_code: i32, w_param: Wparam, l_param: Lparam) -> Lresult {
    unsafe {
        if n_code == HC_ACTION {
            let event = *(l_param as *const KbdllHookStruct);
            let is_down = w_param as u32 == WM_KEYDOWN || w_param as u32 == WM_SYSKEYDOWN;
            let is_up = w_param as u32 == WM_KEYUP || w_param as u32 == WM_SYSKEYUP;

            if matches!(event.vk_code, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) {
                CTRL_DOWN.store(is_down && !is_up, Ordering::SeqCst);
            }
            if matches!(event.vk_code, VK_MENU | VK_LMENU | VK_RMENU) {
                ALT_DOWN.store(is_down && !is_up, Ordering::SeqCst);
            }
            if event.vk_code == VK_RCONTROL {
                RIGHT_CTRL_DOWN.store(is_down && !is_up, Ordering::SeqCst);
            }
            if event.vk_code == VK_RMENU {
                RIGHT_ALT_DOWN.store(is_down && !is_up, Ordering::SeqCst);
            }

            if RIGHT_CTRL_DOWN.load(Ordering::SeqCst) && RIGHT_ALT_DOWN.load(Ordering::SeqCst) {
                STOP_TYPING.store(true, Ordering::SeqCst);
                if APP.status != 0 {
                    set_status("已通过右Ctrl+右Alt停止输入");
                }
            }

            if event.vk_code == VK_V {
                let clipboard_hotkey = checkbox_checked(ID_CLIPBOARD_AUTO)
                    && CTRL_DOWN.load(Ordering::SeqCst)
                    && ALT_DOWN.load(Ordering::SeqCst)
                    && !(RIGHT_CTRL_DOWN.load(Ordering::SeqCst)
                        && RIGHT_ALT_DOWN.load(Ordering::SeqCst));
                if is_down && clipboard_hotkey {
                    if !CLIPBOARD_HOTKEY_DOWN.swap(true, Ordering::SeqCst) {
                        // Capture this before starting the worker. At this
                        // point it is still the window where the user placed
                        // the caret, rather than the assistant's status UI.
                        let target = input_target(GetForegroundWindow());
                        // Always refresh the value, including when the
                        // assistant itself is foreground, so a prior target
                        // can never be reused accidentally.
                        if !CLIPBOARD_TYPING_RUNNING.load(Ordering::SeqCst) {
                            CLIPBOARD_TARGET_WINDOW.store(target.map(|t| t.window).unwrap_or(0), Ordering::SeqCst);
                            CLIPBOARD_TARGET_FOCUS.store(target.map(|t| t.focus).unwrap_or(0), Ordering::SeqCst);
                            PostMessageW(APP.hwnd, WM_START_CLIPBOARD_TYPING, 0, 0);
                        }
                    }
                    return 1;
                }
                if is_up && CLIPBOARD_HOTKEY_DOWN.swap(false, Ordering::SeqCst) {
                    return 1;
                }
            }

            if event.vk_code == VK_A {
                let screenshot_hotkey = checkbox_checked(ID_SCREENSHOT_HOTKEY)
                    && ALT_DOWN.load(Ordering::SeqCst)
                    && !CTRL_DOWN.load(Ordering::SeqCst);
                if is_down && screenshot_hotkey {
                    if !SCREENSHOT_HOTKEY_DOWN.swap(true, Ordering::SeqCst) {
                        PostMessageW(APP.hwnd, WM_SCREENSHOT_START, 0, 0);
                    }
                    return 1;
                }
                if is_up && SCREENSHOT_HOTKEY_DOWN.swap(false, Ordering::SeqCst) {
                    return 1;
                }
            }

            if event.vk_code == VK_INSERT && checkbox_checked(ID_SHORTCUT_SAVE_ORDER) {
                if is_down && !INSERT_HOTKEY_DOWN.swap(true, Ordering::SeqCst) {
                    start_save_order_flow();
                }
                if is_up {
                    INSERT_HOTKEY_DOWN.store(false, Ordering::SeqCst);
                }
                return 1;
            }

            if event.vk_code == VK_F1 {
                if w_param as u32 == WM_SYSKEYDOWN
                    && !ALT_F1_HOTKEY_DOWN.swap(true, Ordering::SeqCst)
                {
                    start_clinical_path_flow();
                }
                if is_up {
                    ALT_F1_HOTKEY_DOWN.store(false, Ordering::SeqCst);
                }
            }
            if event.vk_code == VK_F2 {
                if w_param as u32 == WM_SYSKEYDOWN
                    && !ALT_F2_HOTKEY_DOWN.swap(true, Ordering::SeqCst)
                {
                    start_clinical_path_continuous_flow();
                }
                if is_up {
                    ALT_F2_HOTKEY_DOWN.store(false, Ordering::SeqCst);
                }
            }
        }
        CallNextHookEx(0, n_code, w_param, l_param)
    }
}

