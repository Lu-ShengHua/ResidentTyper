use super::*;
use std::sync::Arc;
use std::sync::Mutex;

const SEARCH_WINDOW_CLASS: &str = "ResidentTyperSearchWindow";
pub const ID_SEARCH_PANEL: i32 = 427;
const ID_SEARCH_INPUT: i32 = 9300;
const ID_SEARCH_RUN: i32 = 9301;
const ID_SEARCH_CLEAR: i32 = 9302;
const ID_SEARCH_CLOSE: i32 = 9303;
const ID_SEARCH_LIST: i32 = 9304;
const ID_SEARCH_RELOAD: i32 = 9306;

const SEARCH_PANEL_W: i32 = 470;
const LB_RESETCONTENT: u32 = 0x01A1;
const LB_SETITEMHEIGHT: u32 = 0x01A8;
const EN_CHANGE: u16 = 256;
const VK_ESCAPE: Wparam = 0x1B;
const VK_RETURN: Wparam = 0x0D;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_OWNERDRAWFIXED: u32 = 0x0010;
const LBS_HASSTRINGS: u32 = 0x0040;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
const WS_BORDER: u32 = 0x00800000;
const INDEX_FILE: &str = "项目检索索引.csv";
const SEP: char = '\u{1}';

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
}

static mut SEARCH_UI: SearchUi = SearchUi {
    hwnd: 0,
    input: 0,
    list: 0,
    status: 0,
};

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

fn index_csv_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join(EDITABLE_TEXT_FOLDER).join(INDEX_FILE);
            if candidate.exists() {
                return candidate;
            }
            let beside_exe = parent.join(INDEX_FILE);
            if beside_exe.exists() {
                return beside_exe;
            }
        }
    }
    PathBuf::from(EDITABLE_TEXT_FOLDER).join(INDEX_FILE)
}

