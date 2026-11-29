#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::iter::once;
use std::mem::{size_of, zeroed};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, AtomicUsize, Ordering,
};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{BSTR, PCWSTR, VARIANT};
use windows::Win32::Foundation::HWND as WindowsHwnd;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationLegacyIAccessiblePattern, IUIAutomationScrollItemPattern,
    IUIAutomationSelectionItemPattern, IUIAutomationValuePattern, TreeScope_Children,
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
    UIA_ControlTypePropertyId, UIA_DataItemControlTypeId, UIA_EditControlTypeId,
    UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId, UIA_NamePropertyId, UIA_PaneControlTypeId,
    UIA_ScrollItemPatternId, UIA_SelectionItemPatternId, UIA_TreeItemControlTypeId,
    UIA_ValuePatternId, UIA_WindowControlTypeId,
};

mod screenshot;
mod ui;
mod settings;
pub use settings::*;
mod text;
pub use text::*;
mod flows;
pub use flows::*;
mod system;
pub use system::*;
mod emr;
pub use emr::*;
mod input;
pub use input::*;
mod controls;
pub use controls::*;
mod pages;
pub use pages::*;
mod tray;
pub use tray::*;
mod dock;
pub use dock::*;
mod selection;
pub use selection::*;
mod theme;
pub use theme::*;
mod search;
pub use search::*;

#[repr(C)]
#[derive(Default)]
pub struct GuiThreadInfo {
    size: u32,
    flags: u32,
    active: isize,
    focus: isize,
    capture: isize,
    menu: isize,
    move_size: isize,
    caret: isize,
    rect: [i32; 4],
}

#[derive(Clone, Copy)]
pub struct TypingTarget {
    window: isize,
    focus: isize,
}

pub type Hwnd = isize;
pub type Hinstance = isize;
pub type Hmenu = isize;
pub type Hbrush = isize;
pub type Hcursor = isize;
pub type Hfont = isize;
pub type Hhook = isize;
pub type Hdc = isize;
pub type Lparam = isize;
pub type Lresult = isize;
pub type Wparam = usize;

const APP_CLASS: &str = "ResidentTyperDemoWindow";
const SELECTION_POPUP_CLASS: &str = "ResidentTyperSelectionPopup";
const SETTINGS_WINDOW_CLASS: &str = "ResidentTyperSettingsWindow";
const DOCK_HANDLE_CLASS: &str = "ResidentTyperDockHandle";
const APP_TITLE: &str = "神外小助手";
const APP_VERSION: &str = "v1.5.6";
const APP_UPDATED_AT: &str = "2026-10-14";
const ID_SETTINGS_TYPING_DELAY: i32 = 9140;
const WM_START_CLIPBOARD_TYPING: u32 = 0x8040;
static INPUT_START_DELAY_MS: AtomicU64 = AtomicU64::new(3000);
static CLIPBOARD_TARGET_FOCUS: AtomicIsize = AtomicIsize::new(0);
static LAST_INPUT_WINDOW: AtomicIsize = AtomicIsize::new(0);
static LAST_INPUT_FOCUS: AtomicIsize = AtomicIsize::new(0);
static TEMPLATE_TYPING_RUNNING: AtomicBool = AtomicBool::new(false);
const DEFAULT_REMOTE_SIGN_SERVER: &str = "192.168.1.2";
const DEFAULT_REMOTE_SIGN_PORT: u16 = 41888;
const STARTUP_VALUE_NAME: &str = "ResidentTyperAssistant";
const EDITABLE_TEXT_FOLDER: &str = "可修改文本";
const TEMPLATE_TEXT_FOLDER: &str = "病程模板";
const DISEASE_TEMPLATE_FOLDER: &str = "DiseasePlaceHolder";
const DEFAULT_WINDOW_X: i32 = 120;
const DEFAULT_WINDOW_Y: i32 = 80;
const DEFAULT_WINDOW_W: i32 = 358;
const DEFAULT_WINDOW_H: i32 = 890;
const API_WINDOW_W: i32 = 760;
const API_WINDOW_H: i32 = 890;
const COURSE_SPEED_PERCENT: u64 = 35;

const ID_SENIOR_FIRST: i32 = 101;
const ID_POST_FIRST: i32 = 102;
const ID_POST_SENIOR_FIRST: i32 = 103;
const ID_POST_DAILY: i32 = 104;
const ID_PREOP_DISCUSSION: i32 = 105;
const ID_STOP: i32 = 106;
const ID_DISCHARGE_CERT: i32 = 107;
const ID_DISCHARGE_RECORD: i32 = 108;
const ID_PREOP_SUMMARY: i32 = 109;
const ID_FIRST_COURSE: i32 = 110;
const ID_STATUS: i32 = 202;
const ID_SKIP_REMINDER: i32 = 203;
const ID_VERSION: i32 = 204;
const ID_TAB_TEMPLATES: i32 = 210;
const ID_TAB_SHORTCUTS: i32 = 211;
const ID_TAB_INFO: i32 = 215;
const ID_TAB_API: i32 = 214;
const ID_THEME_TOGGLE: i32 = 212;
const ID_DOCK_TOGGLE: i32 = 213;
const ID_SHORTCUT_SAVE_ORDER: i32 = 401;
const ID_SHORTCUT_VT: i32 = 402;
const ID_SHORTCUT_MEDICAL_LAUNCH: i32 = 403;
const ID_SHORTCUT_CREATE_ALL: i32 = 404;
const ID_LOGIN_USER: i32 = 405;
const ID_LOGIN_PASS: i32 = 406;
const ID_SHORTCUT_ORDER_LAUNCH: i32 = 407;
const ID_ACCOUNT_QUERY: i32 = 408;
const ID_NURSING_LAUNCH: i32 = 409;
const ID_WARD_BUILDING: i32 = 410;
const ID_WARD_FLOOR: i32 = 411;
const ID_SHORTCUT_CLINICAL_CONTINUE: i32 = 413;
const ID_CLINICAL_LOOP_COUNT: i32 = 414;
const ID_STARTUP_CHECK: i32 = 415;
const ID_CREATE_ALL_BASE_TIME: i32 = 416;
const ID_ATTENDING_SUPERIOR: i32 = 417;
const ID_CHIEF_SUPERIOR: i32 = 418;
const ID_SUPERIOR_LIST: i32 = 419;
const ID_CLIPBOARD_AUTO: i32 = 420;
const ID_SHORTCUT_CREATE_POSTOP: i32 = 421;
const ID_POSTOP_BASE_TIME: i32 = 422;
const ID_ACCOUNT_DIALOG_CLOSE: i32 = 423;
const ID_SHORTCUT_REMOTE_SIGN: i32 = 424;
const ID_CLEANUP_RUNNING_APPS: i32 = 425;
const ID_SCREENSHOT_HOTKEY: i32 = 426;
const ID_PHONE_QUERY: i32 = 428;
const ID_HTN: i32 = 301;
const ID_DM: i32 = 302;
const ID_FAST_HR: i32 = 303;
const ID_SEVERE: i32 = 304;
const ID_DISEASE_TOGGLE: i32 = 501;
const ID_DISEASE_LIST: i32 = 502;
const ID_TRAY_SHOW: i32 = 9001;
const ID_TRAY_TASKBAR: i32 = 9002;
const ID_TRAY_DOCK: i32 = 9003;
const ID_TRAY_DAY: i32 = 9004;
const ID_TRAY_NIGHT: i32 = 9005;
const ID_TRAY_STARTUP: i32 = 9006;
const ID_TRAY_EXIT: i32 = 9007;
const ID_TRAY_SETTINGS: i32 = 9008;
const ID_SETTINGS_MEDICAL_PATH: i32 = 9101;
const ID_SETTINGS_ORDER_PATH: i32 = 9102;
const ID_SETTINGS_NURSING_PATH: i32 = 9113;
const ID_SETTINGS_BROWSE_MEDICAL: i32 = 9103;
const ID_SETTINGS_BROWSE_ORDER: i32 = 9104;
const ID_SETTINGS_BROWSE_NURSING: i32 = 9114;
const ID_SETTINGS_SAVE: i32 = 9105;
const ID_SETTINGS_CANCEL: i32 = 9106;
const ID_SETTINGS_DOCK_HIDE_DELAY: i32 = 9107;
const ID_SETTINGS_ALT_F4: i32 = 9108;
const ID_SETTINGS_ALT_F4_NO: i32 = 9115;
const ID_SETTINGS_OPEN_MAIN: i32 = 9112;
const ID_SETTINGS_RES_1080: i32 = 9130;
const ID_SETTINGS_RES_2160: i32 = 9131;
const ID_SETTINGS_API_MODE: i32 = 9132;
const ID_SETTINGS_REMOTE_SIGN_SERVER: i32 = 9133;
const ID_SETTINGS_REMOTE_SIGN_PORT: i32 = 9134;
const ID_SETTINGS_AUTO_REMOTE_SIGN: i32 = 9135;
const ID_SETTINGS_SPEED_1080_1: i32 = 9140;
const ID_SETTINGS_SPEED_1080_2: i32 = 9141;
const ID_SETTINGS_SPEED_1080_3: i32 = 9142;
const ID_SETTINGS_SPEED_1080_4: i32 = 9143;
const ID_SETTINGS_SPEED_1080_5: i32 = 9144;
const ID_SETTINGS_SPEED_2160_1: i32 = 9145;
const ID_SETTINGS_SPEED_2160_2: i32 = 9146;
const ID_SETTINGS_SPEED_2160_3: i32 = 9147;
const ID_SETTINGS_SPEED_2160_4: i32 = 9148;
const ID_SETTINGS_SPEED_2160_5: i32 = 9149;
const ID_SETTINGS_SCREENSHOT_NONE: i32 = 9150;
const ID_SETTINGS_SCREENSHOT_PNG: i32 = 9151;
const ID_SETTINGS_SCREENSHOT_JPG: i32 = 9152;
const ID_SETTINGS_SCREENSHOT_FOLDER: i32 = 9153;
const ID_SETTINGS_BROWSE_SCREENSHOT_FOLDER: i32 = 9154;
const SETTINGS_SPEED_1080_IDS: [i32; 5] = [
    ID_SETTINGS_SPEED_1080_1,
    ID_SETTINGS_SPEED_1080_2,
    ID_SETTINGS_SPEED_1080_3,
    ID_SETTINGS_SPEED_1080_4,
    ID_SETTINGS_SPEED_1080_5,
];
const SETTINGS_SPEED_2160_IDS: [i32; 5] = [
    ID_SETTINGS_SPEED_2160_1,
    ID_SETTINGS_SPEED_2160_2,
    ID_SETTINGS_SPEED_2160_3,
    ID_SETTINGS_SPEED_2160_4,
    ID_SETTINGS_SPEED_2160_5,
];
const ID_API_PATIENT: i32 = 9201;
const ID_API_PATIENT_NEW: i32 = 9202;
const ID_API_PATIENT_ADD: i32 = 9203;
const ID_API_PATIENT_DELETE: i32 = 9204;
const ID_API_DOC_TYPE: i32 = 9205;
const ID_API_DESCRIPTION: i32 = 9206;
const ID_API_TEMPLATE_PROMPT: i32 = 9207;
const ID_API_SEND: i32 = 9208;
const ID_API_TYPE_RESULT: i32 = 9210;
const ID_API_DOC_BASE: i32 = 9220;
const ID_API_CONTEXT_WRITEBACK: i32 = 9299;

