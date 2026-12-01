use super::*;
use std::sync::Arc;
use std::sync::Mutex;

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hwnd: Hwnd,
        proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam, usize, usize) -> Lresult>,
        id: usize,
        data: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: Hwnd, msg: u32, w: Wparam, l: Lparam) -> Lresult;
}

#[link(name = "kernel32")]
extern "system" {
    fn CompareStringW(
        locale: u32,
        flags: u32,
        string1: *const u16,
        count1: i32,
        string2: *const u16,
        count2: i32,
    ) -> i32;
}

const LOCALE_USER_DEFAULT: u32 = 0x0400;
const LAB_SEARCH_WINDOW_CLASS: &str = "ResidentTyperLabSearchWindow";
const STAFF_SEARCH_WINDOW_CLASS: &str = "ResidentTyperStaffSearchWindow";
const PHONE_SEARCH_WINDOW_CLASS: &str = "ResidentTyperPhoneSearchWindow";
pub const ID_SEARCH_PANEL: i32 = 427;
const ID_SEARCH_INPUT: i32 = 9300;
pub const ID_SEARCH_RUN: i32 = 9301;
pub const ID_SEARCH_CLEAR: i32 = 9302;
pub const ID_SEARCH_CLOSE: i32 = 9303;
const ID_SEARCH_LIST: i32 = 9304;
pub const ID_SEARCH_RELOAD: i32 = 9306;
const ID_SEARCH_DEBOUNCE: i32 = 9307;
const SEARCH_DEBOUNCE_MS: u32 = 140;

const SEARCH_PANEL_W: i32 = 620;
const RESULT_ROW_H: i32 = 58;
// LB_RESETCONTENT is 0x0184; 0x01A1 is LB_GETITEMHEIGHT.
// LB_SETITEMHEIGHT is 0x01A0; 0x01A8 is LB_INITSTORAGE.
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETITEMHEIGHT: u32 = 0x01A0;
const LB_INITSTORAGE: u32 = 0x01A8;
const WM_SETREDRAW: u32 = 0x000B;
const WM_NCHITTEST: u32 = 0x0084;
const HTCAPTION: Lresult = 2;
const CS_DROPSHADOW: u32 = 0x00020000;
const NULL_BRUSH: i32 = 5;
const PANEL_RADIUS: i32 = 20;
const EN_CHANGE: u16 = 256;
const VK_ESCAPE: Wparam = 0x1B;
const VK_RETURN: Wparam = 0x0D;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_OWNERDRAWFIXED: u32 = 0x0010;
const LBS_HASSTRINGS: u32 = 0x0040;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
const DT_END_ELLIPSIS: u32 = 0x00008000;
const INDEX_FILE: &str = "项目检索索引.csv";
const STAFF_FILE: &str = "人员名单.csv";
const PHONE_FILE: &str = "院内电话.csv";
// Raw data is compiled into the exe. External CSV files only override it when
// present, so the first search never pays for disk I/O or CSV parsing.
const BUILTIN_INDEX_CSV: &str = include_str!("../可修改文本/项目检索索引.csv");
const BUILTIN_STAFF_CSV: &str = include_str!("../可修改文本/人员名单.csv");
const BUILTIN_PHONE_CSV: &str = include_str!("../可修改文本/院内电话.csv");
const MAX_RESULTS: usize = 500;
const MODE_LAB: i32 = 0;
const MODE_STAFF: i32 = 1;
const MODE_PHONE: i32 = 2;
const SEP: char = '\u{1}';

#[derive(Clone, Debug)]
pub struct StaffEntry {
    pub code: String,
    pub name: String,
    pub department: String,
    pub search_key: String,
    pub sort_key: String,
}

impl StaffEntry {
    fn new(code: String, name: String, department: String) -> Self {
        let search_key = format!("{} {}", code, name).to_lowercase();
        let sort_key = name.to_lowercase();
        StaffEntry {
            code,
            name,
            department,
            search_key,
            sort_key,
        }
    }
}

