use super::*;

// extracted from main.rs lines 6946-7337
pub unsafe fn start_create_courses_flow(
    kind: CourseBatchKind,
    base_time: String,
    attending_superior: String,
    chief_superior: String,
) {
    if CREATE_ALL_COURSES_RUNNING.swap(true, Ordering::SeqCst) {
        set_status("一键创建病程正在执行。");
        log_event("重复点击被忽略：一键创建病程已经在运行");
        return;
    }
    let run_id = COURSE_RUN_ID
        .fetch_add(1, Ordering::SeqCst)
        .saturating_add(1);
    CURRENT_COURSE_ITEM.store(0, Ordering::SeqCst);
    VTE_ALERT_SHOWN.store(false, Ordering::SeqCst);
    let (batch_label, count) = match kind {
        CourseBatchKind::Preop => ("术前病程", PREOP_COURSE_SPECS.len()),
        CourseBatchKind::Postop => ("术后病程", POSTOP_COURSE_SPECS.len()),
    };
    log_event(&format!(
        "========== 一键创建{}开始，基准时间={}，版本={} ==========",
        batch_label, base_time, APP_VERSION
    ));
    log_event(&format!(
        "本次上级医师：主治={}，主任={}",
        attending_superior, chief_superior
    ));
    let (base_date, _) = match parse_base_datetime(&base_time) {
        Ok(value) => value,
        Err(error) => {
            CREATE_ALL_COURSES_RUNNING.store(false, Ordering::SeqCst);
            set_status(&format!("{}时间格式错误：{}", batch_label, error));
            log_event(&format!("{}时间格式错误：{}", batch_label, error));
            return;
        }
    };
    STOP_TYPING.store(false, Ordering::SeqCst);
    set_status(&format!("约1秒后开始创建{}份{}。", count, batch_label));
    if matches!(kind, CourseBatchKind::Preop) {
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(18));
            if COURSE_RUN_ID.load(Ordering::SeqCst) == run_id
                && CREATE_ALL_COURSES_RUNNING.load(Ordering::SeqCst)
                && CURRENT_COURSE_ITEM.load(Ordering::SeqCst) == 1
            {
                unsafe {
                    show_vte_stall_alert();
                }
            }
        });
    }
    thread::spawn(move || {
        sleep_interruptible(1000);
        let result = if STOP_TYPING.load(Ordering::SeqCst) {
            Ok(())
        } else {
            run_create_courses(kind, base_date, attending_superior, chief_superior)
        };
        let failed_on_admission = result.is_err()
            && matches!(kind, CourseBatchKind::Preop)
            && CURRENT_COURSE_ITEM.load(Ordering::SeqCst) == 1;
        if failed_on_admission {
            unsafe {
                show_vte_stall_alert();
            }
        }
        CURRENT_COURSE_ITEM.store(0, Ordering::SeqCst);
        CREATE_ALL_COURSES_RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            if STOP_TYPING.load(Ordering::SeqCst) {
                set_status("一键创建病程已停止。");
                log_event("流程被右Ctrl+右Alt手动停止");
            } else if let Err(error) = result {
                set_status(&format!("一键创建病程失败：{}", error));
                log_event(&format!("流程失败：{}", error));
            } else {
                set_status(&format!("{}份{}创建流程已完成。", count, batch_label));
                log_event(&format!("{}份{}创建流程完成", count, batch_label));
            }
        }
    });
}

pub fn run_create_courses(
    kind: CourseBatchKind,
    base_date: SimpleDate,
    attending_superior: String,
    chief_superior: String,
) -> Result<(), String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|error| format!("初始化UI Automation失败：{}", error))?;

        let result = (|| {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|error| format!("创建UI Automation失败：{}", error))?;
            let root = automation
                .GetRootElement()
                .map_err(|error| format!("读取桌面控件树失败：{}", error))?;
            let emr = find_emr_window(&automation, &root)?;
            let mut config = load_create_courses_config();
            if !attending_superior.trim().is_empty() {
                config.attending_superior = attending_superior.trim().to_string();
            }
            if !chief_superior.trim().is_empty() {
                config.chief_superior = chief_superior.trim().to_string();
            }

            let specs: &[CourseCreateSpec] = match kind {
                CourseBatchKind::Preop => &PREOP_COURSE_SPECS,
                CourseBatchKind::Postop => &POSTOP_COURSE_SPECS,
            };
            for (index, spec) in specs.iter().enumerate() {
                if STOP_TYPING.load(Ordering::SeqCst) {
                    break;
                }
                CURRENT_COURSE_ITEM.store(index + 1, Ordering::SeqCst);
                set_status(&format!(
                    "正在创建 {}/{}：{}",
                    index + 1,
                    specs.len(),
                    spec.template
                ));
                log_event(&format!(
                    "开始第{}/{}项：{}，父目录={}，日期偏移={}天，时间={}",
                    index + 1,
                    specs.len(),
                    spec.template,
                    spec.parent,
                    spec.day_offset,
                    spec.clock
                ));
                create_one_course(&automation, &root, &emr, *spec, base_date, &config)
                    .map_err(|error| format!("第{}项“{}”：{}", index + 1, spec.template, error))?;
                log_event(&format!(
                    "第{}/{}项完成：{}",
                    index + 1,
                    specs.len(),
                    spec.template
                ));
                CURRENT_COURSE_ITEM.store(0, Ordering::SeqCst);
            }
            Ok(())
        })();

        CoUninitialize();
        result
    }
}