const API_DOC_NAMES: [&str; 8] = [
    "首程",
    "首次查房",
    "术后首程",
    "术后查房",
    "术后日常",
    "术前讨论",
    "出院诊断",
    "出院记录",
];
const API_DOC_COUNT: usize = API_DOC_NAMES.len();

const DISEASE_ITEMS: [&str; 17] = [
    "通用",
    "颅内占位性病变",
    "烟雾病",
    "大脑中动脉狭窄",
    "椎动脉狭窄",
    "颈动脉狭窄(介入)",
    "颈动脉狭窄(CEA)",
    "基底动脉狭窄",
    "慢性膜下血肿",
    "脑积水",
    "颅内动脉瘤(介入)",
    "颅内动脉瘤(开颅)",
    "颈椎病",
    "腰椎管狭窄",
    "椎管内占位",
    "颅脑外伤",
    "垂体瘤",
];
const WARD_BUILDINGS: [&str; 2] = ["C", "D"];
const ACCOUNT_QUERY_ROWS: [(&str, &str); 14] = [
    ("张东", "5064"),
    ("刘加春", "3656"),
    ("裴傲", "3097"),
    ("祁鹏", "3924"),
    ("谢红雯", "2555"),
    ("胡深", "4451"),
    ("杨希孟", "4600"),
    ("王海峰", "4774"),
    ("陈鲲鹏", "4709"),
    ("张顺", "5081"),
    ("张绍森", "5136"),
    ("王乔", "5137"),
    ("黄亮然", "5274"),
    ("卢盛华", "5275"),
];

const BUTTONS: [ButtonDef; 9] = [
    ButtonDef {
        id: ID_FIRST_COURSE,
        action: ButtonAction::Flow(FlowKind::FirstCourse),
    },
    ButtonDef {
        id: ID_SENIOR_FIRST,
        action: ButtonAction::Flow(FlowKind::SeniorFirst),
    },
    ButtonDef {
        id: ID_PREOP_SUMMARY,
        action: ButtonAction::Template("preop_summary.txt"),
    },
    ButtonDef {
        id: ID_PREOP_DISCUSSION,
        action: ButtonAction::Flow(FlowKind::PreopDiscussion),
    },
    ButtonDef {
        id: ID_POST_FIRST,
        action: ButtonAction::Template("post_op_first.txt"),
    },
    ButtonDef {
        id: ID_POST_SENIOR_FIRST,
        action: ButtonAction::Flow(FlowKind::PostSeniorFirst),
    },
    ButtonDef {
        id: ID_POST_DAILY,
        action: ButtonAction::Flow(FlowKind::PostDaily),
    },
    ButtonDef {
        id: ID_DISCHARGE_CERT,
        action: ButtonAction::Flow(FlowKind::DischargeCertificate),
    },
    ButtonDef {
        id: ID_DISCHARGE_RECORD,
        action: ButtonAction::Template("discharge_record.txt"),
    },
];

static STOP_TYPING: AtomicBool = AtomicBool::new(false);
static RIGHT_CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static RIGHT_ALT_DOWN: AtomicBool = AtomicBool::new(false);
static INSERT_HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_F1_HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_F2_HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
static SCREENSHOT_HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
// Keep the window that owned the keyboard focus before Ctrl+Alt+V was consumed.
// The assistant is topmost, so restoring this window is necessary before typing.
static CLIPBOARD_TARGET_WINDOW: AtomicIsize = AtomicIsize::new(0);
static CLIPBOARD_TYPING_RUNNING: AtomicBool = AtomicBool::new(false);
static DISEASE_DROPDOWN_OPEN: AtomicBool = AtomicBool::new(false);
static SUPERIOR_PANEL_OPEN: AtomicBool = AtomicBool::new(false);
static SUPERIOR_TARGET: AtomicI32 = AtomicI32::new(0);
static TEMPLATE_PAGE_VISIBLE: AtomicBool = AtomicBool::new(true);
static INFO_PAGE_VISIBLE: AtomicBool = AtomicBool::new(false);
static API_PAGE_VISIBLE: AtomicBool = AtomicBool::new(false);
static CHECKBOX_STATES: AtomicU32 = AtomicU32::new(0);
static DARK_THEME: AtomicBool = AtomicBool::new(false);
static OPEN_PROGRAM_QUEUE: Mutex<OpenProgramQueue> = Mutex::new(OpenProgramQueue::new());
static REMOTE_SIGN_RUNNING: AtomicBool = AtomicBool::new(false);
static CLEANUP_RUNNING: AtomicBool = AtomicBool::new(false);
static SAVE_ORDER_RUNNING: AtomicBool = AtomicBool::new(false);
static CLINICAL_PATH_RUNNING: AtomicBool = AtomicBool::new(false);
static CREATE_ALL_COURSES_RUNNING: AtomicBool = AtomicBool::new(false);
static CURRENT_COURSE_ITEM: AtomicUsize = AtomicUsize::new(0);
static COURSE_RUN_ID: AtomicU64 = AtomicU64::new(0);
static VTE_ALERT_SHOWN: AtomicBool = AtomicBool::new(false);
static DOCK_VISIBLE: AtomicBool = AtomicBool::new(true);
static DOCK_TARGET_VISIBLE: AtomicBool = AtomicBool::new(true);
static DOCK_ENABLED: AtomicBool = AtomicBool::new(true);
static DOCK_SUSPEND_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static DOCK_HIDE_DELAY_MS: AtomicU64 = AtomicU64::new(0);
static DOCK_HIDE_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);
static DOCK_EDGE: AtomicI32 = AtomicI32::new(DOCK_EDGE_RIGHT);
static TASKBAR_VISIBLE: AtomicBool = AtomicBool::new(true);
static TRAY_ICON_ADDED: AtomicBool = AtomicBool::new(false);
static DOCK_REGION_HIDDEN: AtomicBool = AtomicBool::new(false);
static DOCK_CHROMELESS_HIDDEN: AtomicBool = AtomicBool::new(false);
static DOCK_LAST_SCREEN_W: AtomicI32 = AtomicI32::new(0);
static DOCK_LAST_SCREEN_H: AtomicI32 = AtomicI32::new(0);
static mut DOCK_HANDLE_HWND: Hwnd = 0;
static LAUNCH_RESOLUTION_PROFILE: AtomicUsize = AtomicUsize::new(0);
static CLINICAL_PATH_RESOLUTION_PROFILE: AtomicUsize = AtomicUsize::new(0);
static CLINICAL_PATH_SPEED_1080: AtomicUsize = AtomicUsize::new(3);
static CLINICAL_PATH_SPEED_2160: AtomicUsize = AtomicUsize::new(3);
static SETTINGS_API_MODE_CHECKED: AtomicBool = AtomicBool::new(false);
static API_DOC_GENERATED_MASK: AtomicU32 = AtomicU32::new(0);
static API_CONTEXT_DOC_INDEX: AtomicI32 = AtomicI32::new(-1);
// Generic toggle state for buttons that open/close a companion panel.
// Future panel buttons only need to be registered here and added to
// is_toggle_button_id(); theme drawing and click handling are shared.
pub static TOGGLE_ACTIVE_ID: AtomicI32 = AtomicI32::new(0);
const TOGGLE_BUTTON_LIMIT: usize = 16;
static mut TOGGLE_BUTTON_IDS: [i32; TOGGLE_BUTTON_LIMIT] = [0; TOGGLE_BUTTON_LIMIT];
static mut TOGGLE_BUTTON_HWNS: [Hwnd; TOGGLE_BUTTON_LIMIT] = [0; TOGGLE_BUTTON_LIMIT];
static mut TOGGLE_BUTTON_COUNT: usize = 0;
static mut KEYBOARD_HOOK: Hhook = 0;
static mut MAIN_FONT: Hfont = 0;
static mut TITLE_FONT: Hfont = 0;
static mut BUTTON_FONT: Hfont = 0;
static mut NOTE_FONT: Hfont = 0;
static mut DAY_BRUSH: Hbrush = 0;
static mut NIGHT_BRUSH: Hbrush = 0;
static mut DAY_CONTROL_BRUSH: Hbrush = 0;
static mut NIGHT_CONTROL_BRUSH: Hbrush = 0;
static mut DAY_POPUP_BRUSH: Hbrush = 0;
static mut NIGHT_POPUP_BRUSH: Hbrush = 0;
static mut TEMPLATE_CONTROLS: [Hwnd; 64] = [0; 64];
static mut TEMPLATE_CONTROL_COUNT: usize = 0;
static mut SHORTCUT_CONTROLS: [Hwnd; 32] = [0; 32];
static mut SHORTCUT_CONTROL_COUNT: usize = 0;
static mut INFO_CONTROLS: [Hwnd; 24] = [0; 24];
static mut INFO_CONTROL_COUNT: usize = 0;
static mut API_CONTROLS: [Hwnd; 32] = [0; 32];
static mut API_CONTROL_COUNT: usize = 0;
const TEMPLATE_CONTROL_LIMIT: usize = 64;
const SHORTCUT_CONTROL_LIMIT: usize = 32;
const INFO_CONTROL_LIMIT: usize = 24;
const API_CONTROL_LIMIT: usize = 32;
static mut APP: AppState = AppState {
    hwnd: 0,
    logo: 0,
    header: 0,
    divider: 0,
    status: 0,
    version: 0,
    tab_templates: 0,
    tab_shortcuts: 0,
    tab_info: 0,
    tab_api: 0,
    settings_button: 0,
    cleanup_button: 0,
    theme_toggle: 0,
    dock_toggle: 0,
    disease_toggle: 0,
    disease_popup: 0,
    disease_list: 0,
    skip_reminder: 0,
    login_user: 0,
    login_pass: 0,
    account_popup: 0,
    clinical_loop_count: 0,
    create_all_base_time: 0,
    postop_base_time: 0,
    attending_superior: 0,
    chief_superior: 0,
    superior_header: 0,
    superior_popup: 0,
    superior_list: 0,
    save_order_hotkey: 0,
    startup_check: 0,
    clipboard_auto: 0,
    screenshot_hotkey: 0,
    ward_building: 0,
    ward_floor: 0,
    api_patient: 0,
    api_patient_new: 0,
    api_doc_type: 0,
    api_description: 0,
    api_template_prompt: 0,
    api_send: 0,
    api_type_result: 0,
    api_doc_rows: [0; API_DOC_COUNT],
    htn: 0,
    dm: 0,
    fast_hr: 0,
    severe: 0,
};