static STAFF_CACHE: Mutex<Option<Arc<Vec<StaffEntry>>>> = Mutex::new(None);

#[derive(Clone, Debug)]
pub struct PhoneEntry {
    pub category: String,
    pub name: String,
    pub phone: String,
    pub search_key: String,
}

impl PhoneEntry {
    fn new(category: String, name: String, phone: String) -> Self {
        let search_key = format!("{} {} {}", name, phone, category).to_lowercase();
        PhoneEntry {
            category,
            name,
            phone,
            search_key,
        }
    }
}

static PHONE_CACHE: Mutex<Option<Arc<Vec<PhoneEntry>>>> = Mutex::new(None);

#[derive(Clone, Debug)]
pub struct IndexEntry {
    pub project: String,
    pub code: String,
    pub pinyin: String,
    pub department: String,
    pub template: String,
    pub category1: String,
    pub category2: String,
    pub search_key: String,
    pub sort_key: String,
}

impl IndexEntry {
    fn new(
        project: String,
        code: String,
        pinyin: String,
        department: String,
        template: String,
        category1: String,
        category2: String,
    ) -> Self {
        let search_key = format!(
            "{} {} {} {} {} {} {}",
            project, code, pinyin, department, template, category1, category2
        )
        .to_lowercase();
        let sort_key = format!("{} {}", pinyin, project).to_lowercase();
        IndexEntry {
            project,
            code,
            pinyin,
            department,
            template,
            category1,
            category2,
            search_key,
            sort_key,
        }
    }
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
static mut PHONE_UI: SearchUi = SearchUi::empty();
static mut SEARCH_CLASSES_READY: bool = false;

unsafe fn ui_for(kind: i32) -> *mut SearchUi {
    match kind {
        MODE_STAFF => std::ptr::addr_of_mut!(STAFF_UI),
        MODE_PHONE => std::ptr::addr_of_mut!(PHONE_UI),
        _ => std::ptr::addr_of_mut!(LAB_UI),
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

fn parse_index_csv(content: &str) -> Vec<IndexEntry> {
    let mut entries = Vec::new();
    for (index, line) in trim_bom(content).lines().enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        let fields = parse_csv_line(line);
        if fields.len() < 8 {
            continue;
        }
        entries.push(IndexEntry::new(
            fields[6].clone(),
            fields[5].clone(),
            fields[7].clone(),
            fields[1].clone(),
            fields[3].clone(),
            fields.get(9).cloned().unwrap_or_default(),
            fields.get(10).cloned().unwrap_or_default(),
        ));
    }
    entries
}

fn load_index(force_reload: bool) -> Result<Vec<IndexEntry>, String> {
    if force_reload {
        let path = index_csv_path();
        let content = fs::read_to_string(&path)
            .map_err(|error| format!("读取索引失败：{}（{}）", error, path.display()))?;
        let entries = parse_index_csv(&content);
        if entries.is_empty() {
            return Err(format!("索引文件没有数据：{}", path.display()));
        }
        return Ok(entries);
    }
    Ok(parse_index_csv(BUILTIN_INDEX_CSV))
}

pub fn get_entries(force_reload: bool) -> Result<Arc<Vec<IndexEntry>>, String> {
    let mut cache = INDEX_CACHE
        .lock()
        .map_err(|_| "索引缓存访问失败".to_string())?;
    if force_reload || cache.is_none() {
        *cache = Some(Arc::new(load_index(force_reload)?));
    }
    Ok(cache.as_ref().unwrap().clone())
}

fn parse_staff_csv(content: &str) -> Vec<StaffEntry> {
    let mut entries = Vec::new();
    for (index, line) in trim_bom(content).lines().enumerate() {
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
        let pinyin = fields.get(10).cloned().unwrap_or_default();
        let mut entry = StaffEntry::new(code, name, department);
        if !pinyin.trim().is_empty() {
            entry.sort_key = pinyin.to_lowercase();
        }
        entries.push(entry);
    }
    entries
}

fn load_staff(force_reload: bool) -> Result<Vec<StaffEntry>, String> {
    if force_reload {
        let path = data_csv_path(STAFF_FILE);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("读取人员名单失败：{}（{}）", error, path.display()))?;
        let entries = parse_staff_csv(&raw);
        if entries.is_empty() {
            return Err(format!("人员名单没有数据：{}", path.display()));
        }
        return Ok(entries);
    }
    Ok(parse_staff_csv(BUILTIN_STAFF_CSV))
}

pub fn get_staff_entries(force_reload: bool) -> Result<Arc<Vec<StaffEntry>>, String> {
    let mut cache = STAFF_CACHE
        .lock()
        .map_err(|_| "人员名单缓存访问失败".to_string())?;
    if force_reload || cache.is_none() {
        *cache = Some(Arc::new(load_staff(force_reload)?));
    }
    Ok(cache.as_ref().unwrap().clone())
}

fn parse_phone_csv(content: &str) -> Vec<PhoneEntry> {
    let mut entries: Vec<PhoneEntry> = Vec::new();
    for (index, line) in trim_bom(content).lines().enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        let fields = parse_csv_line(line);
        if fields.len() < 3 {
            continue;
        }
        let category = fields[0].clone();
        let name = fields[1].clone();
        let phone = fields[2].clone();
        if name.is_empty() || phone.is_empty() {
            continue;
        }
        if entries
            .iter()
            .any(|entry| entry.name == name && entry.phone == phone)
        {
            continue;
        }
        entries.push(PhoneEntry::new(category, name, phone));
    }
    entries
}