#[derive(Default)]
pub struct CreateCoursesConfig {
    pub attending_superior: String,
    pub chief_superior: String,
}

pub fn create_one_course(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    emr: &IUIAutomationElement,
    spec: CourseCreateSpec,
    base_date: SimpleDate,
    config: &CreateCoursesConfig,
) -> Result<(), String> {
    unsafe {
        let parent =
            find_last_named_control(automation, emr, spec.parent, UIA_TreeItemControlTypeId.0)
                .map_err(|_| format!("未找到主目录“{}”", spec.parent))?;
        select_tree_item(&parent, spec.parent)?;
        log_event(&format!("已选中父目录“{}”，准备发送F4", spec.parent));
        press_named_key("F4");

        let template_window = wait_for_template_window(automation, 6000)?;
        log_event("已找到“模板列表”窗口");
        let template = find_template_item(automation, &template_window, spec.template)?;
        select_tree_item(&template, spec.template)?;
        log_event(&format!("已选中模板“{}”", spec.template));
        course_sleep(140);

        if let Some(document_title) = resolve_course_document_title(spec, config) {
            set_template_document_title(automation, &template_window, &document_title)?;
            log_event(&format!("文档标题已设置并验证：{}", document_title));
        }

        let date = add_days(base_date, spec.day_offset);
        let clock = spec.clock;
        let datetime = format!(
            "{:04}-{:02}-{:02} {}",
            date.year, date.month, date.day, clock
        );
        set_template_datetime(automation, &template_window, &datetime, date, clock)?;
        log_event(&format!("模板时间已设置并验证：{}", datetime));

        if let Some(superior_kind) = spec.superior_kind {
            let superior = match superior_kind {
                SuperiorKind::Attending => config.attending_superior.trim(),
                SuperiorKind::Chief => config.chief_superior.trim(),
            };
            if superior.is_empty() {
                return Err("create_courses_config.txt中的上级医师为空".to_string());
            }
            set_superior(automation, root, &template_window, superior)?;
        }

        log_event("准备非阻塞点击模板列表右下角“确定”");
        click_named_button_nonblocking(automation, &template_window, "确定")?;
        log_event("模板列表“确定”已完成鼠标点击");
        if spec.template == "神经外科入院记录二" {
            set_status("入院记录：正在确认过敏史...");
            log_event("模板确定点击完成；立即发送Enter确认过敏史，不使用固定等待");
            press_named_key("Enter");
        }
        log_event("等待模板列表关闭及可选提示窗口");
        wait_for_course_creation_completion(automation, root, 6000)?;
        log_event("已确认模板列表关闭");
        course_sleep(260);
        Ok(())
    }
}

pub fn resolve_course_document_title(
    spec: CourseCreateSpec,
    config: &CreateCoursesConfig,
) -> Option<String> {
    match spec.document_title {
        CourseDocumentTitle::Default => None,
        CourseDocumentTitle::PostopDayOneSurgeon => Some(format!(
            "术后第1日{}术者查房记录",
            config.chief_superior.trim()
        )),
        CourseDocumentTitle::Fixed(title) => Some(title.to_string()),
    }
}

