use super::*;
use std::sync::Arc;
use std::sync::Mutex;

const LAB_SEARCH_WINDOW_CLASS: &str = "ResidentTyperLabSearchWindow";
const STAFF_SEARCH_WINDOW_CLASS: &str = "ResidentTyperStaffSearchWindow";
pub const ID_SEARCH_PANEL: i32 = 427;
const ID_SEARCH_INPUT: i32 = 9300;
const ID_SEARCH_RUN: i32 = 9301;
const ID_SEARCH_CLEAR: i32 = 9302;
const ID_SEARCH_CLOSE: i32 = 9303;
const ID_SEARCH_LIST: i32 = 9304;
const ID_SEARCH_RELOAD: i32 = 9306;

const SEARCH_PANEL_W: i32 = 620;
const RESULT_ROW_H: i32 = 58;
// LB_RESETCONTENT is 0x0184; 0x01A1 is LB_GETITEMHEIGHT.
// LB_SETITEMHEIGHT is 0x01A0; 0x01A8 is LB_INITSTORAGE.
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETITEMHEIGHT: u32 = 0x01A0;
const EN_CHANGE: u16 = 256;
const VK_ESCAPE: Wparam = 0x1B;
const VK_RETURN: Wparam = 0x0D;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_OWNERDRAWFIXED: u32 = 0x0010;
const LBS_HASSTRINGS: u32 = 0x0040;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
const WS_BORDER: u32 = 0x00800000;
const DT_END_ELLIPSIS: u32 = 0x00008000;
const INDEX_FILE: &str = "项目检索索引.csv";
const STAFF_FILE: &str = "人员名单.csv";
const MODE_LAB: i32 = 0;
const MODE_STAFF: i32 = 1;
const SEP: char = '\u{1}';

#[derive(Clone, Debug)]
pub struct StaffEntry {
    pub code: String,
    pub name: String,
    pub department: String,
}

static STAFF_CACHE: Mutex<Option<Arc<Vec<StaffEntry>>>> = Mutex::new(None);

#[derive(Clone, Debug)]
pub struct IndexEntry {
    pub project: String,
    pub code: String,
    pub pinyin: String,
    pub department: String,
    pub template: String,
    pub category1: String,
    pub category2: String,
}

static INDEX_CACHE: Mutex<Option<Arc<Vec<IndexEntry>>>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct SearchUi {
    hwnd: Hwnd,
    input: Hwnd,
    list: Hwnd,
    status: Hwnd,
    hint: Hwnd,
    title: Hwnd,
}

impl SearchUi {
    const fn empty() -> Self {
        SearchUi {
            hwnd: 0,
            input: 0,
            list: 0,
            status: 0,
            hint: 0,
            title: 0,
        }
    }
}

static mut LAB_UI: SearchUi = SearchUi::empty();
static mut STAFF_UI: SearchUi = SearchUi::empty();
static mut SEARCH_CLASSES_READY: bool = false;

unsafe fn ui_for(kind: i32) -> *mut SearchUi {
    if kind == MODE_STAFF {
        std::ptr::addr_of_mut!(STAFF_UI)
    } else {
        std::ptr::addr_of_mut!(LAB_UI)
    }
}

fn trim_bom(value: &str) -> &str {
    value.strip_prefix('\u{feff}').unwrap_or(value)
}

pub fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            if quoted && chars.peek() == Some(&'"') {
                current.push('"');
                chars.next();
            } else {
                quoted = !quoted;
            }
        } else if ch == ',' && !quoted {
            fields.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    fields.push(current.trim().to_string());
    fields
}

fn data_csv_path(file_name: &str) -> PathBuf {
    let configured = editable_text_path(file_name);
    if configured.exists() {
        return configured;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let beside_exe = parent.join(file_name);
            if beside_exe.exists() {
                return beside_exe;
            }
        }
    }
    configured
}

fn index_csv_path() -> PathBuf {
    data_csv_path(INDEX_FILE)
}