fn load_phone(force_reload: bool) -> Result<Vec<PhoneEntry>, String> {
    if force_reload {
        let path = data_csv_path(PHONE_FILE);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("读取院内电话失败：{}（{}）", error, path.display()))?;
        let entries = parse_phone_csv(&raw);
        if entries.is_empty() {
            return Err(format!("院内电话没有数据：{}", path.display()));
        }
        return Ok(entries);
    }
    Ok(parse_phone_csv(BUILTIN_PHONE_CSV))
}

pub fn get_phone_entries(force_reload: bool) -> Result<Arc<Vec<PhoneEntry>>, String> {
    let mut cache = PHONE_CACHE
        .lock()
        .map_err(|_| "院内电话缓存访问失败".to_string())?;
    if force_reload || cache.is_none() {
        *cache = Some(Arc::new(load_phone(force_reload)?));
    }
    Ok(cache.as_ref().unwrap().clone())
}

fn keywords(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|word| word.to_lowercase())
        .collect()
}

pub fn search_staff<'a>(entries: &'a [StaffEntry], query: &str) -> Vec<&'a StaffEntry> {
    let keywords = keywords(query);
    if keywords.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| keywords.iter().all(|word| entry.search_key.contains(word)))
        .collect()
}

pub fn search_phone<'a>(entries: &'a [PhoneEntry], query: &str) -> Vec<&'a PhoneEntry> {
    let keywords = keywords(query);
    if keywords.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| keywords.iter().all(|word| entry.search_key.contains(word)))
        .collect()
}

pub fn search_entries<'a>(entries: &'a [IndexEntry], query: &str) -> Vec<&'a IndexEntry> {
    let keywords = keywords(query);
    if keywords.is_empty() {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|entry| keywords.iter().all(|word| entry.search_key.contains(word)))
        .collect()
}

fn compare_text(a: &str, b: &str) -> std::cmp::Ordering {
    let wide_a = wide(a);
    let wide_b = wide(b);
    let result = unsafe {
        CompareStringW(
            LOCALE_USER_DEFAULT,
            0,
            wide_a.as_ptr(),
            -1,
            wide_b.as_ptr(),
            -1,
        )
    };
    match result {
        1 => std::cmp::Ordering::Less,
        3 => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    }
}

fn sort_staff_matches(matches: &mut Vec<&StaffEntry>) {
    matches.sort_by(|a, b| {
        a.sort_key
            .cmp(&b.sort_key)
            .then_with(|| compare_text(&a.name, &b.name))
            .then_with(|| a.code.cmp(&b.code))
    });
}