pub unsafe fn confirm_dialog_with_fallback(
    automation: &IUIAutomation,
    _root: &IUIAutomationElement,
    dialog: &IUIAutomationElement,
    dialog_name: &str,
) -> Result<(), String> {
    let button = find_last_named_control(automation, dialog, "确定", UIA_ButtonControlTypeId.0)?;
    let rect = button
        .CurrentBoundingRectangle()
        .map_err(|error| format!("读取“{}”确定按钮位置失败：{}", dialog_name, error))?;
    let x = rect.left + (rect.right - rect.left) / 2;
    let y = rect.top + (rect.bottom - rect.top) / 2;

    let mut title_hwnd = find_top_level_window(dialog_name);
    for _ in 0..5 {
        if title_hwnd != 0 {
            break;
        }
        thread::sleep(Duration::from_millis(60));
        title_hwnd = find_top_level_window(dialog_name);
    }
    let dialog_hwnd = if title_hwnd != 0 {
        title_hwnd
    } else {
        dialog
            .CurrentNativeWindowHandle()
            .ok()
            .filter(|hwnd| !hwnd.0.is_null())
            .map(|hwnd| hwnd.0 as Hwnd)
            .unwrap_or(0)
    };
    let track_by_title = title_hwnd != 0;
    let button_hwnd = button
        .CurrentNativeWindowHandle()
        .ok()
        .filter(|hwnd| !hwnd.0.is_null())
        .map(|hwnd| hwnd.0 as Hwnd)
        .unwrap_or(0);

    log_event(&format!(
        "弹窗“{}”：title_hwnd=0x{:X}，dialog_hwnd=0x{:X}，button_hwnd=0x{:X}，按钮中心=({}, {})",
        dialog_name, title_hwnd, dialog_hwnd, button_hwnd, x, y
    ));
    SetCursorPos(x, y);

    for key in ["Enter", "Space", "Enter"] {
        if dialog_hwnd != 0 {
            force_foreground_window(dialog_hwnd);
        }
        let _ = dialog.SetFocus();
        course_sleep(220);
        SetCursorPos(x, y);
        log_event(&format!("弹窗“{}”：发送{}", dialog_name, key));
        press_named_key(key);
        if wait_for_dialog_to_close(dialog_name, dialog_hwnd, track_by_title, 650) {
            log_event(&format!("弹窗“{}”已在发送{}后关闭", dialog_name, key));
            return Ok(());
        }
    }

    log_event(&format!(
        "弹窗“{}”：移动鼠标并执行可见左键点击",
        dialog_name
    ));
    SetCursorPos(x, y);
    course_sleep(120);
    mouse_left_click();
    if wait_for_dialog_to_close(dialog_name, dialog_hwnd, track_by_title, 1200) {
        log_event(&format!("弹窗“{}”已在鼠标点击后关闭", dialog_name));
        return Ok(());
    }

    if button_hwnd != 0 {
        log_event(&format!("弹窗“{}”：发送非阻塞BM_CLICK", dialog_name));
        PostMessageW(button_hwnd, BM_CLICK, 0, 0);
    }
    if dialog_hwnd != 0 {
        PostMessageW(dialog_hwnd, WM_KEYDOWN, 0x0D, 1);
        PostMessageW(dialog_hwnd, WM_KEYUP, 0x0D, 0xC0000001_u32 as Lparam);
    }
    if wait_for_dialog_to_close(dialog_name, dialog_hwnd, track_by_title, 1500) {
        log_event(&format!("弹窗“{}”已在非阻塞消息后关闭", dialog_name));
        return Ok(());
    }

    let error = format!("“{}”窗口仍然存在，确认流程已停止", dialog_name);
    log_event(&error);
    Err(error)
}

pub unsafe fn wait_for_dialog_to_close(
    dialog_name: &str,
    dialog_hwnd: Hwnd,
    track_by_title: bool,
    timeout_ms: u64,
) -> bool {
    let mut waited = 0;
    while waited <= timeout_ms {
        if track_by_title {
            let current = find_top_level_window(dialog_name);
            if current == 0 || IsWindowVisible(current) == 0 {
                return true;
            }
        } else if dialog_hwnd != 0 {
            if IsWindow(dialog_hwnd) == 0 || IsWindowVisible(dialog_hwnd) == 0 {
                return true;
            }
        }
        thread::sleep(Duration::from_millis(50));
        waited += 50;
    }
    false
}

pub unsafe fn find_top_level_window(title: &str) -> Hwnd {
    let title = wide(title);
    FindWindowW(null(), title.as_ptr())
}

pub unsafe fn force_foreground_window(hwnd: Hwnd) {
    if hwnd == 0 || IsWindow(hwnd) == 0 {
        return;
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
    SetFocus(hwnd);

    if attached_foreground {
        AttachThreadInput(current_thread, foreground_thread, 0);
    }
    if attached_target {
        AttachThreadInput(current_thread, target_thread, 0);
    }
}


// extracted from main.rs lines 7406-8203
pub unsafe fn wait_for_course_creation_completion(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    timeout_ms: u64,
) -> Result<(), String> {
    let mut waited = 0;
    while waited <= timeout_ms {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Ok(());
        }

        let prompt_hwnd = find_top_level_window("提示信息");
        if prompt_hwnd != 0 && IsWindowVisible(prompt_hwnd) != 0 {
            log_event("检测到“提示信息”窗口，准备确认");
            let dialog = automation
                .ElementFromHandle(WindowsHwnd(prompt_hwnd as *mut std::ffi::c_void))
                .map_err(|error| format!("读取“提示信息”窗口失败：{}", error))?;
            confirm_dialog_with_fallback(automation, root, &dialog, "提示信息")?;
        }

        let allergy_hwnd = find_top_level_window("过敏史");
        if allergy_hwnd != 0 && IsWindowVisible(allergy_hwnd) != 0 {
            log_event("过敏史窗口仍存在；立即发送Enter再次确认");
            force_foreground_window(allergy_hwnd);
            press_named_key("Enter");
        }

        let template_hwnd = find_top_level_window("模板列表");
        if template_hwnd == 0 || IsWindowVisible(template_hwnd) == 0 {
            return Ok(());
        }
        if waited % 1000 == 0 {
            log_event(&format!(
                "等待模板列表关闭：已等待{}ms，template_hwnd=0x{:X}",
                waited, template_hwnd
            ));
        }
        thread::sleep(Duration::from_millis(70));
        waited += 70;
    }
    log_event("等待模板列表关闭超时");
    Err("模板确认后窗口未关闭".to_string())
}