fn load_from_disk() -> Result<Vec<IndexEntry>, String> {
    let path = index_csv_path();
    let content = fs::read_to_string(&path)
        .map_err(|error| format!("读取索引失败：{}（{}）", error, path.display()))?;
    let mut entries = Vec::new();
    for (index, line) in trim_bom(&content).lines().enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        let fields = parse_csv_line(line);
        if fields.len() < 8 {
            continue;
        }
        entries.push(IndexEntry {
            project: fields[6].clone(),
            code: fields[5].clone(),
            pinyin: fields[7].clone(),
            department: fields[1].clone(),
            template: fields[3].clone(),
            category1: fields.get(9).cloned().unwrap_or_default(),
            category2: fields.get(10).cloned().unwrap_or_default(),
        });
    }
    if entries.is_empty() {
        return Err(format!("索引文件没有数据：{}", path.display()));
    }
    Ok(entries)
}

pub fn get_entries(force_reload: bool) -> Result<Arc<Vec<IndexEntry>>, String> {
    let mut cache = INDEX_CACHE
        .lock()
        .map_err(|_| "索引缓存访问失败".to_string())?;
    if force_reload || cache.is_none() {
        *cache = Some(Arc::new(load_from_disk()?));
    }
    Ok(cache.as_ref().unwrap().clone())
}

fn load_staff_from_disk() -> Result<Vec<StaffEntry>, String> {
    let path = data_csv_path(STAFF_FILE);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("读取人员名单失败：{}（{}）", error, path.display()))?;
    let mut entries = Vec::new();
    for (index, line) in trim_bom(&raw).lines().enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        let fields = parse_csv_line(line);
        if fields.len() < 6 {
            continue;
        }
        let code = fields[0].clone();
        let name = fields[2].clone();
        let department = fields[5].clone();
        if code.is_empty() && name.is_empty() {
            continue;
        }
        entries.push(StaffEntry {
            code,
            name,
            department,
        });
    }
    if entries.is_empty() {
        return Err(format!("人员名单没有数据：{}", path.display()));
    }
    Ok(entries)
}

pub fn get_staff_entries(force_reload: bool) -> Result<Arc<Vec<StaffEntry>>, String> {
    let mut cache = STAFF_CACHE
        .lock()
        .map_err(|_| "人员名单缓存访问失败".to_string())?;
    if force_reload || cache.is_none() {
        *cache = Some(Arc::new(load_staff_from_disk()?));
    }
    Ok(cache.as_ref().unwrap().clone())
}

pub fn search_staff<'a>(entries: &'a [StaffEntry], query: &str) -> Vec<&'a StaffEntry> {
    let keywords: Vec<String> = query
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect();
    if keywords.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| {
            let haystack = format!("{} {}", entry.code, entry.name).to_lowercase();
            keywords.iter().all(|word| haystack.contains(word))
        })
        .collect()
}

pub fn search_entries<'a>(entries: &'a [IndexEntry], query: &str) -> Vec<&'a IndexEntry> {
    let keywords: Vec<String> = query
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect();
    if keywords.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| {
            let haystack = format!(
                "{} {} {} {} {} {} {}",
                entry.project,
                entry.code,
                entry.pinyin,
                entry.department,
                entry.template,
                entry.category1,
                entry.category2
            )
            .to_lowercase();
            keywords.iter().all(|word| haystack.contains(word))
        })
        .collect()
}

unsafe fn read_edit_text(hwnd: Hwnd) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let length = SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0);
    let mut buffer = vec![0u16; (length as usize).saturating_add(2).max(2)];
    SendMessageW(
        hwnd,
        WM_GETTEXT,
        buffer.len() as Wparam,
        buffer.as_mut_ptr() as Lparam,
    );
    OsString::from_wide(&buffer)
        .to_string_lossy()
        .trim_end_matches('\0')
        .to_string()
}

unsafe fn set_label_text(hwnd: Hwnd, text: &str) {
    if hwnd != 0 {
        SetWindowTextW(hwnd, wide(text).as_ptr());
    }
}