#[derive(Clone, Copy)]
pub struct SettingsDialogState {
    hwnd: Hwnd,
    medical_path: Hwnd,
    order_path: Hwnd,
    nursing_path: Hwnd,
    remote_sign_server: Hwnd,
    remote_sign_port: Hwnd,
    auto_remote_sign: Hwnd,
    dock_hide_delay: Hwnd,
    typing_delay: Hwnd,
    clinical_res_1080: Hwnd,
    clinical_res_2160: Hwnd,
    clinical_speed_1080: [Hwnd; 5],
    clinical_speed_2160: [Hwnd; 5],
    launch_alt_f4: Hwnd,
    launch_alt_f4_no: Hwnd,
    startup_check: Hwnd,
    api_mode: Hwnd,
    screenshot_none: Hwnd,
    screenshot_png: Hwnd,
    screenshot_jpg: Hwnd,
    screenshot_folder: Hwnd,
}

static mut SETTINGS_DIALOG: SettingsDialogState = SettingsDialogState {
    hwnd: 0,
    medical_path: 0,
    order_path: 0,
    nursing_path: 0,
    remote_sign_server: 0,
    remote_sign_port: 0,
    auto_remote_sign: 0,
    dock_hide_delay: 0,
    typing_delay: 0,
    clinical_res_1080: 0,
    clinical_res_2160: 0,
    clinical_speed_1080: [0; 5],
    clinical_speed_2160: [0; 5],
    launch_alt_f4: 0,
    launch_alt_f4_no: 0,
    startup_check: 0,
    api_mode: 0,
    screenshot_none: 0,
    screenshot_png: 0,
    screenshot_jpg: 0,
    screenshot_folder: 0,
};

#[derive(Clone, Copy)]
pub struct ButtonDef {
    id: i32,
    action: ButtonAction,
}