pub unsafe fn find_emr_window(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> Result<IUIAutomationElement, String> {
    let foreground = GetForegroundWindow();
    if foreground != 0 {
        if let Ok(element) =
            automation.ElementFromHandle(WindowsHwnd(foreground as *mut std::ffi::c_void))
        {
            let name = element
                .CurrentName()
                .map(|value| value.to_string())
                .unwrap_or_default();
            if is_emr_window_title(&name) {
                return Ok(element);
            }
        }
    }

    let condition = automation
        .CreateTrueCondition()
        .map_err(|error| format!("创建窗口查找条件失败：{}", error))?;
    let children = root
        .FindAll(TreeScope_Children, &condition)
        .map_err(|error| format!("枚举桌面窗口失败：{}", error))?;
    let count = children.Length().unwrap_or(0);
    for index in 0..count {
        if let Ok(element) = children.GetElement(index) {
            if element.CurrentControlType().ok() == Some(UIA_WindowControlTypeId) {
                let name = element
                    .CurrentName()
                    .map(|value| value.to_string())
                    .unwrap_or_default();
                if is_emr_window_title(&name) {
                    return Ok(element);
                }
            }
        }
    }
    Err("未找到当前打开的嘉和/嘉禾电子病历平台窗口".to_string())
}

pub fn is_emr_window_title(title: &str) -> bool {
    let normalized: String = title
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(|ch| ch.to_lowercase())
        .collect();
    let has_product_name = normalized.contains("电子病历平台")
        || normalized.contains("嘉和电子病历")
        || normalized.contains("嘉禾电子病历");
    let has_vendor_or_version =
        normalized.contains("嘉和") || normalized.contains("嘉禾") || normalized.contains("v6");
    has_product_name && has_vendor_or_version
}

pub unsafe fn named_control_condition(
    automation: &IUIAutomation,
    name: &str,
    control_type: i32,
) -> Result<windows::Win32::UI::Accessibility::IUIAutomationCondition, String> {
    let name_value = VARIANT::from(BSTR::from(name));
    let name_condition = automation
        .CreatePropertyCondition(UIA_NamePropertyId, &name_value)
        .map_err(|error| format!("创建名称条件失败：{}", error))?;
    let type_value = VARIANT::from(control_type);
    let type_condition = automation
        .CreatePropertyCondition(UIA_ControlTypePropertyId, &type_value)
        .map_err(|error| format!("创建控件类型条件失败：{}", error))?;
    automation
        .CreateAndCondition(&name_condition, &type_condition)
        .map_err(|error| format!("组合控件条件失败：{}", error))
}

pub unsafe fn find_last_named_control(
    automation: &IUIAutomation,
    scope: &IUIAutomationElement,
    name: &str,
    control_type: i32,
) -> Result<IUIAutomationElement, String> {
    let condition = named_control_condition(automation, name, control_type)?;
    let elements = scope
        .FindAll(TreeScope_Descendants, &condition)
        .map_err(|error| format!("查找“{}”失败：{}", name, error))?;
    let count = elements.Length().unwrap_or(0);
    if count <= 0 {
        return Err(format!("未找到“{}”", name));
    }
    elements
        .GetElement(count - 1)
        .map_err(|error| format!("读取“{}”失败：{}", name, error))
}

pub unsafe fn wait_for_template_window(
    automation: &IUIAutomation,
    timeout_ms: u64,
) -> Result<IUIAutomationElement, String> {
    let mut waited = 0;
    while waited <= timeout_ms {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Err("用户已停止自动化".to_string());
        }
        let hwnd = find_top_level_window("模板列表");
        if hwnd != 0 && IsWindowVisible(hwnd) != 0 {
            return automation
                .ElementFromHandle(WindowsHwnd(hwnd as *mut std::ffi::c_void))
                .map_err(|error| format!("读取“模板列表”窗口失败：{}", error));
        }
        thread::sleep(Duration::from_millis(50));
        waited += 50;
    }
    Err("等待“模板列表”超时".to_string())
}

pub unsafe fn wait_for_named_control(
    automation: &IUIAutomation,
    scope: &IUIAutomationElement,
    name: &str,
    control_type: i32,
    timeout_ms: u64,
) -> Result<IUIAutomationElement, String> {
    let condition = named_control_condition(automation, name, control_type)?;
    let mut waited = 0;
    while waited <= timeout_ms {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Err("用户已停止自动化".to_string());
        }
        if let Ok(element) = scope.FindFirst(TreeScope_Descendants, &condition) {
            return Ok(element);
        }
        thread::sleep(Duration::from_millis(20));
        waited += 20;
    }
    Err(format!("等待“{}”超时", name))
}