unsafe fn register_search_class_named(
    h_instance: Hinstance,
    class_name: &str,
    proc: extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
) {
    let class_name = wide(class_name);
    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: proc,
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

pub unsafe fn register_search_class(h_instance: Hinstance) {
    if SEARCH_CLASSES_READY {
        return;
    }
    register_search_class_named(h_instance, LAB_SEARCH_WINDOW_CLASS, lab_search_window_proc);
    register_search_class_named(h_instance, STAFF_SEARCH_WINDOW_CLASS, staff_search_window_proc);
    SEARCH_CLASSES_READY = true;
}

pub unsafe fn sync_search_panel_position() {
    if APP.hwnd == 0 {
        return;
    }
    let mut rect = Rect::default();
    if GetWindowRect(APP.hwnd, &mut rect) == 0 {
        return;
    }
    for kind in [MODE_LAB, MODE_STAFF] {
        let ui = &*ui_for(kind);
        if ui.hwnd == 0 {
            continue;
        }
        SetWindowPos(
            ui.hwnd,
            -1,
            (rect.left - SEARCH_PANEL_W).max(0),
            rect.top,
            SEARCH_PANEL_W,
            rect.bottom - rect.top,
            0x0010,
        );
    }
}

pub fn search_panel_visible() -> bool {
    unsafe {
        [MODE_LAB, MODE_STAFF].iter().any(|&kind| {
            let ui = &*ui_for(kind);
            ui.hwnd != 0 && IsWindowVisible(ui.hwnd) != 0
        })
    }
}

pub unsafe fn show_search_panel() {
    show_panel(MODE_LAB);
}

pub unsafe fn show_staff_search_panel() {
    show_panel(MODE_STAFF);
}

unsafe fn show_panel(kind: i32) {
    if DOCK_HANDLE_HWND != 0 && IsWindowVisible(DOCK_HANDLE_HWND) != 0 {
        restore_main_from_dock_handle();
    }
    let h_instance = GetModuleHandleW(null());
    register_search_class(h_instance);
    let other = if kind == MODE_LAB { MODE_STAFF } else { MODE_LAB };
    hide_panel(other);

    let ui = &mut *ui_for(kind);
    let caption = if kind == MODE_STAFF { "人员查询" } else { "项目检索" };
    if ui.hwnd == 0 {
        let class_name = if kind == MODE_STAFF {
            STAFF_SEARCH_WINDOW_CLASS
        } else {
            LAB_SEARCH_WINDOW_CLASS
        };
        ui.hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            wide(class_name).as_ptr(),
            wide(caption).as_ptr(),
            WS_OVERLAPPEDWINDOW & !0x00010000,
            0,
            0,
            SEARCH_PANEL_W,
            600,
            APP.hwnd,
            0,
            h_instance,
            null_mut(),
        );
    }
    if ui.input != 0 {
        SetWindowTextW(ui.input, wide("").as_ptr());
    }
    if ui.list != 0 {
        SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
    }
    set_panel_status(kind);
    DOCK_SUSPEND_UNTIL_MS.store(u64::MAX, Ordering::SeqCst);
    DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
    DOCK_VISIBLE.store(true, Ordering::SeqCst);
    DOCK_TARGET_VISIBLE.store(true, Ordering::SeqCst);
    animate_dock_step(true);
    sync_search_panel_position();
    ShowWindow(ui.hwnd, SW_SHOW);
    SetForegroundWindow(ui.hwnd);
    if ui.input != 0 {
        SetFocus(ui.input);
    }
}

unsafe fn set_panel_status(kind: i32) {
    let ui = &*ui_for(kind);
    set_label_text(
        ui.status,
        if kind == MODE_STAFF {
            "输入姓名或工号，空格分隔多个条件。"
        } else {
            "输入项目名称关键字，空格分隔多个条件。"
        },
    );
}

pub unsafe fn refresh_search_theme() {
    for kind in [MODE_LAB, MODE_STAFF] {
        let ui = &*ui_for(kind);
        if ui.hwnd != 0 {
            InvalidateRect(ui.hwnd, null(), 1);
            ui::redraw_tree(ui.hwnd);
        }
    }
}

unsafe fn hide_panel(kind: i32) {
    let ui = &*ui_for(kind);
    if ui.hwnd != 0 {
        ShowWindow(ui.hwnd, SW_HIDE);
    }
}

pub unsafe fn hide_search_panel() {
    let was_visible = search_panel_visible();
    hide_panel(MODE_LAB);
    hide_panel(MODE_STAFF);
    DOCK_SUSPEND_UNTIL_MS.store(0, Ordering::SeqCst);
    if was_visible && APP.hwnd != 0 {
        SetForegroundWindow(APP.hwnd);
    }
}