#[derive(Clone, Copy)]
pub enum ButtonAction {
    Flow(FlowKind),
    Template(&'static str),
}

#[derive(Clone, Copy)]
pub enum FlowKind {
    FirstCourse,
    SeniorFirst,
    PreopDiscussion,
    PostSeniorFirst,
    PostDaily,
    DischargeCertificate,
}

#[derive(Clone, Copy)]
pub struct AppState {
    hwnd: Hwnd,
    logo: Hwnd,
    header: Hwnd,
    divider: Hwnd,
    status: Hwnd,
    version: Hwnd,
    tab_templates: Hwnd,
    tab_shortcuts: Hwnd,
    tab_info: Hwnd,
    tab_api: Hwnd,
    settings_button: Hwnd,
    cleanup_button: Hwnd,
    theme_toggle: Hwnd,
    dock_toggle: Hwnd,
    disease_toggle: Hwnd,
    disease_popup: Hwnd,
    disease_list: Hwnd,
    skip_reminder: Hwnd,
    login_user: Hwnd,
    login_pass: Hwnd,
    account_popup: Hwnd,
    clinical_loop_count: Hwnd,
    create_all_base_time: Hwnd,
    postop_base_time: Hwnd,
    attending_superior: Hwnd,
    chief_superior: Hwnd,
    superior_header: Hwnd,
    superior_popup: Hwnd,
    superior_list: Hwnd,
    save_order_hotkey: Hwnd,
    startup_check: Hwnd,
    clipboard_auto: Hwnd,
    screenshot_hotkey: Hwnd,
    ward_building: Hwnd,
    ward_floor: Hwnd,
    api_patient: Hwnd,
    api_patient_new: Hwnd,
    api_doc_type: Hwnd,
    api_description: Hwnd,
    api_template_prompt: Hwnd,
    api_send: Hwnd,
    api_type_result: Hwnd,
    api_doc_rows: [Hwnd; API_DOC_COUNT],
    htn: Hwnd,
    dm: Hwnd,
    fast_hr: Hwnd,
    severe: Hwnd,
}

#[derive(Default, Clone, Copy)]
pub struct Options {
    hypertension: bool,
    diabetes: bool,
    fast_hr: bool,
    severe: bool,
}

#[derive(Clone, Copy)]
pub struct Vitals {
    sbp: u32,
    dbp: u32,
    hr: u32,
    rr: u32,
    temp10: u32,
}

// moved to settings.rs
#[derive(Clone, Copy)]
pub struct LaunchPoints {
    medical_focus: (i32, i32),
    medical_login: (i32, i32),
}

#[derive(Clone, Copy)]
pub struct SimpleDate {
    year: i32,
    month: u32,
    day: u32,
}

#[derive(Clone, Copy)]
pub struct CourseCreateSpec {
    parent: &'static str,
    template: &'static str,
    day_offset: u32,
    clock: &'static str,
    superior_kind: Option<SuperiorKind>,
    document_title: CourseDocumentTitle,
}

#[derive(Clone, Copy)]
pub enum SuperiorKind {
    Attending,
    Chief,
}

#[derive(Clone, Copy)]
pub enum CourseDocumentTitle {
    Default,
    PostopDayOneSurgeon,
    Fixed(&'static str),
}

#[derive(Clone, Copy)]
pub enum CourseBatchKind {
    Preop,
    Postop,
}

const PREOP_COURSE_SPECS: [CourseCreateSpec; 9] = [
    CourseCreateSpec {
        parent: "入院记录",
        template: "神经外科入院记录二",
        day_offset: 0,
        clock: "21:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "首次病程记录（神经外科）",
        day_offset: 0,
        clock: "21:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "首次上级医师查房记录",
        day_offset: 1,
        clock: "08:00:00",
        superior_kind: Some(SuperiorKind::Attending),
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "首次上级医师查房记录",
        day_offset: 2,
        clock: "08:00:00",
        superior_kind: Some(SuperiorKind::Chief),
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "日常病程记录",
        day_offset: 3,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "讨论记录",
        template: "术前讨论（通用）",
        day_offset: 1,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "讨论记录",
        template: "术前小结",
        day_offset: 1,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "出院记录",
        template: "出院记录-新（神外）",
        day_offset: 5,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "诊断证明",
        template: "诊断证明（外科）",
        day_offset: 5,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
];

const POSTOP_COURSE_SPECS: [CourseCreateSpec; 4] = [
    CourseCreateSpec {
        parent: "病程记录",
        template: "术后首次病程记录",
        day_offset: 0,
        clock: "20:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Default,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "术后第1日术者查房记录",
        day_offset: 1,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::PostopDayOneSurgeon,
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "术后第23日查房记录",
        day_offset: 2,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Fixed("术后第2日查房记录"),
    },
    CourseCreateSpec {
        parent: "病程记录",
        template: "术后第23日查房记录",
        day_offset: 3,
        clock: "08:00:00",
        superior_kind: None,
        document_title: CourseDocumentTitle::Fixed("术后第3日查房记录"),
    },
];

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
pub struct DrawItemStruct {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: Hwnd,
    hdc: Hdc,
    rc_item: Rect,
    item_data: usize,
}

#[repr(C)]
pub struct WndClassW {
    style: u32,
    lpfn_wnd_proc: extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: isize,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
pub struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: Wparam,
    l_param: Lparam,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
    _padding: [usize; 4],
}

#[repr(C)]
pub struct Input {
    input_type: u32,
    u: InputUnion,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KbdllHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
pub struct InitCommonControlsEx {
    size: u32,
    classes: u32,
}

#[repr(C)]
#[derive(Default)]
pub struct WinSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
pub struct NotifyIconDataW {
    cb_size: u32,
    hwnd: Hwnd,
    id: u32,
    flags: u32,
    callback_message: u32,
    icon: isize,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid_item: [u8; 16],
    balloon_icon: isize,
}

#[repr(C)]
pub struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: Hwnd,
    h_instance: Hinstance,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: Lparam,
    lpfn_hook: *mut std::ffi::c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[repr(C)]
pub struct BrowseInfoW {
    hwnd_owner: Hwnd,
    pidl_root: isize,
    psz_display_name: *mut u16,
    lpsz_title: *const u16,
    flags: u32,
    callback: *mut std::ffi::c_void,
    l_param: Lparam,
    image: i32,
}

#[link(name = "user32")]
extern "system" {
    fn AppendMenuW(menu: Hmenu, flags: u32, item: usize, text: *const u16) -> i32;
    fn AttachThreadInput(id_attach: u32, id_attach_to: u32, attach: i32) -> i32;
    fn BringWindowToTop(hwnd: Hwnd) -> i32;
    fn CallNextHookEx(hhk: Hhook, n_code: i32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn CheckMenuItem(menu: Hmenu, item: u32, check: u32) -> u32;
    fn CreatePopupMenu() -> Hmenu;
    fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut std::ffi::c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    fn DestroyMenu(menu: Hmenu) -> i32;
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> Hwnd;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, msg_filter_min: u32, msg_filter_max: u32) -> i32;
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    fn GetClientRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetGUIThreadInfo(thread: u32, info: *mut GuiThreadInfo) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn GetWindowThreadProcessId(hwnd: Hwnd, process_id: *mut u32) -> u32;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn LoadImageW(
        h_instance: Hinstance,
        name: *const u16,
        image_type: u32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> isize;
    fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, typ: u32) -> i32;
    fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
    fn OpenClipboard(hwnd_new_owner: Hwnd) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(format: u32) -> isize;
    fn IsClipboardFormatAvailable(format: u32) -> i32;
    fn MoveWindow(hwnd: Hwnd, x: i32, y: i32, n_width: i32, n_height: i32, repaint: i32) -> i32;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> i32;
    fn PostQuitMessage(exit_code: i32);
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn SendMessageW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn SetActiveWindow(hwnd: Hwnd) -> Hwnd;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
    fn SetClassLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn SetWindowPos(
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn SetWindowRgn(hwnd: Hwnd, region: isize, redraw: i32) -> i32;
    fn SetTimer(
        hwnd: Hwnd,
        id_event: usize,
        elapse: u32,
        timer_func: *mut std::ffi::c_void,
    ) -> usize;
    fn SetWindowsHookExW(
        id_hook: i32,
        lpfn: extern "system" fn(i32, Wparam, Lparam) -> Lresult,
        hmod: Hinstance,
        dw_thread_id: u32,
    ) -> Hhook;
    fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn ShowWindow(hwnd: Hwnd, cmd_show: i32) -> i32;
    fn TrackPopupMenu(
        menu: Hmenu,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Hwnd,
        rect: *const Rect,
    ) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn KillTimer(hwnd: Hwnd, id_event: usize) -> i32;
    fn UnhookWindowsHookEx(hhk: Hhook) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
    fn SHBrowseForFolderW(info: *mut BrowseInfoW) -> isize;
    fn SHGetPathFromIDListW(item: isize, path: *mut u16) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GlobalLock(memory: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(memory: isize) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(memory: *mut std::ffi::c_void);
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(init: *const InitCommonControlsEx) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(open_file_name: *mut OpenFileNameW) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn CreatePen(style: i32, width: i32, color: u32) -> isize;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn SetBkColor(hdc: Hdc, color: u32) -> u32;
    fn DeleteObject(ho: isize) -> i32;
    fn DrawTextW(
        hdc: Hdc,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    fn Ellipse(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
    fn GetStockObject(i: i32) -> isize;
    fn LineTo(hdc: Hdc, x: i32, y: i32) -> i32;
    fn MoveToEx(hdc: Hdc, x: i32, y: i32, old_point: *mut Point) -> i32;
    fn RoundRect(
        hdc: Hdc,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn CreateRoundRectRgn(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> isize;
    fn SelectObject(hdc: Hdc, object: isize) -> isize;
    fn BeginPaint(hwnd: Hwnd, paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, paint: *const PaintStruct) -> i32;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        attribute: u32,
        value: *const std::ffi::c_void,
        size: u32,
    ) -> i32;
}

const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_EX_STATICEDGE: u32 = 0x00020000;
const WS_EX_APPWINDOW: u32 = 0x00040000;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
const WS_POPUP: u32 = 0x80000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_GROUP: u32 = 0x00020000;
const WS_VSCROLL: u32 = 0x00200000;
const BS_OWNERDRAW: u32 = 0x0000000B;
const SS_ICON: u32 = 0x00000003;
const SS_OWNERDRAW: u32 = 0x0000000D;
const LBS_NOTIFY: u32 = 0x00000001;
const LBS_NOINTEGRALHEIGHT: u32 = 0x00000100;
const ES_LEFT: u32 = 0x00000000;
const ES_MULTILINE: u32 = 0x00000004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_WANTRETURN: u32 = 0x1000;
const ICC_DATE_CLASSES: u32 = 0x00000100;
const GDT_VALID: Wparam = 0;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_DRAWITEM: u32 = 0x002B;
const WM_SIZE: u32 = 0x0005;
const WM_MOVE: u32 = 0x0003;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_TIMER: u32 = 0x0113;
const WM_CTLCOLORMSGBOX: u32 = 0x0132;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_CTLCOLORLISTBOX: u32 = 0x0134;
const WM_CTLCOLORBTN: u32 = 0x0135;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_COMMAND: u32 = 0x0111;
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_PAINT: u32 = 0x000F;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_TRAY_ICON: u32 = 0x8001;
const WM_SCREENSHOT_START: u32 = 0x8002;
const WM_GETTEXT: u32 = 0x000D;
const WM_GETTEXTLENGTH: u32 = 0x000E;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETFONT: u32 = 0x0030;
const EM_SETMARGINS: u32 = 0x00D3;
const EC_LEFTMARGIN: u32 = 0x0001;
const EC_RIGHTMARGIN: u32 = 0x0002;
const WM_SETICON: u32 = 0x0080;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BM_CLICK: u32 = 0x00F5;
const STM_SETICON: u32 = 0x0170;
const DTM_GETSYSTEMTIME: u32 = 0x1001;
const DTM_SETSYSTEMTIME: u32 = 0x1002;
const DTM_SETFORMATW: u32 = 0x1032;
const LB_ADDSTRING: u32 = 0x0180;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const LB_GETTEXT: u32 = 0x0189;
const LB_GETTEXTLEN: u32 = 0x018A;
const LB_FINDSTRINGEXACT: u32 = 0x01A2;
const LBN_SELCHANGE: u16 = 1;
const BST_CHECKED: Lresult = 1;
const SIZE_MINIMIZED: Wparam = 1;
const WH_KEYBOARD_LL: i32 = 13;
const HC_ACTION: i32 = 0;
const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;
const KEYEVENTF_SCANCODE: u32 = 0x0008;
const IDC_ARROW: *const u16 = 32512usize as *const u16;
const MB_OK: u32 = 0x00000000;
const MB_ICONWARNING: u32 = 0x00000030;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;
const VK_RCONTROL: u32 = 0xA3;
const VK_RMENU: u32 = 0xA5;
const VK_LCONTROL: u32 = 0xA2;
const VK_LMENU: u32 = 0xA4;
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
const VK_V: u32 = 0x56;
const VK_A: u32 = 0x41;
const VK_INSERT: u32 = 0x2D;
const VK_F1: u32 = 0x70;
const VK_F2: u32 = 0x71;
const CF_UNICODETEXT: u32 = 13;
const MAPVK_VK_TO_VSC: u32 = 0;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const TIMER_DOCK: usize = 30;
const DOCK_EDGE_RIGHT: i32 = 0;
const DOCK_EDGE_TOP: i32 = 1;
const DOCK_PEEK_W: i32 = 40;
const DOCK_HOT_ZONE: i32 = 16;
const DOCK_TAIL_H: i32 = 142;
const DOCK_HANDLE_W: i32 = 44;
const DOCK_HANDLE_H: i32 = 142;
const DOCK_ANIM_MIN_STEP: i32 = 1;
const DOCK_ANIM_MAX_STEP: i32 = 34;
const TRAY_ICON_ID: u32 = 1;
const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 0x00000001;
const NIF_ICON: u32 = 0x00000002;
const NIF_TIP: u32 = 0x00000004;
const NIF_SHOWTIP: u32 = 0x00000080;
const NOTIFYICON_VERSION_4: u32 = 4;
const MF_STRING: u32 = 0x00000000;
const MF_CHECKED: u32 = 0x00000008;
const MF_SEPARATOR: u32 = 0x00000800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const GWL_STYLE: i32 = -16;
const GWL_EXSTYLE: i32 = -20;
const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;
const HWND_TOP: Hwnd = 0;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const GCLP_HBRBACKGROUND: i32 = -10;
const ODS_SELECTED: u32 = 0x0001;
const ODS_CHECKED: u32 = 0x0008;
const ODS_FOCUS: u32 = 0x0010;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_WORDBREAK: u32 = 0x0010;
const DT_SINGLELINE: u32 = 0x0020;
const TRANSPARENT: i32 = 1;
const NULL_PEN: i32 = 8;
const PS_SOLID: i32 = 0;
const IMAGE_ICON: u32 = 1;
const ICON_SMALL: Wparam = 0;
const ICON_BIG: Wparam = 1;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;
const DWMWCP_ROUND: i32 = 2;
const CREATE_NO_WINDOW: u32 = 0x08000000;
const OFN_FILEMUSTEXIST: u32 = 0x00001000;
const OFN_PATHMUSTEXIST: u32 = 0x00000800;
const OFN_NOCHANGEDIR: u32 = 0x00000008;
const BIF_RETURNONLYFSDIRS: u32 = 0x00000001;
const BIF_NEWDIALOGSTYLE: u32 = 0x00000040;

fn main() {
    if std::env::args().any(|arg| arg == "--init-disease-templates") {
        ensure_editable_text_files();
        return;
    }
    if std::env::args().any(|arg| arg == "--cleanup-old-exes") {
        cleanup_old_executables();
        return;
    }
    unsafe {
        let common_controls = InitCommonControlsEx {
            size: size_of::<InitCommonControlsEx>() as u32,
            classes: ICC_DATE_CLASSES,
        };
        InitCommonControlsEx(&common_controls);
        let h_instance = GetModuleHandleW(null());
        let app_icon = LoadImageW(h_instance, 1usize as *const u16, IMAGE_ICON, 32, 32, 0);
        let class_name = wide(APP_CLASS);
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: app_icon,
            h_cursor: LoadCursorW(0, IDC_ARROW),
            hbr_background: 6,
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        RegisterClassW(&wc);
        close_previous_instance();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_APPWINDOW,
            class_name.as_ptr(),
            wide(APP_TITLE).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | 0x02000000,
            DEFAULT_WINDOW_X,
            DEFAULT_WINDOW_Y,
            DEFAULT_WINDOW_W,
            DEFAULT_WINDOW_H,
            0,
            0,
            h_instance,
            null_mut(),
        );

        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);

        let mut msg: Msg = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn register_selection_popup_class(h_instance: Hinstance) {
    let class_name = wide(SELECTION_POPUP_CLASS);
    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: selection_popup_proc,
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

extern "system" fn selection_popup_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe {
        match msg {
            WM_COMMAND => {
                if APP.hwnd != 0 {
                    SendMessageW(APP.hwnd, WM_COMMAND, w_param, l_param);
                }
                0
            }
            WM_DRAWITEM => {
                if APP.hwnd != 0 {
                    SendMessageW(APP.hwnd, WM_DRAWITEM, w_param, l_param);
                }
                1
            }
            WM_CTLCOLORLISTBOX => {
                apply_popup_theme_to_dc(w_param as Hdc);
                theme_popup_brush() as Lresult
            }
            WM_CTLCOLORSTATIC => {
                apply_popup_theme_to_dc(w_param as Hdc);
                theme_popup_brush() as Lresult
            }
            WM_ERASEBKGND => {
                let mut rect = Rect::default();
                GetClientRect(hwnd, &mut rect);
                let brush = CreateSolidBrush(theme_popup_bg_color());
                FillRect(w_param as Hdc, &rect, brush);
                DeleteObject(brush);
                1
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
}

extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    unsafe {
        match msg {
            WM_CREATE => {
                APP.hwnd = hwnd;
                let h_instance = GetModuleHandleW(null());
                let icon_big = LoadImageW(h_instance, 1usize as *const u16, IMAGE_ICON, 32, 32, 0);
                let icon_small =
                    LoadImageW(h_instance, 1usize as *const u16, IMAGE_ICON, 16, 16, 0);
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_big);
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_small);
                MAIN_FONT = create_font(15, FW_NORMAL);
                TITLE_FONT = create_font(19, FW_SEMIBOLD);
                BUTTON_FONT = create_font(14, FW_NORMAL);
                NOTE_FONT = create_font(12, FW_NORMAL);
                DAY_BRUSH = CreateSolidBrush(rgb(246, 248, 250));
                NIGHT_BRUSH = CreateSolidBrush(rgb(27, 30, 34));
                DAY_CONTROL_BRUSH = CreateSolidBrush(rgb(237, 242, 247));
                NIGHT_CONTROL_BRUSH = CreateSolidBrush(rgb(45, 50, 56));
                DAY_POPUP_BRUSH = CreateSolidBrush(rgb(250, 252, 255));
                NIGHT_POPUP_BRUSH = CreateSolidBrush(rgb(35, 39, 44));
                register_selection_popup_class(h_instance);
                register_settings_window_class(h_instance);
                register_dock_handle_class(h_instance);
                screenshot::register_class(h_instance);
                ensure_editable_text_files();
                create_controls(hwnd);
                set_taskbar_visible(TASKBAR_VISIBLE.load(Ordering::SeqCst), false);
                add_tray_icon(hwnd, icon_small);
                if DOCK_ENABLED.load(Ordering::SeqCst) {
                    dock_to_edge(true);
                } else {
                    update_dock_button();
                }
                SetTimer(hwnd, TIMER_DOCK, 40, null_mut());
                KEYBOARD_HOOK = SetWindowsHookExW(WH_KEYBOARD_LL, keyboard_proc, 0, 0);
                if KEYBOARD_HOOK == 0 {
                    set_status("请把光标放在书写病程的第一个字之前。右Ctrl+右Alt监听失败。");
                } else {
                    set_status("请把光标放在书写病程的第一个字之前。右Ctrl+右Alt可停止。");
                }
                0
            }
            WM_START_CLIPBOARD_TYPING => {
                start_clipboard_typing_flow();
                0
            }
            0x0006 => {
                if loword(w_param as u32) != 0 { remember_input_window(l_param); }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_COMMAND => {
                let id = loword(w_param as u32) as i32;
                let code = hiword(w_param as u32);
                if id == ID_DISEASE_LIST && code == LBN_SELCHANGE {
                    DISEASE_DROPDOWN_OPEN.store(false, Ordering::SeqCst);
                    show_disease_dropdown(false);
                    set_status("已选择疾病；后续可接入疾病占位符。");
                    return 0;
                }
                if l_param as Hwnd == APP.superior_list && code == LBN_SELCHANGE {
                    if let Some(name) = selected_listbox_text(APP.superior_list) {
                        let target = SUPERIOR_TARGET.load(Ordering::SeqCst);
                        set_superior_button_text(target, &name, false);
                        suspend_docking_after_selection();
                        SUPERIOR_PANEL_OPEN.store(false, Ordering::SeqCst);
                        show_superior_panel(false);
                        save_settings(&read_settings_from_ui());
                        set_status(&format!(
                            "已选择{}：{}。",
                            if target == 0 {
                                "主治上级"
                            } else {
                                "主任上级"
                            },
                            name
                        ));
                    }
                    return 0;
                }
                handle_command(id);
                0
            }
            WM_TRAY_ICON => {
                let event = loword(l_param as u32) as u32;
                if event == WM_LBUTTONDBLCLK {
                    restore_main_window();
                } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                    show_tray_menu();
                }
                0
            }
            screenshot::WM_SCREENSHOT_DONE => {
                handle_screenshot_result();
                0
            }
            WM_SCREENSHOT_START => {
                start_screenshot_capture();
                0
            }
            WM_CONTEXTMENU => {
                let target = w_param as Hwnd;
                if let Some(index) = api_doc_index_from_hwnd(target) {
                    API_CONTEXT_DOC_INDEX.store(index as i32, Ordering::SeqCst);
                    show_api_doc_context_menu(index);
                    return 0;
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_DRAWITEM => {
                let draw = l_param as *const DrawItemStruct;
                if !draw.is_null() && (*draw).ctl_id as i32 == ID_STATUS {
                    draw_status_panel(&*draw);
                } else {
                    draw_owner_button(draw);
                }
                1
            }
            WM_PAINT => {
                if DOCK_REGION_HIDDEN.load(Ordering::SeqCst) {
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
                    return 0;
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_ERASEBKGND => {
                let mut rect = Rect::default();
                GetClientRect(hwnd, &mut rect);
                FillRect(w_param as Hdc, &rect, theme_brush());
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
            WM_CTLCOLORMSGBOX | WM_CTLCOLORBTN => {
                apply_theme_to_dc(w_param as Hdc);
                theme_brush() as Lresult
            }
            WM_SIZE => {
                if w_param == SIZE_MINIMIZED {
                    minimize_to_tray();
                    return 0;
                }
                layout_footer(hwnd);
                sync_search_panel_position();
                0
            }
            WM_MOVE => {
                sync_search_panel_position();
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                if DOCK_ENABLED.load(Ordering::SeqCst) {
                    sync_dock_to_current_display();
                }
                0
            }
            WM_TIMER => {
                if w_param == TIMER_DOCK {
                    update_dock_state();
                    return 0;
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_DESTROY => {
                hide_search_panel();
                save_settings(&read_settings_from_ui());
                STOP_TYPING.store(true, Ordering::SeqCst);
                KillTimer(hwnd, TIMER_DOCK);
                remove_tray_icon(hwnd);
                if KEYBOARD_HOOK != 0 {
                    UnhookWindowsHookEx(KEYBOARD_HOOK);
                    KEYBOARD_HOOK = 0;
                }
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
}

unsafe fn register_settings_window_class(h_instance: Hinstance) {
    let class_name = wide(SETTINGS_WINDOW_CLASS);
    let wc = WndClassW {
        style: 0,
        lpfn_wnd_proc: settings_window_proc,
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

extern "system" fn settings_window_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: Wparam,
    l_param: Lparam,
) -> Lresult {
    unsafe {
        match msg {
            WM_CREATE => {
                SETTINGS_DIALOG.hwnd = hwnd;
                create_settings_controls(hwnd);
                0
            }
            WM_COMMAND => {
                let id = loword(w_param as u32) as i32;
                handle_settings_command(id);
                0
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                apply_control_theme_to_dc(w_param as Hdc);
                theme_control_brush() as Lresult
            }
            WM_CTLCOLORSTATIC => {
                apply_static_theme_to_dc(w_param as Hdc, l_param as Hwnd);
                theme_brush() as Lresult
            }
            WM_DRAWITEM => {
                draw_owner_button(l_param as *const DrawItemStruct);
                1
            }
            WM_ERASEBKGND => {
                let mut rect = Rect::default();
                GetClientRect(hwnd, &mut rect);
                FillRect(w_param as Hdc, &rect, theme_brush());
                1
            }
            WM_CLOSE => {
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            WM_DESTROY => {
                SETTINGS_DIALOG.hwnd = 0;
                SETTINGS_DIALOG.medical_path = 0;
                SETTINGS_DIALOG.order_path = 0;
                SETTINGS_DIALOG.clinical_res_1080 = 0;
                SETTINGS_DIALOG.clinical_res_2160 = 0;
                SETTINGS_DIALOG.screenshot_none = 0;
                SETTINGS_DIALOG.screenshot_png = 0;
                SETTINGS_DIALOG.screenshot_jpg = 0;
                SETTINGS_DIALOG.screenshot_folder = 0;
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }
}

// moved to controls.rs
// moved to settings.rs
// moved to pages.rs
// moved to tray.rs
// moved to dock.rs
// moved to selection.rs
// moved to theme.rs
unsafe fn handle_command(id: i32) {
    match id {
        ID_SEARCH_PANEL => {
            toggle_lab_search_panel();
            return;
        }
        ID_SETTINGS_OPEN_MAIN => {
            show_settings_window();
            return;
        }
        ID_CLEANUP_RUNNING_APPS => {
            start_cleanup_running_apps();
            return;
        }
        ID_TAB_TEMPLATES => {
            show_template_page(true);
            set_status("请把光标放在书写病程的第一个字之前。");
            return;
        }
        ID_TAB_SHORTCUTS => {
            show_template_page(false);
            set_status("快捷操作已就绪。");
            return;
        }
        ID_TAB_INFO => {
            show_info_page();
            set_status("信息查询已就绪。");
            return;
        }
        ID_TAB_API => {
            if load_settings().api_mode_enabled {
                show_api_page();
                set_status("API 模式已打开：可整理患者口语化描述。");
            } else {
                set_status("请先在托盘右键设置中打开 API 模式。");
            }
            return;
        }
        ID_API_SEND => {
            let patient = get_window_text(APP.api_patient);
            let description = get_window_text(APP.api_description);
            let prompt = get_window_text(APP.api_template_prompt);
            let _request_preview = format!(
                "patient={}; description={}; prompt={}",
                patient.trim(),
                description.trim(),
                prompt.trim()
            );
            API_DOC_GENERATED_MASK.store((1u32 << API_DOC_COUNT) - 1, Ordering::SeqCst);
            refresh_api_doc_rows();
            set_status("已模拟生成全部 API 模板；右键模板行可写回病历系统。");
            return;
        }
        ID_API_TYPE_RESULT => {
            let index = API_CONTEXT_DOC_INDEX.load(Ordering::SeqCst);
            if index < 0 {
                set_status("请先单击或右键选择一个模板。");
                return;
            }
            writeback_api_doc(index as usize);
            return;
        }
        ID_API_PATIENT_NEW => {
            SetWindowTextW(APP.api_patient, wide("新患者").as_ptr());
            SetWindowTextW(APP.api_description, wide("").as_ptr());
            reset_api_patient_workspace();
            SetFocus(APP.api_patient);
            set_status("已新建患者；请粘贴口语化病例描述。");
            return;
        }
        ID_API_PATIENT_ADD => {
            set_status("已保留当前患者信息；患者库持久化下一步接入。");
            return;
        }
        ID_API_PATIENT_DELETE => {
            SetWindowTextW(APP.api_patient, wide("").as_ptr());
            SetWindowTextW(APP.api_description, wide("").as_ptr());
            reset_api_patient_workspace();
            set_status("已清空当前患者。");
            return;
        }
        id if (ID_API_DOC_BASE..ID_API_DOC_BASE + API_DOC_COUNT as i32).contains(&id) => {
            let index = (id - ID_API_DOC_BASE) as usize;
            API_CONTEXT_DOC_INDEX.store(index as i32, Ordering::SeqCst);
            set_status(&format!("已选择 API 模板：{}", API_DOC_NAMES[index]));
            return;
        }
        ID_DISEASE_TOGGLE => {
            let show = !DISEASE_DROPDOWN_OPEN.load(Ordering::SeqCst);
            DISEASE_DROPDOWN_OPEN.store(show, Ordering::SeqCst);
            show_disease_dropdown(show);
            set_status(if show {
                "已展开疾病列表；单击一项后自动收起。"
            } else {
                "已收起疾病列表。"
            });
            return;
        }
        ID_THEME_TOGGLE => {
            let dark = !DARK_THEME.load(Ordering::SeqCst);
            set_theme(dark);
            save_settings(&read_settings_from_ui());
            set_status(if dark {
                "已切换为夜间灰色皮肤。"
            } else {
                "已切换为日间白色皮肤。"
            });
            return;
        }
        ID_DOCK_TOGGLE => {
            let enabled = !DOCK_ENABLED.load(Ordering::SeqCst);
            set_dock_enabled(enabled);
            save_settings(&read_settings_from_ui());
            set_status(if enabled {
                "已进入吸附模式：靠右或靠顶会自动隐藏，鼠标靠近边缘会弹出。"
            } else {
                "已关闭吸附模式：窗口可自由拖动，不再自动收回。"
            });
            return;
        }
        ID_STARTUP_CHECK => {
            let enabled = toggle_checkbox(ID_STARTUP_CHECK, APP.startup_check);
            let ok = set_startup_enabled(enabled);
            save_settings(&read_settings_from_ui());
            set_status(if ok {
                if enabled {
                    "已开启开机自启动。"
                } else {
                    "已关闭开机自启动。"
                }
            } else {
                "开机自启动设置失败。"
            });
            return;
        }
        ID_CLIPBOARD_AUTO => {
            let enabled = toggle_checkbox(ID_CLIPBOARD_AUTO, APP.clipboard_auto);
            update_feature_toggle_text(ID_CLIPBOARD_AUTO, enabled);
            save_settings(&read_settings_from_ui());
            set_status(if enabled {
                "剪贴板自动输入已开启；按 Ctrl+Alt+V 逐字输入。"
            } else {
                "剪贴板自动输入已关闭。"
            });
            return;
        }
        ID_SCREENSHOT_HOTKEY => {
            let enabled = toggle_checkbox(ID_SCREENSHOT_HOTKEY, APP.screenshot_hotkey);
            update_feature_toggle_text(ID_SCREENSHOT_HOTKEY, enabled);
            save_settings(&read_settings_from_ui());
            set_status(if enabled {
                "区域截图已开启；按 Alt+A 框选截图。"
            } else {
                "区域截图已关闭。"
            });
            return;
        }
        ID_SHORTCUT_MEDICAL_LAUNCH => {
            let settings = read_settings_from_ui();
            save_settings(&settings);
            queue_open_program_flow(
                settings.username,
                settings.password,
                OpenLaunchTarget::Medical,
            );
            return;
        }
        ID_SHORTCUT_ORDER_LAUNCH => {
            let settings = read_settings_from_ui();
            save_settings(&settings);
            queue_open_program_flow(
                settings.username,
                settings.password,
                OpenLaunchTarget::Order,
            );
            return;
        }
        ID_SHORTCUT_REMOTE_SIGN => {
            let settings = read_settings_from_ui();
            save_settings(&settings);
            start_remote_sign_flow(settings);
            return;
        }
        ID_SHORTCUT_VT => {
            start_clinical_path_flow();
            return;
        }
        ID_SHORTCUT_CLINICAL_CONTINUE => {
            start_clinical_path_continuous_flow();
            return;
        }
        ID_SHORTCUT_SAVE_ORDER => {
            let enabled = toggle_checkbox(ID_SHORTCUT_SAVE_ORDER, APP.save_order_hotkey);
            update_feature_toggle_text(ID_SHORTCUT_SAVE_ORDER, enabled);
            save_settings(&read_settings_from_ui());
            set_status(if enabled {
                "医嘱快捷保存已开启；按 Insert 执行。"
            } else {
                "医嘱快捷保存已关闭。"
            });
            return;
        }
        ID_ACCOUNT_QUERY => {
            toggle_staff_search_panel();
            return;
        }
        ID_PHONE_QUERY => {
            toggle_phone_search_panel();
            return;
        }
        ID_ACCOUNT_DIALOG_CLOSE => {
            ShowWindow(APP.account_popup, 0);
            set_status("账号查询已关闭。");
            return;
        }
        ID_NURSING_LAUNCH => {
            let account = generated_nursing_account();
            save_settings(&read_settings_from_ui());
            start_nursing_flow(account);
            return;
        }
        ID_WARD_BUILDING => {
            let next = (selected_ward_building_index() + 1) % WARD_BUILDINGS.len();
            set_ward_selection(next, selected_ward_floor());
            let account = generated_nursing_account();
            save_settings(&read_settings_from_ui());
            set_status(&format!("远卓账号/密码：{}", account));
            return;
        }
        ID_WARD_FLOOR => {
            let floor = selected_ward_floor();
            let next = if floor >= 10 { 2 } else { floor + 1 };
            set_ward_selection(selected_ward_building_index(), next);
            let account = generated_nursing_account();
            save_settings(&read_settings_from_ui());
            set_status(&format!("远卓账号/密码：{}", account));
            return;
        }
        ID_ATTENDING_SUPERIOR => {
            toggle_superior_selector(0);
            return;
        }
        ID_CHIEF_SUPERIOR => {
            toggle_superior_selector(1);
            return;
        }
        ID_SHORTCUT_CREATE_ALL => {
            let base_time = course_base_datetime(APP.create_all_base_time);
            let settings = read_settings_from_ui();
            let attending = settings.attending_superior.clone();
            let chief = settings.chief_superior.clone();
            save_settings(&settings);
            start_create_courses_flow(CourseBatchKind::Preop, base_time, attending, chief);
            return;
        }
        ID_SHORTCUT_CREATE_POSTOP => {
            let surgery_time = course_base_datetime(APP.postop_base_time);
            let settings = read_settings_from_ui();
            let attending = settings.attending_superior.clone();
            let chief = settings.chief_superior.clone();
            save_settings(&settings);
            start_create_courses_flow(CourseBatchKind::Postop, surgery_time, attending, chief);
            return;
        }
        _ => {}
    }

    if let Some(button) = BUTTONS.iter().find(|t| t.id == id) {
        if CLIPBOARD_TYPING_RUNNING.load(Ordering::SeqCst) {
            set_status("剪贴板内容正在输入，请先停止。");
            return;
        }
        if TEMPLATE_TYPING_RUNNING.swap(true, Ordering::SeqCst) {
            set_status("已有模板正在等待或输入，请先停止。");
            return;
        }
        remember_input_window(GetForegroundWindow());
        let original_target = TypingTarget {
            window: LAST_INPUT_WINDOW.load(Ordering::SeqCst),
            focus: LAST_INPUT_FOCUS.load(Ordering::SeqCst),
        };
        let options = read_options();
        let disease_index = selected_disease_index();
        let job = prepare_job(*button, options, disease_index);
        STOP_TYPING.store(false, Ordering::SeqCst);
        let start_delay_ms = INPUT_START_DELAY_MS.load(Ordering::SeqCst);
        if reminder_enabled() {
            set_status("请把光标放在书写病程的第一个字之前。");
            MessageBoxW(
                APP.hwnd,
                wide(&format!("点击确定后 {} 秒开始输入。请将光标放在书写病程的第一个字之前；程序也会尝试恢复原输入框。右Ctrl+右Alt可停止。", start_delay_ms / 1000)).as_ptr(),
                wide("准备模拟输入").as_ptr(),
                MB_OK,
            );
        } else {
            set_status(&format!("{} 秒后开始；将恢复输入框焦点。", start_delay_ms / 1000));
        }
        thread::spawn(move || {
            sleep_interruptible(start_delay_ms);
            if !STOP_TYPING.load(Ordering::SeqCst) {
                let target = input_target(GetForegroundWindow()).unwrap_or(original_target);
                if restore_clipboard_target_window(target) {
                    run_job(job);
                } else {
                    set_status("无法恢复输入框焦点，请重新放置光标后重试。");
                }
            }
            TEMPLATE_TYPING_RUNNING.store(false, Ordering::SeqCst);
        });
        return;
    }

    match id {
        ID_STOP => {
            STOP_TYPING.store(true, Ordering::SeqCst);
            set_status("已请求停止输入");
        }
        ID_SKIP_REMINDER => {
            toggle_checkbox(ID_SKIP_REMINDER, APP.skip_reminder);
            save_settings(&read_settings_from_ui());
            set_status("设置已保存。");
        }
        ID_HTN | ID_DM | ID_FAST_HR | ID_SEVERE => {
            let control = match id {
                ID_HTN => APP.htn,
                ID_DM => APP.dm,
                ID_FAST_HR => APP.fast_hr,
                _ => APP.severe,
            };
            toggle_checkbox(id, control);
            set_status("选项已更新。点击模板按钮开始输入。");
        }
        _ => {}
    }
}

fn checkbox_bit(id: i32) -> u32 {
    match id {
        ID_HTN => 1 << 0,
        ID_DM => 1 << 1,
        ID_FAST_HR => 1 << 2,
        ID_SEVERE => 1 << 3,
        ID_SKIP_REMINDER => 1 << 4,
        ID_STARTUP_CHECK => 1 << 5,
        ID_CLIPBOARD_AUTO => 1 << 6,
        ID_SHORTCUT_SAVE_ORDER => 1 << 7,
        ID_SETTINGS_ALT_F4 => 1 << 8,
        ID_SETTINGS_ALT_F4_NO => 1 << 9,
        ID_SETTINGS_AUTO_REMOTE_SIGN => 1 << 10,
        ID_SETTINGS_RES_1080 => 1 << 11,
        ID_SETTINGS_RES_2160 => 1 << 12,
        ID_SETTINGS_SPEED_1080_1 => 1 << 13,
        ID_SETTINGS_SPEED_1080_2 => 1 << 14,
        ID_SETTINGS_SPEED_1080_3 => 1 << 15,
        ID_SETTINGS_SPEED_1080_4 => 1 << 16,
        ID_SETTINGS_SPEED_1080_5 => 1 << 17,
        ID_SETTINGS_SPEED_2160_1 => 1 << 18,
        ID_SETTINGS_SPEED_2160_2 => 1 << 19,
        ID_SETTINGS_SPEED_2160_3 => 1 << 20,
        ID_SETTINGS_SPEED_2160_4 => 1 << 21,
        ID_SETTINGS_SPEED_2160_5 => 1 << 22,
        ID_SCREENSHOT_HOTKEY => 1 << 23,
        ID_SETTINGS_SCREENSHOT_NONE => 1 << 24,
        ID_SETTINGS_SCREENSHOT_PNG => 1 << 25,
        ID_SETTINGS_SCREENSHOT_JPG => 1 << 26,
        _ => 0,
    }
}

fn checkbox_checked(id: i32) -> bool {
    let bit = checkbox_bit(id);
    bit != 0 && CHECKBOX_STATES.load(Ordering::SeqCst) & bit != 0
}

unsafe fn set_checkbox(id: i32, control: Hwnd, checked: bool) {
    let bit = checkbox_bit(id);
    if checked {
        CHECKBOX_STATES.fetch_or(bit, Ordering::SeqCst);
    } else {
        CHECKBOX_STATES.fetch_and(!bit, Ordering::SeqCst);
    }
    InvalidateRect(control, null(), 1);
}

unsafe fn toggle_checkbox(id: i32, control: Hwnd) -> bool {
    let checked = checkbox_checked(id);
    let next = !checked;
    set_checkbox(id, control, next);
    next
}

// moved to settings.rs
unsafe fn update_feature_toggle_text(id: i32, enabled: bool) {
    let (control, title, shortcut) = if id == ID_SHORTCUT_SAVE_ORDER {
        (APP.save_order_hotkey, "医嘱快捷保存", "Insert")
    } else if id == ID_SCREENSHOT_HOTKEY {
        (APP.screenshot_hotkey, "区域截图", "Alt+A")
    } else {
        (APP.clipboard_auto, "剪贴板自动输入", "Ctrl+Alt+V")
    };
    if control != 0 {
        SetWindowTextW(
            control,
            wide(&format!(
                "{} · {}\n{}",
                title,
                if enabled { "已开启" } else { "已关闭" },
                shortcut
            ))
            .as_ptr(),
        );
        InvalidateRect(control, null(), 1);
    }
}

unsafe fn reminder_enabled() -> bool {
    !checkbox_checked(ID_SKIP_REMINDER)
}

// moved to settings.rs
unsafe fn current_window_bounds() -> (i32, i32, i32, i32) {
    let mut rect = Rect::default();
    if APP.hwnd != 0 && GetWindowRect(APP.hwnd, &mut rect) != 0 {
        (
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        )
    } else {
        (120, 80, 326, 680)
    }
}

unsafe fn set_date_picker_value(control: Hwnd, value: &str) {
    let parts = parse_datetime_parts(value)
        .map(|parts| [parts[0], parts[1], parts[2]])
        .or_else(|| parse_date_parts(value));
    let Some([year, month, day]) = parts else {
        return;
    };
    let mut system_time = WinSystemTime {
        year: year as u16,
        month: month as u16,
        day: day as u16,
        ..Default::default()
    };
    SendMessageW(
        control,
        DTM_SETSYSTEMTIME,
        GDT_VALID,
        &mut system_time as *mut WinSystemTime as Lparam,
    );
}

unsafe fn get_date_picker_value(control: Hwnd) -> String {
    let mut system_time = WinSystemTime::default();
    let result = SendMessageW(
        control,
        DTM_GETSYSTEMTIME,
        0,
        &mut system_time as *mut WinSystemTime as Lparam,
    );
    if result == GDT_VALID as Lresult {
        format!(
            "{:04}-{:02}-{:02}",
            system_time.year, system_time.month, system_time.day
        )
    } else {
        default_create_all_base_time()
            .split_whitespace()
            .next()
            .unwrap_or("2026-01-01")
            .to_string()
    }
}

unsafe fn course_base_datetime(control: Hwnd) -> String {
    format!("{} 20:00:00", get_date_picker_value(control))
}

unsafe fn get_window_text(hwnd: Hwnd) -> String {
    let len = SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0) as usize;
    let mut buf = vec![0u16; len + 1];
    SendMessageW(hwnd, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as Lparam);
    String::from_utf16_lossy(&buf[..len])
}

// moved to settings.rs
// moved to text.rs
// moved to text.rs
// moved to flows.rs
// moved to system.rs
// moved to emr.rs
// moved to input.rs
// moved to emr.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_button_ids_cover_query_entries() {
        assert!(is_toggle_button_id(ID_ACCOUNT_QUERY));
        assert!(is_toggle_button_id(ID_SEARCH_PANEL));
        assert!(!is_toggle_button_id(ID_TAB_INFO));
    }

    #[test]
    fn typing_delay_accepts_zero_and_rejects_invalid_values() {
        assert_eq!(parse_input_start_delay("0"), Ok(0));
        assert_eq!(parse_input_start_delay(" 3 "), Ok(3000));
        assert_eq!(parse_input_start_delay("60"), Ok(60_000));
        for value in ["", "-1", "61", "1.5", "abc", "18446744073709551616"] {
            assert!(parse_input_start_delay(value).is_err());
        }
    }

    #[test]
    fn clinical_path_speed_has_five_steps_and_independent_profiles() {
        assert_eq!(
            (1..=5).map(clinical_path_speed_percent).collect::<Vec<_>>(),
            vec![70, 85, 100, 115, 130]
        );
        assert_eq!(scaled_clinical_path_delay(1_000, 3), 1_000);
        assert!(scaled_clinical_path_delay(1_000, 1) > 1_000);
        assert!(scaled_clinical_path_delay(1_000, 5) < 1_000);
        assert_eq!(clinical_path_speed_for_profile(0, 2, 5), 2);
        assert_eq!(clinical_path_speed_for_profile(1, 2, 5), 5);
        assert_eq!(normalized_clinical_speed_level(0), 3);
        assert_eq!(normalized_clinical_speed_level(6), 3);
    }

    #[test]
    fn screenshot_save_format_defaults_to_clipboard_only() {
        assert_eq!(normalized_screenshot_format(""), "none");
        assert_eq!(normalized_screenshot_format("PNG"), "png");
        assert_eq!(normalized_screenshot_format("jpeg"), "jpg");
        assert_eq!(normalized_screenshot_format("bmp"), "none");
    }

    #[test]
    fn clinical_loop_count_supports_two_digits_without_becoming_unlimited() {
        assert_eq!(parse_clinical_loop_count("11").unwrap(), Some(11));
        assert_eq!(parse_clinical_loop_count(" 99 ").unwrap(), Some(99));
        assert_eq!(parse_clinical_loop_count("").unwrap(), None);
        assert!(parse_clinical_loop_count("0").is_err());
        assert!(parse_clinical_loop_count("100").is_err());
        assert!(parse_clinical_loop_count("abc").is_err());
        assert_eq!(normalized_loop_count_text("11"), "11");
    }

    #[test]
    fn superior_selector_is_available_on_template_page() {
        assert!(superior_panel_should_show(true, true));
        assert!(!superior_panel_should_show(true, false));
        assert!(!superior_panel_should_show(false, true));
    }

    #[test]
    fn queued_login_uses_credentials_from_each_click() {
        let mut queue = OpenProgramQueue::new();
        assert!(queue.enqueue(
            OpenLaunchTarget::Medical,
            LoginCredentials {
                username: "first-user".into(),
                password: "first-password".into(),
            }
        ));
        let (_, first) = queue.take_batch().unwrap();
        assert_eq!(first.unwrap().username, "first-user");
        assert!(!queue.enqueue(
            OpenLaunchTarget::Order,
            LoginCredentials {
                username: "updated-user".into(),
                password: "updated-password".into(),
            }
        ));
        let (order, medical) = queue.take_batch().unwrap();
        let order = order.unwrap();
        assert_eq!(order.username, "updated-user");
        assert_eq!(order.password, "updated-password");
        assert!(medical.is_none());
        assert!(queue.take_batch().is_none());
        assert!(queue.enqueue(
            OpenLaunchTarget::Medical,
            LoginCredentials {
                username: "third-user".into(),
                password: String::new(),
            }
        ));
    }

    #[test]
    fn repeated_pending_login_replaces_old_credentials_and_cancel_clears_jobs() {
        let mut queue = OpenProgramQueue::new();
        for name in ["old", "new"] {
            queue.enqueue(
                OpenLaunchTarget::Order,
                LoginCredentials {
                    username: name.into(),
                    password: format!("{name}-password"),
                },
            );
        }
        let (order, _) = queue.take_batch().unwrap();
        let order = order.unwrap();
        assert_eq!(order.username, "new");
        assert_eq!(order.password, "new-password");
        queue.enqueue(OpenLaunchTarget::Medical, order);
        queue.cancel();
        assert!(queue.take_batch().is_none());
        assert!(!queue.running);
    }

    #[test]
    fn signature_response_reads_complete_line_and_rejects_invalid_replies() {
        let mut success = &b"OK signature launcher started\r\n"[..];
        assert_eq!(
            read_signature_response(&mut success).unwrap(),
            "OK signature launcher started"
        );
        let mut invalid = &b"OKAY invalid\n"[..];
        assert!(read_signature_response(&mut invalid).is_err());
        let mut empty = &b""[..];
        assert!(read_signature_response(&mut empty).is_err());
        let excessive = vec![b'a'; 513];
        assert!(read_signature_response(&mut excessive.as_slice()).is_err());
    }

    #[test]
    fn course_schedule_matches_requested_offsets_and_times() {
        let preop_schedule: Vec<(u32, &str)> = PREOP_COURSE_SPECS
            .iter()
            .map(|spec| (spec.day_offset, spec.clock))
            .collect();
        assert_eq!(
            preop_schedule,
            vec![
                (0, "21:00:00"),
                (0, "21:00:00"),
                (1, "08:00:00"),
                (2, "08:00:00"),
                (3, "08:00:00"),
                (1, "08:00:00"),
                (1, "08:00:00"),
                (5, "08:00:00"),
                (5, "08:00:00"),
            ]
        );
        let postop_offsets: Vec<u32> = POSTOP_COURSE_SPECS
            .iter()
            .map(|spec| spec.day_offset)
            .collect();
        let postop_clocks: Vec<&str> = POSTOP_COURSE_SPECS.iter().map(|spec| spec.clock).collect();
        assert_eq!(postop_offsets, vec![0, 1, 2, 3]);
        assert_eq!(
            postop_clocks,
            vec!["20:00:00", "08:00:00", "08:00:00", "08:00:00"]
        );
        assert_eq!(PREOP_COURSE_SPECS.len(), 9);
        assert_eq!(POSTOP_COURSE_SPECS.len(), 4);
        assert_eq!(PREOP_COURSE_SPECS[0].template, "神经外科入院记录二");
        assert_eq!(discharge_certificate_diagnosis_marker(), " ");
        assert!(matches!(
            PREOP_COURSE_SPECS[2].superior_kind,
            Some(SuperiorKind::Attending)
        ));
        assert!(matches!(
            PREOP_COURSE_SPECS[3].superior_kind,
            Some(SuperiorKind::Chief)
        ));
        assert_eq!(PREOP_COURSE_SPECS[5].parent, "讨论记录");
        assert_eq!(PREOP_COURSE_SPECS[6].parent, "讨论记录");
    }

    #[test]
    fn dock_hot_zone_is_limited_to_the_docked_window_span() {
        let window = Rect {
            left: 1906,
            top: 180,
            right: 2218,
            bottom: 1070,
        };
        assert!(cursor_in_dock_hot_zone(
            DOCK_EDGE_RIGHT,
            Point { x: 1919, y: 620 },
            window,
            1920
        ));
        assert!(!cursor_in_dock_hot_zone(
            DOCK_EDGE_RIGHT,
            Point { x: 1919, y: 200 },
            window,
            1920
        ));
        assert!(!cursor_in_dock_hot_zone(
            DOCK_EDGE_RIGHT,
            Point { x: 1919, y: 1000 },
            window,
            1920
        ));

        let top_window = Rect {
            left: 420,
            top: -876,
            right: 746,
            bottom: 14,
        };
        assert!(cursor_in_dock_hot_zone(
            DOCK_EDGE_TOP,
            Point { x: 500, y: 2 },
            top_window,
            1920
        ));
        assert!(!cursor_in_dock_hot_zone(
            DOCK_EDGE_TOP,
            Point { x: 40, y: 2 },
            top_window,
            1920
        ));
    }

    #[test]
    fn empty_launch_path_uses_default_value() {
        assert_eq!(
            setting_or_default("  ", default_medical_system_path()),
            default_medical_system_path()
        );
        assert_eq!(setting_or_default("D:\\app.exe", "fallback"), "D:\\app.exe");
    }

    #[test]
    fn postop_titles_use_chief_and_split_day_two_and_three() {
        let config = CreateCoursesConfig {
            attending_superior: "张东".to_string(),
            chief_superior: "裴傲".to_string(),
        };
        assert_eq!(
            resolve_course_document_title(POSTOP_COURSE_SPECS[1], &config).as_deref(),
            Some("术后第1日裴傲术者查房记录")
        );
        assert_eq!(
            resolve_course_document_title(POSTOP_COURSE_SPECS[2], &config).as_deref(),
            Some("术后第2日查房记录")
        );
        assert_eq!(
            resolve_course_document_title(POSTOP_COURSE_SPECS[3], &config).as_deref(),
            Some("术后第3日查房记录")
        );
        for spec in &POSTOP_COURSE_SPECS {
            assert!(spec.superior_kind.is_none());
        }
    }

    #[test]
    fn document_title_uses_leftmost_edit_on_bottom_row() {
        let rects = [
            Rect {
                left: 10,
                top: 80,
                right: 190,
                bottom: 104,
            },
            Rect {
                left: 120,
                top: 500,
                right: 340,
                bottom: 524,
            },
            Rect {
                left: 540,
                top: 501,
                right: 670,
                bottom: 525,
            },
            Rect {
                left: 710,
                top: 501,
                right: 810,
                bottom: 525,
            },
        ];
        assert_eq!(document_title_candidate_index(&rects), Some(1));
    }

    #[test]
    fn add_days_handles_month_boundary() {
        let result = add_days(
            SimpleDate {
                year: 2026,
                month: 7,
                day: 30,
            },
            5,
        );
        assert_eq!((result.year, result.month, result.day), (2026, 8, 4));
    }

    #[test]
    fn emr_window_title_match_is_not_tied_to_login_name() {
        assert!(is_emr_window_title("裴傲-嘉和电子病历平台V6.0"));
        assert!(is_emr_window_title("卢盛华  -  嘉禾电子病历平台 V6.0.3"));
        assert!(is_emr_window_title("神经外科电子病历平台 v6"));
        assert!(!is_emr_window_title("模板列表"));
        assert!(!is_emr_window_title("神外小助手"));
    }

    #[test]
    fn datetime_control_values_are_parsed_for_verification() {
        assert_eq!(
            parse_datetime_parts("2026-07-17 18:28:41"),
            Some([2026, 7, 17, 18, 28, 41])
        );
        assert_eq!(
            parse_datetime_parts("时间：2026年7月18日 8时00分00秒"),
            Some([2026, 7, 18, 8, 0, 0])
        );
        assert_eq!(parse_datetime_parts("2026年7月18日"), None);
        assert_eq!(parse_date_parts("2026年7月17日"), Some([2026, 7, 17]));
    }

    #[test]
    fn clinical_path_2160_script_preserves_recorded_actions() {
        let script = String::from_utf8_lossy(include_bytes!("../scripts/临床路径2160p.Q"));
        assert_eq!(
            script
                .lines()
                .filter(|line| line.starts_with("LeftClick"))
                .count(),
            48
        );
        assert_eq!(
            script
                .lines()
                .filter(|line| line.starts_with("KeyPress"))
                .count(),
            14
        );
        assert_eq!(
            script
                .lines()
                .filter(|line| line.starts_with("MoveTo"))
                .count(),
            48
        );
        assert!(!script.contains("LeftDown"));
        assert!(!script.contains("LeftUp"));
        assert!(script.contains("MoveTo 1144, 1006"));
        assert!(script.contains("MoveTo 1593, 455"));
    }

    #[test]
    fn superior_popup_stays_on_screen_and_opens_up_when_needed() {
        let anchor = Rect {
            left: 1800,
            top: 780,
            right: 1910,
            bottom: 812,
        };
        assert_eq!(
            selection_popup_origin(anchor, 1920, 1080, 270, 326),
            (1640, 450)
        );

        let upper_anchor = Rect {
            left: 100,
            top: 100,
            right: 232,
            bottom: 132,
        };
        assert_eq!(
            selection_popup_origin(upper_anchor, 1920, 1080, 270, 326),
            (100, 136)
        );
    }
}

// moved to input.rs
// moved to text.rs
// moved to input.rs
unsafe fn set_status(text: &str) {
    SetWindowTextW(APP.status, wide(text).as_ptr());
    InvalidateRect(APP.status, null(), 1);
}

unsafe fn apply_font(hwnd: Hwnd, font: Hfont) {
    if hwnd != 0 && font != 0 {
        SendMessageW(hwnd, WM_SETFONT, font as Wparam, 1);
    }
}

// Shared toggle-button plumbing. A toggle button is a push button that opens
// a companion panel; clicking it again closes the panel and removes the
// emphasis. New panel buttons only need to be added here.
pub fn is_toggle_button_id(id: i32) -> bool {
    matches!(
        id,
        ID_ACCOUNT_QUERY | ID_SEARCH_PANEL | ID_PHONE_QUERY
    )
}

pub unsafe fn register_toggle_button(id: i32, hwnd: Hwnd) {
    if hwnd == 0 {
        return;
    }
    for index in 0..TOGGLE_BUTTON_COUNT {
        if TOGGLE_BUTTON_IDS[index] == id {
            TOGGLE_BUTTON_HWNS[index] = hwnd;
            return;
        }
    }
    if TOGGLE_BUTTON_COUNT < TOGGLE_BUTTON_LIMIT {
        TOGGLE_BUTTON_IDS[TOGGLE_BUTTON_COUNT] = id;
        TOGGLE_BUTTON_HWNS[TOGGLE_BUTTON_COUNT] = hwnd;
        TOGGLE_BUTTON_COUNT += 1;
    }
}

unsafe fn toggle_button_hwnd(id: i32) -> Hwnd {
    for index in 0..TOGGLE_BUTTON_COUNT {
        if TOGGLE_BUTTON_IDS[index] == id {
            return TOGGLE_BUTTON_HWNS[index];
        }
    }
    0
}

pub unsafe fn set_toggle_active(id: i32, active: bool) {
    if active {
        TOGGLE_ACTIVE_ID.store(id, Ordering::SeqCst);
    } else if TOGGLE_ACTIVE_ID.load(Ordering::SeqCst) == id {
        TOGGLE_ACTIVE_ID.store(0, Ordering::SeqCst);
    }
    let hwnd = toggle_button_hwnd(id);
    if hwnd != 0 {
        InvalidateRect(hwnd, null(), 1);
        UpdateWindow(hwnd);
    }
}

unsafe fn start_screenshot_capture() {
    let settings = load_settings();
    let folder = if settings.screenshot_save_folder.trim().is_empty() {
        default_screenshot_folder()
    } else {
        PathBuf::from(settings.screenshot_save_folder.trim())
    };
    DOCK_SUSPEND_UNTIL_MS.store(u64::MAX, Ordering::SeqCst);
    let options = screenshot::CaptureOptions {
        owner: APP.hwnd,
        save_format: normalized_screenshot_format(&settings.screenshot_save_format).to_string(),
        save_folder: folder,
    };
    match screenshot::begin(options) {
        Ok(()) => set_status("拖动鼠标框选截图区域；Esc 或右键取消。"),
        Err(error) => {
            DOCK_SUSPEND_UNTIL_MS.store(0, Ordering::SeqCst);
            set_status(&format!("区域截图失败：{}", error));
        }
    }
}

unsafe fn handle_screenshot_result() {
    DOCK_SUSPEND_UNTIL_MS.store(0, Ordering::SeqCst);
    match screenshot::take_result() {
        Some(Ok(screenshot::CaptureOutcome::ClipboardOnly)) => set_status("截图已复制到剪贴板。"),
        Some(Ok(screenshot::CaptureOutcome::Saved(path))) => {
            set_status(&format!("截图已复制并保存：{}", path.display()))
        }
        Some(Ok(screenshot::CaptureOutcome::Cancelled)) => set_status("已取消截图。"),
        Some(Err(error)) => set_status(&format!("区域截图失败：{}", error)),
        None => {}
    }
}

// Keep all template-entry waits at the same 2x cadence without affecting app launch automation.
fn template_sleep(ms: u64) {
    sleep_interruptible((ms / 2).max(1));
}

unsafe fn create_font(height: i32, weight: i32) -> Hfont {
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        0,
        0,
        CLEARTYPE_QUALITY,
        0,
        wide("Microsoft YaHei UI").as_ptr(),
    )
}

// moved to input.rs

fn loword(value: u32) -> u16 {
    (value & 0xffff) as u16
}

fn hiword(value: u32) -> u16 {
    ((value >> 16) & 0xffff) as u16
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(once(0)).collect()
}

fn wide_double_null(parts: &[&str]) -> Vec<u16> {
    let mut output = Vec::new();
    for part in parts {
        output.extend(OsStr::new(part).encode_wide());
        output.push(0);
    }
    output.push(0);
    output
}