pub unsafe fn find_first_control_by_type(
    automation: &IUIAutomation,
    scope: &IUIAutomationElement,
    control_type: i32,
) -> Result<IUIAutomationElement, String> {
    let type_value = VARIANT::from(control_type);
    let condition = automation
        .CreatePropertyCondition(UIA_ControlTypePropertyId, &type_value)
        .map_err(|error| format!("创建控件类型条件失败：{}", error))?;
    scope
        .FindFirst(TreeScope_Descendants, &condition)
        .map_err(|error| format!("查找控件失败：{}", error))
}

pub unsafe fn select_tree_item(element: &IUIAutomationElement, name: &str) -> Result<(), String> {
    if let Ok(scroll) =
        element.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId)
    {
        let _ = scroll.ScrollIntoView();
    }
    move_cursor_to_element(element);
    let selection: IUIAutomationSelectionItemPattern = element
        .GetCurrentPatternAs(UIA_SelectionItemPatternId)
        .map_err(|_| format!("“{}”不支持SelectionItemPattern", name))?;
    selection
        .Select()
        .map_err(|error| format!("选中“{}”失败：{}", name, error))?;
    element
        .SetFocus()
        .map_err(|error| format!("聚焦“{}”失败：{}", name, error))
}

pub unsafe fn click_named_button_nonblocking(
    automation: &IUIAutomation,
    scope: &IUIAutomationElement,
    name: &str,
) -> Result<(), String> {
    let button = find_last_named_control(automation, scope, name, UIA_ButtonControlTypeId.0)?;
    let rect = button
        .CurrentBoundingRectangle()
        .map_err(|error| format!("读取按钮“{}”位置失败：{}", name, error))?;
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return Err(format!("按钮“{}”没有有效的屏幕位置", name));
    }
    let x = rect.left + (rect.right - rect.left) / 2;
    let y = rect.top + (rect.bottom - rect.top) / 2;
    SetCursorPos(x, y);
    course_sleep(140);
    mouse_left_click();
    Ok(())
}

pub unsafe fn move_cursor_to_element(element: &IUIAutomationElement) {
    if let Ok(rect) = element.CurrentBoundingRectangle() {
        if rect.right > rect.left && rect.bottom > rect.top {
            SetCursorPos(
                rect.left + (rect.right - rect.left) / 2,
                rect.top + (rect.bottom - rect.top) / 2,
            );
        }
    }
}

pub unsafe fn set_template_document_title(
    automation: &IUIAutomation,
    template_window: &IUIAutomationElement,
    title: &str,
) -> Result<(), String> {
    let edits = find_controls_by_type(automation, template_window, UIA_EditControlTypeId.0)?;
    let candidates: Vec<(Rect, IUIAutomationElement)> = edits
        .into_iter()
        .filter_map(|element| {
            let rect = element.CurrentBoundingRectangle().ok()?;
            (rect.right > rect.left && rect.bottom > rect.top).then_some((
                Rect {
                    left: rect.left,
                    top: rect.top,
                    right: rect.right,
                    bottom: rect.bottom,
                },
                element,
            ))
        })
        .collect();
    let candidate_rects: Vec<Rect> = candidates.iter().map(|(rect, _)| *rect).collect();
    let title_edit = document_title_candidate_index(&candidate_rects)
        .and_then(|index| candidates.get(index))
        .map(|(_, element)| element.clone())
        .ok_or_else(|| "未找到底部文档标题输入框".to_string())?;

    move_cursor_to_element(&title_edit);
    title_edit
        .SetFocus()
        .map_err(|error| format!("聚焦文档标题输入框失败：{}", error))?;
    course_sleep(80);
    press_ctrl_a();
    course_sleep(60);
    press_named_key("Delete");
    course_sleep(60);
    type_literal_text(title);
    course_sleep(120);

    if element_readable_values(&title_edit)
        .iter()
        .any(|value| value.trim() == title)
    {
        return Ok(());
    }

    if let Ok(value) =
        title_edit.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
    {
        value
            .SetValue(&BSTR::from(title))
            .map_err(|error| format!("写入文档标题失败：{}", error))?;
        course_sleep(120);
        if element_readable_values(&title_edit)
            .iter()
            .any(|current| current.trim() == title)
        {
            return Ok(());
        }
    }

    Err(format!("文档标题写入后校验失败，期望：{}", title))
}

pub fn document_title_candidate_index(rects: &[Rect]) -> Option<usize> {
    let bottom_top = rects.iter().map(|rect| rect.top).max()?;
    let bottom_row_threshold = bottom_top.saturating_sub(12);
    rects
        .iter()
        .enumerate()
        .filter(|(_, rect)| rect.top >= bottom_row_threshold)
        .min_by_key(|(_, rect)| rect.left)
        .map(|(index, _)| index)
}