unsafe fn run_search(kind: i32, force_reload: bool) {
    let ui = &mut *ui_for(kind);
    if ui.list == 0 {
        return;
    }
    SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
    let query = read_edit_text(ui.input);
    if query.trim().is_empty() {
        set_panel_status(kind);
        InvalidateRect(ui.list, null(), 1);
        return;
    }
    if kind == MODE_STAFF {
        let entries = match get_staff_entries(force_reload) {
            Ok(entries) => entries,
            Err(error) => {
                set_label_text(ui.status, &error);
                return;
            }
        };
        let matches = search_staff(&entries, &query);
        if matches.is_empty() {
            set_label_text(ui.status, "未找到对应人员，试试姓名或工号。");
            return;
        }
        for entry in &matches {
            let line = format!(
                "{}{}{}{}{}",
                entry.name, SEP, entry.code, SEP, entry.department
            );
            SendMessageW(ui.list, LB_ADDSTRING, 0, wide(&line).as_ptr() as Lparam);
        }
        SendMessageW(ui.list, LB_SETCURSEL, 0, 0);
        set_label_text(
            ui.status,
            &format!("共 {} 人 · 关键字：{}", matches.len(), query.trim()),
        );
    } else {
        let entries = match get_entries(force_reload) {
            Ok(entries) => entries,
            Err(error) => {
                set_label_text(ui.status, &error);
                return;
            }
        };
        let matches = search_entries(&entries, &query);
        if matches.is_empty() {
            set_label_text(ui.status, "未找到匹配项目，试试减少关键字。");
            return;
        }
        for entry in &matches {
            let line = format!(
                "{}{}{}{}{}{}{}",
                entry.project, SEP, entry.code, SEP, entry.department, SEP, entry.template
            );
            SendMessageW(ui.list, LB_ADDSTRING, 0, wide(&line).as_ptr() as Lparam);
        }
        SendMessageW(ui.list, LB_SETCURSEL, 0, 0);
        set_label_text(
            ui.status,
            &format!("共 {} 条结果 · 关键字：{}", matches.len(), query.trim()),
        );
    }
    InvalidateRect(ui.list, null(), 1);
    UpdateWindow(ui.list);
}