fn load_from_disk() -> Result<Vec<IndexEntry>, String> {
    let path = index_csv_path();
    let content = fs::read_to_string(&path)
        .map_err(|error| format!("读取索引失败：{}（{}）", error, path.display()))?;
    let mut entries = Vec::new();
    for (index, line) in content.lines().enumerate() {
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
    let length = SendMessageW(hwnd, WM_GETTEXT, 0, 0);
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

pub unsafe fn register_search_class(h_instance: Hinstance) {
    let class_name = wide(SEARCH_WINDOW_CLASS);
    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: search_window_proc,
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

pub unsafe fn sync_search_panel_position() {
    if SEARCH_UI.hwnd == 0 || APP.hwnd == 0 {
        return;
    }
    let mut rect = Rect::default();
    if GetWindowRect(APP.hwnd, &mut rect) == 0 {
        return;
    }
    SetWindowPos(
        SEARCH_UI.hwnd,
        -1,
        (rect.left - SEARCH_PANEL_W).max(0),
        rect.top,
        SEARCH_PANEL_W,
        rect.bottom - rect.top,
        0x0010,
    );
}

pub unsafe fn show_search_panel() {
    if SEARCH_UI.hwnd == 0 {
        let h_instance = GetModuleHandleW(null());
        register_search_class(h_instance);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            wide(SEARCH_WINDOW_CLASS).as_ptr(),
            wide("项目检索").as_ptr(),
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
        SEARCH_UI.hwnd = hwnd;
    }
    suspend_docking_after_selection();
    sync_search_panel_position();
    ShowWindow(SEARCH_UI.hwnd, SW_SHOW);
    SetForegroundWindow(SEARCH_UI.hwnd);
    if SEARCH_UI.input != 0 {
        SetFocus(SEARCH_UI.input);
    }
}

pub unsafe fn refresh_search_theme() {
    if SEARCH_UI.hwnd != 0 {
        InvalidateRect(SEARCH_UI.hwnd, null(), 1);
        ui::redraw_tree(SEARCH_UI.hwnd);
    }
}

pub unsafe fn hide_search_panel() {
    if SEARCH_UI.hwnd == 0 {
        return;
    }
    ShowWindow(SEARCH_UI.hwnd, SW_HIDE);
    if APP.hwnd != 0 {
        SetForegroundWindow(APP.hwnd);
    }
}

unsafe fn set_status_text(text: &str) {
    set_label_text(SEARCH_UI.status, text);
}

pub unsafe fn run_search(force_reload: bool) {
    if SEARCH_UI.list == 0 {
        return;
    }
    SendMessageW(SEARCH_UI.list, LB_RESETCONTENT, 0, 0);
    let query = read_edit_text(SEARCH_UI.input);
    if query.trim().is_empty() {
        set_status_text("输入项目名称关键字，空格分隔多个条件。");
        return;
    }
    let entries = match get_entries(force_reload) {
        Ok(entries) => entries,
        Err(error) => {
            set_status_text(&error);
            return;
        }
    };
    let matches = search_entries(&entries, &query);
    if matches.is_empty() {
        set_status_text("未找到匹配项目，试试减少关键字。");
        return;
    }
    for entry in &matches {
        let line = format!(
            "{}{}{}{}{}{}{}",
            entry.project, SEP, entry.code, SEP, entry.department, SEP, entry.template
        );
        SendMessageW(
            SEARCH_UI.list,
            LB_ADDSTRING,
            0,
            wide(&line).as_ptr() as Lparam,
        );
    }
    SendMessageW(SEARCH_UI.list, LB_SETCURSEL, 0, 0);
    set_status_text(&format!(
        "共 {} 条结果 · 关键字：{}",
        matches.len(),
        query.trim()
    ));
}

unsafe fn draw_result_item(item: &DrawItemStruct) {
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
    let project = parts.first().copied().unwrap_or("");
    let code = parts.get(1).copied().unwrap_or("");
    let department = parts.get(2).copied().unwrap_or("");
    let template = parts.get(3).copied().unwrap_or("");

    SetTextColor(hdc, theme_text_color());
    let primary = if code.is_empty() {
        project.to_string()
    } else {
        format!("{}  [{}]", project, code)
    };
    let mut first = Rect {
        left: rect.left + 12,
        top: rect.top + 3,
        right: rect.right - 10,
        bottom: rect.top + 22,
    };
    DrawTextW(hdc, wide(&primary).as_ptr(), -1, &mut first, DT_SINGLELINE);

    SetTextColor(hdc, theme_secondary_text_color());
    let secondary = format!("检验室：{}    模板：{}", department, template);
    let mut second = Rect {
        left: rect.left + 12,
        top: rect.top + 23,
        right: rect.right - 10,
        bottom: rect.top + 43,
    };
    DrawTextW(hdc, wide(&secondary).as_ptr(), -1, &mut second, DT_SINGLELINE);
}

extern "system" fn search_window_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe {
        match msg {
            WM_CREATE => {
                SEARCH_UI.input = edit_box(hwnd, ID_SEARCH_INPUT, 16, 56, 296, 34);
                apply_font(SEARCH_UI.input, MAIN_FONT);
                button(hwnd, ID_SEARCH_RUN, "检索", 322, 56, 58, 34);
                button(hwnd, ID_SEARCH_CLEAR, "清空", 386, 56, 58, 34);
                button(hwnd, ID_SEARCH_RELOAD, "重载", 16, 100, 58, 26);
                button(hwnd, ID_SEARCH_CLOSE, "收起", 386, 100, 58, 26);
                SEARCH_UI.status = note_label(hwnd, "输入项目名称关键字，空格分隔多个条件。", 84, 104, 292, 22);
                SEARCH_UI.list = CreateWindowExW(
                    0,
                    wide("LISTBOX").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_BORDER
                        | LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT,
                    16,
                    134,
                    428,
                    400,
                    hwnd,
                    ID_SEARCH_LIST as Hmenu,
                    0,
                    null_mut(),
                );
                SendMessageW(SEARCH_UI.list, LB_SETITEMHEIGHT, 0, 46);
                apply_font(SEARCH_UI.list, NOTE_FONT);
                let title = label(hwnd, "项目检索", 16, 14, 160, 28, true);
                apply_font(title, TITLE_FONT);
                note_label(hwnd, "按项目名称 / 拼音 / 代码 / 检验室 / 模板匹配", 16, 40, 428, 14);
                0
            }
            WM_COMMAND => {
                let id = loword(w_param as u32) as i32;
                let code = hiword(w_param as u32);
                match id {
                    ID_SEARCH_CLOSE => hide_search_panel(),
                    ID_SEARCH_RUN => run_search(false),
                    ID_SEARCH_CLEAR => {
                        SetWindowTextW(SEARCH_UI.input, wide("").as_ptr());
                        run_search(false);
                        SetFocus(SEARCH_UI.input);
                    }
                    ID_SEARCH_RELOAD => {
                        run_search(true);
                        set_status_text("索引已重新载入。");
                    }
                    ID_SEARCH_INPUT if code == EN_CHANGE => run_search(false),
                    _ => {}
                }
                0
            }
            WM_KEYDOWN => {
                if w_param == VK_ESCAPE {
                    hide_search_panel();
                    return 0;
                }
                if w_param == VK_RETURN {
                    run_search(false);
                    return 0;
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_DRAWITEM => {
                let draw = l_param as *const DrawItemStruct;
                if !draw.is_null() && (*draw).ctl_id as i32 == ID_SEARCH_LIST {
                    draw_result_item(&*draw);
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
                if SEARCH_UI.list != 0 && height > 160 {
                    MoveWindow(SEARCH_UI.list, 16, 134, 428, height - 150, 1);
                }
                0
            }
            WM_CLOSE => {
                hide_search_panel();
                0
            }
            WM_DESTROY => {
                SEARCH_UI.hwnd = 0;
                SEARCH_UI.input = 0;
                SEARCH_UI.list = 0;
                SEARCH_UI.status = 0;
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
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
}