pub unsafe fn find_template_item(
    automation: &IUIAutomation,
    template_window: &IUIAutomationElement,
    template_name: &str,
) -> Result<IUIAutomationElement, String> {
    if let Ok(element) = find_last_named_control(
        automation,
        template_window,
        template_name,
        UIA_TreeItemControlTypeId.0,
    ) {
        return Ok(element);
    }

    let edits = find_controls_by_type(automation, template_window, UIA_EditControlTypeId.0)?;
    let search = edits
        .into_iter()
        .min_by_key(|element| {
            element
                .CurrentBoundingRectangle()
                .map(|rect| rect.top)
                .unwrap_or(i32::MAX)
        })
        .ok_or_else(|| "未找到模板检索框".to_string())?;
    let value: IUIAutomationValuePattern = search
        .GetCurrentPatternAs(UIA_ValuePatternId)
        .map_err(|_| "模板检索框不支持ValuePattern".to_string())?;
    let search_text = BSTR::from(template_name);
    value
        .SetValue(&search_text)
        .map_err(|error| format!("写入模板检索词失败：{}", error))?;
    search
        .SetFocus()
        .map_err(|error| format!("聚焦模板检索框失败：{}", error))?;
    press_named_key("Enter");
    course_sleep(260);
    find_last_named_control(
        automation,
        template_window,
        template_name,
        UIA_TreeItemControlTypeId.0,
    )
    .map_err(|_| format!("模板列表中未找到“{}”", template_name))
}

pub unsafe fn find_controls_by_type(
    automation: &IUIAutomation,
    scope: &IUIAutomationElement,
    control_type: i32,
) -> Result<Vec<IUIAutomationElement>, String> {
    let type_value = VARIANT::from(control_type);
    let condition = automation
        .CreatePropertyCondition(UIA_ControlTypePropertyId, &type_value)
        .map_err(|error| format!("创建控件类型条件失败：{}", error))?;
    let array = scope
        .FindAll(TreeScope_Descendants, &condition)
        .map_err(|error| format!("枚举控件失败：{}", error))?;
    let mut result = Vec::new();
    for index in 0..array.Length().unwrap_or(0) {
        if let Ok(element) = array.GetElement(index) {
            result.push(element);
        }
    }
    Ok(result)
}

pub unsafe fn set_template_datetime(
    automation: &IUIAutomation,
    template_window: &IUIAutomationElement,
    datetime: &str,
    date: SimpleDate,
    clock: &str,
) -> Result<(), String> {
    let date_control = find_template_datetime_control(automation, template_window)?;
    let exposes_full_datetime = element_readable_values(&date_control)
        .iter()
        .any(|value| parse_datetime_parts(value).is_some());

    if exposes_full_datetime {
        if let Ok(value) =
            date_control.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        {
            let target = BSTR::from(datetime);
            if value.SetValue(&target).is_ok() {
                course_sleep(180);
                if element_datetime_matches(&date_control, datetime) {
                    return Ok(());
                }
            }
        }

        if let Ok(legacy) = date_control
            .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
        {
            let target = wide(datetime);
            if legacy.SetValue(PCWSTR(target.as_ptr())).is_ok() {
                course_sleep(180);
                if element_datetime_matches(&date_control, datetime) {
                    return Ok(());
                }
            }
        }
    }

    date_control
        .SetFocus()
        .map_err(|error| format!("聚焦模板时间失败：{}", error))?;
    course_sleep(120);
    for _ in 0..10 {
        press_named_key("Left");
        course_sleep(35);
    }
    let clock_parts: Vec<&str> = clock.split(':').collect();
    let parts = [
        format!("{:04}", date.year),
        format!("{:02}", date.month),
        format!("{:02}", date.day),
        clock_parts.get(0).copied().unwrap_or("08").to_string(),
        clock_parts.get(1).copied().unwrap_or("00").to_string(),
        clock_parts.get(2).copied().unwrap_or("00").to_string(),
    ];
    for (index, part) in parts.iter().enumerate() {
        type_literal_text(part);
        course_sleep(90);
        if index + 1 < parts.len() {
            press_named_key("Right");
            course_sleep(90);
        }
    }
    course_sleep(180);

    let readable = element_readable_values(&date_control);
    if readable
        .iter()
        .any(|value| parse_datetime_parts(value).is_some())
    {
        if !element_datetime_matches(&date_control, datetime) {
            return Err(format!(
                "时间写入后校验失败，控件当前值：{}",
                readable.join(" / ")
            ));
        }
    } else if readable
        .iter()
        .any(|value| parse_date_parts(value).is_some())
    {
        let expected_date = [date.year, date.month as i32, date.day as i32];
        let date_matches = readable
            .iter()
            .filter_map(|value| parse_date_parts(value))
            .any(|parts| parts == expected_date);
        if !date_matches {
            return Err(format!(
                "日期写入后校验失败，控件当前值：{}",
                readable.join(" / ")
            ));
        }
    }
    Ok(())
}