unsafe fn draw_result_item(kind: i32, item: &DrawItemStruct) {
    let hdc = item.hdc;
    let rect = item.rc_item;
    let selected = (item.item_state & ODS_SELECTED) != 0;
    let brush = CreateSolidBrush(if selected {
        theme_control_color()
    } else {
        theme_bg_color()
    });
    FillRect(hdc, &rect, brush);
    DeleteObject(brush);
    SetBkMode(hdc, 1);

    let mut buffer = [0u16; 1024];
    SendMessageW(
        item.hwnd_item,
        LB_GETTEXT,
        item.item_id as Wparam,
        buffer.as_mut_ptr() as Lparam,
    );
    let text = OsString::from_wide(&buffer)
        .to_string_lossy()
        .trim_end_matches('\0')
        .to_string();
    let parts: Vec<&str> = text.split(SEP).collect();
    let head = parts.first().copied().unwrap_or("");
    let code = parts.get(1).copied().unwrap_or("");
    let department = parts.get(2).copied().unwrap_or("");
    let template = parts.get(3).copied().unwrap_or("");

    SetTextColor(hdc, theme_text_color());
    let (primary, secondary) = if kind == MODE_STAFF {
        (
            format!("工号：{}    姓名：{}", code, head),
            format!("科室：{}", department),
        )
    } else {
        let primary = if code.is_empty() {
            head.to_string()
        } else {
            format!("{}  [{}]", head, code)
        };
        (primary, format!("检验室：{}    模板：{}", department, template))
    };
    let mut first_rect = Rect {
        left: rect.left + 12,
        top: rect.top + 5,
        right: rect.right - 10,
        bottom: rect.top + 27,
    };
    DrawTextW(
        hdc,
        wide(&primary).as_ptr(),
        -1,
        &mut first_rect,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    SetTextColor(hdc, theme_secondary_text_color());
    let mut second_rect = Rect {
        left: rect.left + 12,
        top: rect.top + 29,
        right: rect.right - 10,
        bottom: rect.top + 51,
    };
    DrawTextW(
        hdc,
        wide(&secondary).as_ptr(),
        -1,
        &mut second_rect,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

unsafe fn search_panel_proc(
    kind: i32,
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    let ui = &mut *ui_for(kind);
    match msg {
        WM_CREATE => {
            ui.input = edit_box(hwnd, ID_SEARCH_INPUT, 16, 56, 446, 34);
            apply_font(ui.input, MAIN_FONT);
            button(hwnd, ID_SEARCH_RUN, "检索", 472, 56, 58, 34);
            button(hwnd, ID_SEARCH_CLEAR, "清空", 536, 56, 68, 34);
            button(hwnd, ID_SEARCH_RELOAD, "重载", 16, 100, 58, 26);
            button(hwnd, ID_SEARCH_CLOSE, "收起", 536, 100, 68, 26);
            ui.status = note_label(hwnd, "", 84, 104, 442, 22);
            ui.list = CreateWindowExW(
                0,
                wide("LISTBOX").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_BORDER
                    | LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT,
                16,
                134,
                578,
                400,
                hwnd,
                ID_SEARCH_LIST as Hmenu,
                0,
                null_mut(),
            );
            SendMessageW(ui.list, LB_SETITEMHEIGHT, 0, RESULT_ROW_H as Lparam);
            apply_font(ui.list, NOTE_FONT);
            let caption = if kind == MODE_STAFF { "人员查询" } else { "项目检索" };
            ui.title = label(hwnd, caption, 16, 14, 160, 28, true);
            apply_font(ui.title, TITLE_FONT);
            ui.hint = note_label(
                hwnd,
                if kind == MODE_STAFF {
                    "输入姓名或工号检索全院人员"
                } else {
                    "按项目名称 / 拼音 / 代码 / 检验室 / 模板匹配"
                },
                16,
                40,
                578,
                14,
            );
            set_panel_status(kind);
            0
        }
        WM_COMMAND => {
            let id = loword(w_param as u32) as i32;
            let code = hiword(w_param as u32);
            match id {
                ID_SEARCH_CLOSE => hide_panel(kind),
                ID_SEARCH_RUN => run_search(kind, false),
                ID_SEARCH_CLEAR => {
                    SetWindowTextW(ui.input, wide("").as_ptr());
                    run_search(kind, false);
                    SetFocus(ui.input);
                }
                ID_SEARCH_RELOAD => {
                    run_search(kind, true);
                    set_label_text(
                        ui.status,
                        if kind == MODE_STAFF {
                            "人员名单已重新载入。"
                        } else {
                            "索引已重新载入。"
                        },
                    );
                }
                ID_SEARCH_INPUT if code == EN_CHANGE => run_search(kind, false),
                _ => {}
            }
            0
        }
        WM_KEYDOWN => {
            if w_param == VK_ESCAPE {
                hide_panel(kind);
                return 0;
            }
            if w_param == VK_RETURN {
                run_search(kind, false);
                return 0;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_DRAWITEM => {
            let draw = l_param as *const DrawItemStruct;
            if !draw.is_null() && (*draw).ctl_id as i32 == ID_SEARCH_LIST {
                draw_result_item(kind, &*draw);
                return 1;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            apply_control_theme_to_dc(w_param as Hdc);
            theme_control_brush() as Lresult
        }
        WM_CTLCOLORSTATIC => {
            apply_static_theme_to_dc(w_param as Hdc, l_param as Hwnd);
            theme_brush() as Lresult
        }
        WM_CTLCOLORBTN | WM_CTLCOLORMSGBOX => {
            apply_theme_to_dc(w_param as Hdc);
            theme_brush() as Lresult
        }
        WM_ERASEBKGND => {
            let mut rect = Rect::default();
            GetClientRect(hwnd, &mut rect);
            FillRect(w_param as Hdc, &rect, theme_brush());
            1
        }
        WM_SIZE => {
            let height = hiword(l_param as u32) as i32;
            if ui.list != 0 && height > 160 {
                MoveWindow(ui.list, 16, 134, 578, height - 150, 1);
            }
            0
        }
        WM_CLOSE => {
            hide_panel(kind);
            0
        }
        WM_DESTROY => {
            ui.hwnd = 0;
            ui.input = 0;
            ui.list = 0;
            ui.status = 0;
            ui.hint = 0;
            ui.title = 0;
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

extern "system" fn lab_search_window_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe { search_panel_proc(MODE_LAB, hwnd, msg, w_param, l_param) }
}

extern "system" fn staff_search_window_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe { search_panel_proc(MODE_STAFF, hwnd, msg, w_param, l_param) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<IndexEntry> {
        vec![
            IndexEntry {
                project: "肌钙蛋白I测定".into(),
                code: "305024".into(),
                pinyin: "QXJGDBIC".into(),
                department: "CCU".into(),
                template: "心梗三项".into(),
                category1: "CCU".into(),
                category2: "心梗三项".into(),
            },
            IndexEntry {
                project: "乳酸(LA)测定(CCU)".into(),
                code: "CEGA800005".into(),
                pinyin: "RSLACDCC".into(),
                department: "CCU".into(),
                template: "CCU血气分析".into(),
                category1: "CCU".into(),
                category2: "CCU血气分析".into(),
            },
            IndexEntry {
                project: "B型钠酸肽(BNP)".into(),
                code: "W307020060".into(),
                pinyin: "BXNSTBNP".into(),
                department: "急诊".into(),
                template: "B型钠酸肽(BNP)".into(),
                category1: "急诊".into(),
                category2: "B型钠酸肽(BNP)".into(),
            },
        ]
    }

    #[test]
    fn multiple_keywords_use_and_logic() {
        let entries = sample();
        let found = search_entries(&entries, "CCU 乳酸");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].project, "乳酸(LA)测定(CCU)");
    }

    #[test]
    fn pinyin_and_project_code_are_searchable() {
        let entries = sample();
        assert_eq!(search_entries(&entries, "QXJGDBIC").len(), 1);
        assert_eq!(search_entries(&entries, "305024").len(), 1);
    }

    #[test]
    fn no_match_and_empty_query_return_nothing() {
        let entries = sample();
        assert!(search_entries(&entries, "不存在的").is_empty());
        assert!(search_entries(&entries, "CCU 不存在").is_empty());
        assert!(search_entries(&entries, "   ").is_empty());
    }

    #[test]
    fn one_keyword_can_return_multiple_entries() {
        let entries = sample();
        assert_eq!(search_entries(&entries, "CCU").len(), 2);
    }

    #[test]
    fn csv_parser_handles_quoted_commas() {
        let fields = parse_csv_line("检验,CCU,\"模板,名称\",123,代码,项目,拼音");
        assert_eq!(fields[2], "模板,名称");
        assert_eq!(fields.len(), 7);
    }

    #[test]
    fn listbox_message_constants_are_correct() {
        // These two were historically swapped with LB_GETITEMHEIGHT / LB_INITSTORAGE,
        // which broke result clearing and row height at the same time.
        assert_eq!(LB_RESETCONTENT, 0x0184);
        assert_eq!(LB_SETITEMHEIGHT, 0x01A0);
        assert!(RESULT_ROW_H >= 56);
    }

    #[test]
    fn trim_bom_removes_only_leading_bom() {
        assert_eq!(trim_bom("\u{feff}工号,姓名"), "工号,姓名");
        assert_eq!(trim_bom("工号,姓名"), "工号,姓名");
        assert_eq!(trim_bom("姓名\u{feff}"), "姓名\u{feff}");
    }

    fn staff_sample() -> Vec<StaffEntry> {
        vec![
            StaffEntry {
                code: "Y00006".into(),
                name: "姜文".into(),
                department: "北楼急诊室".into(),
            },
            StaffEntry {
                code: "Y00023".into(),
                name: "王家惠".into(),
                department: "北楼".into(),
            },
            StaffEntry {
                code: "Y02482".into(),
                name: "吴国举".into(),
                department: "普通外科".into(),
            },
        ]
    }

    #[test]
    fn staff_search_matches_name_or_code() {
        let staff = staff_sample();
        let by_name = search_staff(&staff, "姜文");
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].code, "Y00006");
        let by_code = search_staff(&staff, "y00023");
        assert_eq!(by_code.len(), 1);
        assert_eq!(by_code[0].name, "王家惠");
    }

    #[test]
    fn staff_search_uses_and_logic() {
        let staff = staff_sample();
        assert_eq!(search_staff(&staff, "Y00006 姜文").len(), 1);
        assert!(search_staff(&staff, "Y00006 王家惠").is_empty());
        assert!(search_staff(&staff, "   ").is_empty());
    }
}