fn sort_index_matches(matches: &mut Vec<&IndexEntry>) {
    matches.sort_by(|a, b| {
        a.sort_key
            .cmp(&b.sort_key)
            .then_with(|| compare_text(&a.project, &b.project))
    });
}

fn sort_phone_matches(matches: &mut Vec<&PhoneEntry>) {
    matches.sort_by(|a, b| {
        compare_text(&a.name, &b.name).then_with(|| compare_text(&a.category, &b.category))
    });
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
        style: CS_DROPSHADOW,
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
    register_search_class_named(h_instance, PHONE_SEARCH_WINDOW_CLASS, phone_search_window_proc);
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
    for kind in [MODE_LAB, MODE_STAFF, MODE_PHONE] {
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
        [MODE_LAB, MODE_STAFF, MODE_PHONE].iter().any(|&kind| {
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

pub unsafe fn show_phone_search_panel() {
    show_panel(MODE_PHONE);
}

pub unsafe fn toggle_lab_search_panel() {
    toggle_panel(MODE_LAB);
}

pub unsafe fn toggle_staff_search_panel() {
    toggle_panel(MODE_STAFF);
}

pub unsafe fn toggle_phone_search_panel() {
    toggle_panel(MODE_PHONE);
}

unsafe fn entry_id_for(kind: i32) -> i32 {
    match kind {
        MODE_STAFF => ID_ACCOUNT_QUERY,
        MODE_PHONE => ID_PHONE_QUERY,
        _ => ID_SEARCH_PANEL,
    }
}

unsafe fn toggle_panel(kind: i32) {
    let ui = &*ui_for(kind);
    if ui.hwnd != 0 && IsWindowVisible(ui.hwnd) != 0 {
        hide_panel_and_restore_dock(kind);
    } else {
        show_panel(kind);
    }
}

unsafe fn show_panel(kind: i32) {
    if DOCK_HANDLE_HWND != 0 && IsWindowVisible(DOCK_HANDLE_HWND) != 0 {
        restore_main_from_dock_handle();
    }
    let h_instance = GetModuleHandleW(null());
    register_search_class(h_instance);
    for other in [MODE_LAB, MODE_STAFF, MODE_PHONE] {
        if other != kind {
            hide_panel(other);
        }
    }

    let ui = &mut *ui_for(kind);
    let caption = match kind {
        MODE_STAFF => "人员查询",
        MODE_PHONE => "院内电话",
        _ => "项目检索",
    };
    if ui.hwnd == 0 {
        let class_name = match kind {
            MODE_STAFF => STAFF_SEARCH_WINDOW_CLASS,
            MODE_PHONE => PHONE_SEARCH_WINDOW_CLASS,
            _ => LAB_SEARCH_WINDOW_CLASS,
        };
        ui.hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            wide(class_name).as_ptr(),
            wide(caption).as_ptr(),
            WS_POPUP,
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
    KillTimer(ui.hwnd, ID_SEARCH_DEBOUNCE as usize);
    // Empty query intentionally shows the full sorted directory.
    run_search(kind, false);
    set_toggle_active(entry_id_for(kind), true);
}

unsafe fn set_panel_status(kind: i32) {
    let ui = &*ui_for(kind);
    let _ = kind;
    set_label_text(ui.status, "输入即查 · 回车搜索");
}

pub unsafe fn refresh_search_theme() {
    for kind in [MODE_LAB, MODE_STAFF, MODE_PHONE] {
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
    set_toggle_active(entry_id_for(kind), false);
}

unsafe fn hide_panel_and_restore_dock(kind: i32) {
    hide_panel(kind);
    // Only resume auto-hide when no query panel is left open.
    if !search_panel_visible() {
        DOCK_SUSPEND_UNTIL_MS.store(0, Ordering::SeqCst);
        DOCK_HIDE_DEADLINE_MS.store(0, Ordering::SeqCst);
        update_dock_state();
    }
}

pub unsafe fn hide_search_panel() {
    let was_visible = search_panel_visible();
    hide_panel(MODE_LAB);
    hide_panel(MODE_STAFF);
    hide_panel(MODE_PHONE);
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
    let query = read_edit_text(ui.input);
    let show_all = query.trim().is_empty();
    let query = query.trim().to_string();

    // Build all rows before touching the list control; keep the list frozen
    // while clearing and refilling so hundreds of rows do not repaint one by one.
    let mut lines: Vec<String> = Vec::new();
    let summary: String;
    if kind == MODE_STAFF {
        let entries = match get_staff_entries(force_reload) {
            Ok(entries) => entries,
            Err(error) => {
                set_label_text(ui.status, &error);
                return;
            }
        };
        let mut matches: Vec<&StaffEntry> = if show_all {
            entries.iter().collect()
        } else {
            search_staff(&entries, &query)
        };
        sort_staff_matches(&mut matches);
        if matches.is_empty() {
            SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
            set_label_text(ui.status, "未找到人员");
            return;
        }
        for entry in matches.iter().take(MAX_RESULTS) {
            lines.push(format!(
                "{}{}{}{}{}",
                entry.name, SEP, entry.code, SEP, entry.department
            ));
        }
        summary = if matches.len() > MAX_RESULTS {
            format!("共 {} 人 · 显示前 {} 人", matches.len(), MAX_RESULTS)
        } else {
            format!("共 {} 人", matches.len())
        };
    } else if kind == MODE_PHONE {
        let entries = match get_phone_entries(force_reload) {
            Ok(entries) => entries,
            Err(error) => {
                set_label_text(ui.status, &error);
                return;
            }
        };
        let mut matches: Vec<&PhoneEntry> = if show_all {
            entries.iter().collect()
        } else {
            search_phone(&entries, &query)
        };
        sort_phone_matches(&mut matches);
        if matches.is_empty() {
            SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
            set_label_text(ui.status, "未找到电话");
            return;
        }
        for entry in matches.iter().take(MAX_RESULTS) {
            lines.push(format!(
                "{}{}{}{}{}",
                entry.name, SEP, entry.phone, SEP, entry.category
            ));
        }
        summary = if matches.len() > MAX_RESULTS {
            format!("共 {} 条 · 显示前 {} 条", matches.len(), MAX_RESULTS)
        } else {
            format!("共 {} 条", matches.len())
        };
    } else {
        let entries = match get_entries(force_reload) {
            Ok(entries) => entries,
            Err(error) => {
                set_label_text(ui.status, &error);
                return;
            }
        };
        let mut matches: Vec<&IndexEntry> = if show_all {
            entries.iter().collect()
        } else {
            search_entries(&entries, &query)
        };
        sort_index_matches(&mut matches);
        if matches.is_empty() {
            SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
            set_label_text(ui.status, "未找到项目");
            return;
        }
        for entry in matches.iter().take(MAX_RESULTS) {
            lines.push(format!(
                "{}{}{}{}{}{}{}",
                entry.project, SEP, entry.code, SEP, entry.department, SEP, entry.template
            ));
        }
        summary = if matches.len() > MAX_RESULTS {
            format!("共 {} 条 · 显示前 {} 条", matches.len(), MAX_RESULTS)
        } else {
            format!("共 {} 条", matches.len())
        };
    }

    SendMessageW(ui.list, WM_SETREDRAW, 0, 0);
    SendMessageW(ui.list, LB_RESETCONTENT, 0, 0);
    SendMessageW(
        ui.list,
        LB_INITSTORAGE,
        lines.len() as Wparam,
        (lines.len() * 96) as Lparam,
    );
    for line in &lines {
        SendMessageW(ui.list, LB_ADDSTRING, 0, wide(line).as_ptr() as Lparam);
    }
    SendMessageW(ui.list, LB_SETCURSEL, 0, 0);
    SendMessageW(ui.list, WM_SETREDRAW, 1, 0);
    set_label_text(ui.status, &summary);
    InvalidateRect(ui.list, null(), 1);
    UpdateWindow(ui.list);
}

unsafe fn draw_result_item(kind: i32, item: &DrawItemStruct) {
    let hdc = item.hdc;
    let rect = item.rc_item;
    let selected = (item.item_state & ODS_SELECTED) != 0;
    let dark = DARK_THEME.load(Ordering::SeqCst);

    let panel_brush = CreateSolidBrush(theme_bg_color());
    FillRect(hdc, &rect, panel_brush);
    DeleteObject(panel_brush);

    // macOS-like result card: soft rounded surface, no hard dividers or bars.
    let card = Rect {
        left: rect.left + 8,
        top: rect.top + 3,
        right: rect.right - 8,
        bottom: rect.bottom - 3,
    };
    let row_color = if selected {
        theme_control_color()
    } else if item.item_id % 2 == 0 {
        ui::surface()
    } else if dark {
        rgb(34, 38, 43)
    } else {
        rgb(244, 247, 250)
    };
    let brush = CreateSolidBrush(row_color);
    let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));
    let old_brush = SelectObject(hdc, brush);
    RoundRect(hdc, card.left, card.top, card.right, card.bottom, 10, 10);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);

    if selected {
        let pen = CreatePen(PS_SOLID, 1, rgb(34, 102, 204));
        let old_pen = SelectObject(hdc, pen);
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        RoundRect(hdc, card.left, card.top, card.right, card.bottom, 10, 10);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);
    }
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
            format!("{}    {}", head, code),
            format!("科室：{}", department),
        )
    } else if kind == MODE_PHONE {
        (
            format!("{}    {}", head, code),
            format!("分类：{}", department),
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
        left: card.left + 12,
        top: card.top + 6,
        right: card.right - 10,
        bottom: card.top + 28,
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
        left: card.left + 12,
        top: card.top + 30,
        right: card.right - 10,
        bottom: card.top + 52,
    };
    DrawTextW(
        hdc,
        wide(&secondary).as_ptr(),
        -1,
        &mut second_rect,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

unsafe fn apply_panel_region(hwnd: Hwnd, width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, PANEL_RADIUS, PANEL_RADIUS);
    if region != 0 {
        SetWindowRgn(hwnd, region, 1);
    }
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
            let mut client = Rect::default();
            GetClientRect(hwnd, &mut client);
            apply_panel_region(hwnd, client.right, client.bottom);

            ui.input = edit_box(hwnd, ID_SEARCH_INPUT, 24, 76, 420, 36);
            apply_font(ui.input, MAIN_FONT);
            let subclass_data = ((hwnd as u64) << 32) | (kind as u64);
            SetWindowSubclass(
                ui.input,
                Some(search_input_subclass_proc),
                ID_SEARCH_INPUT as usize,
                subclass_data as usize,
            );
            button(hwnd, ID_SEARCH_RUN, "搜索", 456, 76, 100, 36);
            button(hwnd, ID_SEARCH_CLEAR, "清空", 448, 122, 56, 22);
            button(hwnd, ID_SEARCH_RELOAD, "重载", 512, 122, 56, 22);
            button(hwnd, ID_SEARCH_CLOSE, "×", 572, 14, 28, 28);
            ui.status = note_label(hwnd, "", 24, 122, 412, 22);
            ui.list = CreateWindowExW(
                0,
                wide("LISTBOX").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL
                    | LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT,
                24,
                152,
                572,
                400,
                hwnd,
                ID_SEARCH_LIST as Hmenu,
                0,
                null_mut(),
            );
            SendMessageW(ui.list, LB_SETITEMHEIGHT, 0, RESULT_ROW_H as Lparam);
            apply_font(ui.list, NOTE_FONT);
            let caption = match kind {
                MODE_STAFF => "人员查询",
                MODE_PHONE => "院内电话",
                _ => "项目检索",
            };
            ui.title = label(hwnd, caption, 24, 14, 200, 28, true);
            apply_font(ui.title, TITLE_FONT);
            ui.hint = note_label(
                hwnd,
                match kind {
                    MODE_STAFF => "姓名 / 工号",
                    MODE_PHONE => "科室 / 项目 / 号码",
                    _ => "项目 / 拼音 / 代码",
                },
                24,
                44,
                360,
                18,
            );
            set_panel_status(kind);
            0
        }
        WM_COMMAND => {
            let id = loword(w_param as u32) as i32;
            let code = hiword(w_param as u32);
            match id {
                ID_SEARCH_CLOSE => hide_panel_and_restore_dock(kind),
                ID_SEARCH_RUN => {
                    KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                    run_search(kind, false);
                }
                ID_SEARCH_CLEAR => {
                    KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                    SetWindowTextW(ui.input, wide("").as_ptr());
                    KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                    run_search(kind, false);
                    SetFocus(ui.input);
                }
                ID_SEARCH_RELOAD => {
                    KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                    run_search(kind, true);
                    set_label_text(ui.status, "已重载");
                }
                ID_SEARCH_INPUT if code == EN_CHANGE => {
                    // Coalesce rapid keystrokes into one search.
                    KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                    SetTimer(
                        hwnd,
                        ID_SEARCH_DEBOUNCE as usize,
                        SEARCH_DEBOUNCE_MS,
                        null_mut(),
                    );
                }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if w_param as i32 == ID_SEARCH_DEBOUNCE {
                KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
                run_search(kind, false);
                return 0;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_KEYDOWN => {
            if w_param == VK_ESCAPE {
                hide_panel_and_restore_dock(kind);
                return 0;
            }
            if w_param == VK_RETURN {
                KillTimer(hwnd, ID_SEARCH_DEBOUNCE as usize);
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
            // Owner-draw buttons in this panel must be painted by the panel
            // itself; otherwise they exist as HWNDs but render invisible.
            draw_owner_button(l_param as *const DrawItemStruct);
            1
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
            let hdc = w_param as Hdc;
            let mut rect = Rect::default();
            GetClientRect(hwnd, &mut rect);
            let bg = CreateSolidBrush(theme_bg_color());
            FillRect(hdc, &rect, bg);
            DeleteObject(bg);

            let border_color = if DARK_THEME.load(Ordering::SeqCst) {
                rgb(64, 70, 78)
            } else {
                rgb(224, 229, 235)
            };
            let pen = CreatePen(PS_SOLID, 1, border_color);
            let old_pen = SelectObject(hdc, pen);
            let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            RoundRect(
                hdc,
                rect.left,
                rect.top,
                rect.right - 1,
                rect.bottom - 1,
                PANEL_RADIUS,
                PANEL_RADIUS,
            );
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(pen);
            1
        }
        WM_SIZE => {
            let width = loword(l_param as u32) as i32;
            let height = hiword(l_param as u32) as i32;
            apply_panel_region(hwnd, width, height);
            if ui.list != 0 && height > 180 {
                MoveWindow(ui.list, 24, 152, 572, height - 168, 1);
            }
            0
        }
        WM_NCHITTEST => {
            // Let the user drag the panel by its empty top strip, but keep the
            // close button and all child controls clickable.
            let screen_x = ((l_param as i32) << 16) >> 16;
            let screen_y = (l_param as i32) >> 16;
            let mut rect = Rect::default();
            if GetWindowRect(hwnd, &mut rect) != 0
                && screen_y >= rect.top
                && screen_y <= rect.top + 52
                && screen_x <= rect.right - 40
            {
                return HTCAPTION;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_CLOSE => {
            hide_panel_and_restore_dock(kind);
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

unsafe extern "system" fn search_input_subclass_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
    _id: usize,
    data: usize,
) -> Lresult {
    // Enter is consumed by the edit control, so the parent window never sees
    // VK_RETURN. Intercept it here and run the search for this panel.
    if msg == WM_KEYDOWN && w_param == VK_RETURN {
        let parent = (data >> 32) as Hwnd;
        let kind = (data & 0xFFFF_FFFF) as i32;
        KillTimer(parent, ID_SEARCH_DEBOUNCE as usize);
        run_search(kind, false);
        return 0;
    }
    DefSubclassProc(hwnd, msg, w_param, l_param)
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

extern "system" fn phone_search_window_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe { search_panel_proc(MODE_PHONE, hwnd, msg, w_param, l_param) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<IndexEntry> {
        vec![
            IndexEntry::new(
                "肌钙蛋白I测定".into(),
                "305024".into(),
                "QXJGDBIC".into(),
                "CCU".into(),
                "心梗三项".into(),
                "CCU".into(),
                "心梗三项".into(),
            ),
            IndexEntry::new(
                "乳酸(LA)测定(CCU)".into(),
                "CEGA800005".into(),
                "RSLACDCC".into(),
                "CCU".into(),
                "CCU血气分析".into(),
                "CCU".into(),
                "CCU血气分析".into(),
            ),
            IndexEntry::new(
                "B型钠酸肽(BNP)".into(),
                "W307020060".into(),
                "BXNSTBNP".into(),
                "急诊".into(),
                "B型钠酸肽(BNP)".into(),
                "急诊".into(),
                "B型钠酸肽(BNP)".into(),
            ),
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
    fn index_matches_sort_by_pinyin() {
        let entries = sample();
        let mut found: Vec<&IndexEntry> = entries.iter().collect();
        sort_index_matches(&mut found);
        let pinyin: Vec<&str> = found.iter().map(|entry| entry.pinyin.as_str()).collect();
        assert_eq!(pinyin, vec!["BXNSTBNP", "QXJGDBIC", "RSLACDCC"]);
    }

    #[test]
    fn csv_parser_handles_quoted_commas() {
        let fields = parse_csv_line("检验,CCU,\"模板,名称\",123,代码,项目,拼音");
        assert_eq!(fields[2], "模板,名称");
        assert_eq!(fields.len(), 7);
    }

    #[test]
    fn builtin_datasets_parse_without_disk_access() {
        let labs = parse_index_csv(BUILTIN_INDEX_CSV);
        let staff = parse_staff_csv(BUILTIN_STAFF_CSV);
        assert!(labs.len() > 5000);
        assert!(staff.len() > 3000);
        assert!(labs.iter().all(|entry| !entry.search_key.is_empty()));
        assert!(staff.iter().all(|entry| !entry.search_key.is_empty()));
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
            StaffEntry::new("Y00006".into(), "姜文".into(), "北楼急诊室".into()),
            StaffEntry::new("Y00023".into(), "王家惠".into(), "北楼".into()),
            StaffEntry::new("Y02482".into(), "吴国举".into(), "普通外科".into()),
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

    fn phone_sample() -> Vec<PhoneEntry> {
        vec![
            PhoneEntry::new(
                "值班电话".into(),
                "神经外科一线".into(),
                "7467".into(),
            ),
            PhoneEntry::new(
                "值班电话".into(),
                "神经外科二线".into(),
                "7151".into(),
            ),
            PhoneEntry::new("检查/检验".into(), "CT登记/急诊".into(), "3811/3813".into()),
        ]
    }

    #[test]
    fn phone_search_matches_name_number_and_category() {
        let phones = phone_sample();
        assert_eq!(search_phone(&phones, "一线").len(), 1);
        assert_eq!(search_phone(&phones, "7467").len(), 1);
        assert_eq!(search_phone(&phones, "神经外科").len(), 2);
        assert_eq!(search_phone(&phones, "检查 CT").len(), 1);
        assert!(search_phone(&phones, "不存在").is_empty());
        assert!(search_phone(&phones, "   ").is_empty());
    }

    #[test]
    fn builtin_phone_dataset_parses_without_disk_access() {
        let phones = parse_phone_csv(BUILTIN_PHONE_CSV);
        assert!(phones.len() > 60);
        assert!(phones.iter().all(|entry| !entry.search_key.is_empty()));
        assert!(phones
            .iter()
            .any(|entry| entry.name == "神经外科一线" && entry.phone == "7467"));
        assert!(phones
            .iter()
            .any(|entry| entry.name == "神经外科二线" && entry.phone == "7151"));
    }
}