pub unsafe fn find_template_datetime_control(
    automation: &IUIAutomation,
    template_window: &IUIAutomationElement,
) -> Result<IUIAutomationElement, String> {
    let condition = automation
        .CreateTrueCondition()
        .map_err(|error| format!("创建时间控件查找条件失败：{}", error))?;
    let elements = template_window
        .FindAll(TreeScope_Descendants, &condition)
        .map_err(|error| format!("枚举模板时间控件失败：{}", error))?;
    let mut selected: Option<(i32, i32, IUIAutomationElement)> = None;

    for index in 0..elements.Length().unwrap_or(0) {
        let Ok(element) = elements.GetElement(index) else {
            continue;
        };
        let values = element_readable_values(&element);
        let has_full_datetime = values
            .iter()
            .any(|value| parse_datetime_parts(value).is_some());
        let has_date = values.iter().any(|value| parse_date_parts(value).is_some());
        if !has_full_datetime && !has_date {
            continue;
        }

        let mut score = 0;
        if has_full_datetime {
            score += 30;
        } else {
            score += 15;
        }
        if element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .is_ok()
        {
            score += 20;
        }
        if element
            .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
            .is_ok()
        {
            score += 10;
        }
        if element
            .CurrentIsKeyboardFocusable()
            .map(|value| value.as_bool())
            .unwrap_or(false)
        {
            score += 20;
        }
        if element.CurrentControlType().ok() == Some(UIA_PaneControlTypeId) {
            score += 10;
        }
        let top = element
            .CurrentBoundingRectangle()
            .map(|rect| rect.top)
            .unwrap_or(0);
        let replace = selected
            .as_ref()
            .map(|(current_score, current_top, _)| {
                score > *current_score || (score == *current_score && top > *current_top)
            })
            .unwrap_or(true);
        if replace {
            selected = Some((score, top, element));
        }
    }

    selected
        .map(|(_, _, element)| element)
        .ok_or_else(|| "未找到包含日期的底部时间控件".to_string())
}

pub unsafe fn element_readable_values(element: &IUIAutomationElement) -> Vec<String> {
    let mut values = Vec::new();
    if let Ok(name) = element.CurrentName() {
        let name = name.to_string();
        if !name.trim().is_empty() {
            values.push(name);
        }
    }
    if let Ok(value) = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
    {
        if let Ok(current) = value.CurrentValue() {
            let current = current.to_string();
            if !current.trim().is_empty() && !values.contains(&current) {
                values.push(current);
            }
        }
    }
    if let Ok(legacy) = element.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
        UIA_LegacyIAccessiblePatternId,
    ) {
        if let Ok(current) = legacy.CurrentValue() {
            let current = current.to_string();
            if !current.trim().is_empty() && !values.contains(&current) {
                values.push(current);
            }
        }
    }
    values
}

pub unsafe fn element_datetime_matches(element: &IUIAutomationElement, expected: &str) -> bool {
    let Some(expected_parts) = parse_datetime_parts(expected) else {
        return false;
    };
    element_readable_values(element)
        .iter()
        .filter_map(|value| parse_datetime_parts(value))
        .any(|parts| parts == expected_parts)
}

pub fn parse_datetime_parts(value: &str) -> Option<[i32; 6]> {
    let numbers: Vec<i32> = value
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<i32>().ok())
        .collect();
    for parts in numbers.windows(6) {
        if (2000..=2100).contains(&parts[0])
            && (1..=12).contains(&parts[1])
            && (1..=31).contains(&parts[2])
            && (0..=23).contains(&parts[3])
            && (0..=59).contains(&parts[4])
            && (0..=59).contains(&parts[5])
        {
            return Some([parts[0], parts[1], parts[2], parts[3], parts[4], parts[5]]);
        }
    }
    None
}

pub fn parse_date_parts(value: &str) -> Option<[i32; 3]> {
    let numbers: Vec<i32> = value
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<i32>().ok())
        .collect();
    for parts in numbers.windows(3) {
        if (2000..=2100).contains(&parts[0])
            && (1..=12).contains(&parts[1])
            && (1..=31).contains(&parts[2])
        {
            return Some([parts[0], parts[1], parts[2]]);
        }
    }
    None
}

pub unsafe fn set_superior(
    automation: &IUIAutomation,
    _root: &IUIAutomationElement,
    template_window: &IUIAutomationElement,
    superior: &str,
) -> Result<(), String> {
    log_event(&format!("上级医师“{}”：准备打开选择框", superior));
    invoke_superior_open_button(automation, template_window)?;
    let popup = wait_for_named_control(
        automation,
        template_window,
        "popupContainerControlSample",
        UIA_PaneControlTypeId.0,
        600,
    )?;
    log_event(&format!("上级医师“{}”：选择框已打开", superior));
    let search_edit = find_first_control_by_type(automation, &popup, UIA_EditControlTypeId.0)?;
    move_cursor_to_element(&search_edit);
    search_edit
        .SetFocus()
        .map_err(|error| format!("聚焦上级医师搜索框失败：{}", error))?;
    mouse_left_click();
    press_ctrl_a();
    type_literal_text(superior);
    log_event(&format!("上级医师“{}”：姓名已输入", superior));

    let item = wait_for_superior_name_cell(automation, &popup, superior, 600)?;
    activate_data_item_element(&item)?;
    log_event(&format!("上级医师“{}”：搜索结果已确认", superior));
    course_sleep(80);
    Ok(())
}

pub unsafe fn invoke_superior_open_button(
    automation: &IUIAutomation,
    template_window: &IUIAutomationElement,
) -> Result<(), String> {
    let condition = named_control_condition(automation, "Open", UIA_ButtonControlTypeId.0)?;
    let array = template_window
        .FindAll(TreeScope_Descendants, &condition)
        .map_err(|error| format!("查找下拉按钮失败：{}", error))?;
    let count = array.Length().unwrap_or(0);
    if count <= 0 {
        return Err("未找到下拉按钮Open".to_string());
    }
    let mut selected: Option<(i32, IUIAutomationElement)> = None;
    for index in 0..count {
        if let Ok(element) = array.GetElement(index) {
            let left = element
                .CurrentBoundingRectangle()
                .map(|rect| rect.left)
                .unwrap_or(i32::MAX);
            let should_replace = selected
                .as_ref()
                .map(|(current, _)| left < *current)
                .unwrap_or(true);
            if should_replace {
                selected = Some((left, element));
            }
        }
    }
    let button = selected
        .map(|(_, element)| element)
        .ok_or_else(|| "无法读取下拉按钮".to_string())?;
    let invoke: IUIAutomationInvokePattern = button
        .GetCurrentPatternAs(UIA_InvokePatternId)
        .map_err(|_| "下拉按钮不支持InvokePattern".to_string())?;
    invoke
        .Invoke()
        .map_err(|error| format!("打开下拉列表失败：{}", error))
}

pub unsafe fn wait_for_data_item_value(
    automation: &IUIAutomation,
    popup: &IUIAutomationElement,
    expected: &str,
    timeout_ms: u64,
) -> Result<IUIAutomationElement, String> {
    let mut waited = 0;
    while waited <= timeout_ms {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Err("用户已停止自动化".to_string());
        }
        let items = find_controls_by_type(automation, popup, UIA_DataItemControlTypeId.0)?;
        for item in items {
            let values = element_readable_values(&item);
            if values
                .iter()
                .any(|value| value.trim() == expected || value.contains(expected))
            {
                return Ok(item);
            }
        }
        let interval = scaled_course_delay(80);
        thread::sleep(Duration::from_millis(interval));
        waited += interval;
    }
    Err(format!(
        "输入上级医师“{}”后，结果表中未找到对应姓名",
        expected
    ))
}

pub unsafe fn wait_for_superior_name_cell(
    automation: &IUIAutomation,
    popup: &IUIAutomationElement,
    expected: &str,
    timeout_ms: u64,
) -> Result<IUIAutomationElement, String> {
    let condition = named_control_condition(automation, "名称 行 0", UIA_DataItemControlTypeId.0)?;
    let mut waited = 0;
    while waited <= timeout_ms {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return Err("用户已停止自动化".to_string());
        }
        if let Ok(item) = popup.FindFirst(TreeScope_Descendants, &condition) {
            if element_readable_values(&item)
                .iter()
                .any(|value| value.trim() == expected || value.contains(expected))
            {
                return Ok(item);
            }
        }
        thread::sleep(Duration::from_millis(20));
        waited += 20;
    }
    wait_for_data_item_value(automation, popup, expected, 300)
}

pub unsafe fn activate_data_item_element(item: &IUIAutomationElement) -> Result<(), String> {
    item.SetFocus()
        .map_err(|error| format!("聚焦上级医师结果行失败：{}", error))?;
    if let Ok(legacy) = item.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
        UIA_LegacyIAccessiblePatternId,
    ) {
        let _ = legacy.DoDefaultAction();
    }
    course_sleep(60);
    press_named_key("Enter");
    Ok(())
}

pub fn load_create_courses_config() -> CreateCoursesConfig {
    let mut config = CreateCoursesConfig {
        attending_superior: "裴傲".to_string(),
        chief_superior: "裴傲".to_string(),
    };
    if let Ok(text) = fs::read_to_string(create_courses_config_path()) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "主治上级" => config.attending_superior = value.trim().to_string(),
                    "主任上级" => config.chief_superior = value.trim().to_string(),
                    _ => {}
                }
            }
        }
    }
    config
}


