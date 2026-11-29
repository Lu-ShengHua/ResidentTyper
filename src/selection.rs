use super::*;

// extracted from main.rs lines 3677-3843
pub unsafe fn selected_disease_index() -> usize {
    if APP.disease_list == 0 {
        0
    } else {
        let index = SendMessageW(APP.disease_list, LB_GETCURSEL, 0, 0);
        if index < 0 {
            0
        } else {
            (index as usize).min(DISEASE_ITEMS.len() - 1)
        }
    }
}

pub unsafe fn set_selected_disease(index: usize) {
    let index = index.min(DISEASE_ITEMS.len() - 1);
    if APP.disease_list != 0 {
        SendMessageW(APP.disease_list, LB_SETCURSEL, index, 0);
    }
    update_disease_button(DISEASE_DROPDOWN_OPEN.load(Ordering::SeqCst));
}

pub unsafe fn update_disease_button(open: bool) {
    let index = selected_disease_index();
    let arrow = if open { "▲" } else { "▼" };
    SetWindowTextW(
        APP.disease_toggle,
        wide(&format!("疾病：{} {}", DISEASE_ITEMS[index], arrow)).as_ptr(),
    );
}

pub unsafe fn toggle_superior_selector(target: i32) {
    let was_open = SUPERIOR_PANEL_OPEN.load(Ordering::SeqCst);
    let same_target = SUPERIOR_TARGET.load(Ordering::SeqCst) == target;
    let show = !was_open || !same_target;
    SUPERIOR_TARGET.store(target, Ordering::SeqCst);
    SUPERIOR_PANEL_OPEN.store(show, Ordering::SeqCst);

    if show {
        DOCK_SUSPEND_UNTIL_MS.store(0, Ordering::SeqCst);
        let name = selected_superior_name(target);
        select_listbox_text(APP.superior_list, &name);
        SetWindowTextW(
            APP.superior_header,
            wide(if target == 0 {
                "选择主治上级"
            } else {
                "选择主任上级"
            })
            .as_ptr(),
        );
    }
    set_superior_button_text(0, &selected_superior_name(0), show && target == 0);
    set_superior_button_text(1, &selected_superior_name(1), show && target == 1);
    show_superior_panel(show);
    set_status(if show {
        "已展开上级医师目录；单击姓名后自动收起。"
    } else {
        "已收起上级医师目录。"
    });
}

pub unsafe fn set_superior_button_text(target: i32, name: &str, open: bool) {
    let control = if target == 0 {
        APP.attending_superior
    } else {
        APP.chief_superior
    };
    let prefix = if target == 0 { "主治" } else { "主任" };
    let arrow = if open { "▲" } else { "▼" };
    SetWindowTextW(
        control,
        wide(&format!("{}：{} {}", prefix, name, arrow)).as_ptr(),
    );
    InvalidateRect(control, null(), 1);
}

pub unsafe fn selected_superior_name(target: i32) -> String {
    let control = if target == 0 {
        APP.attending_superior
    } else {
        APP.chief_superior
    };
    let text = get_window_text(control);
    text.split_once('：')
        .map(|(_, value)| value.trim().trim_end_matches(['▼', '▲']).trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "裴傲".to_string())
}

pub unsafe fn selected_listbox_text(listbox: Hwnd) -> Option<String> {
    let index = SendMessageW(listbox, LB_GETCURSEL, 0, 0);
    if index < 0 {
        return None;
    }
    let len = SendMessageW(listbox, LB_GETTEXTLEN, index as Wparam, 0);
    if len < 0 {
        return None;
    }
    let mut buffer = vec![0u16; len as usize + 1];
    SendMessageW(
        listbox,
        LB_GETTEXT,
        index as Wparam,
        buffer.as_mut_ptr() as Lparam,
    );
    let value = String::from_utf16_lossy(&buffer[..len as usize]);
    (!value.trim().is_empty()).then_some(value)
}

pub unsafe fn select_listbox_text(listbox: Hwnd, value: &str) {
    let value = wide(value);
    let index = SendMessageW(
        listbox,
        LB_FINDSTRINGEXACT,
        Wparam::MAX,
        value.as_ptr() as Lparam,
    );
    if index >= 0 {
        SendMessageW(listbox, LB_SETCURSEL, index as Wparam, 0);
    }
}

pub unsafe fn selected_ward_building_index() -> usize {
    let text = get_window_text(APP.ward_building);
    WARD_BUILDINGS
        .iter()
        .position(|building| text.contains(building))
        .unwrap_or(0)
}

pub unsafe fn selected_ward_floor() -> u32 {
    let text = get_window_text(APP.ward_floor);
    let digits: String = text.chars().filter(|ch| ch.is_ascii_digit()).collect();
    digits.parse::<u32>().unwrap_or(5).clamp(2, 10)
}

pub unsafe fn set_ward_selection(building_index: usize, floor: u32) {
    let building_index = if building_index >= 2 {
        building_index - 2
    } else {
        building_index
    };
    let building_index = building_index.min(WARD_BUILDINGS.len() - 1);
    let floor = floor.clamp(2, 10);
    if APP.ward_building != 0 {
        SetWindowTextW(
            APP.ward_building,
            wide(&format!("楼栋：{}", WARD_BUILDINGS[building_index])).as_ptr(),
        );
    }
    if APP.ward_floor != 0 {
        SetWindowTextW(APP.ward_floor, wide(&format!("{}楼", floor)).as_ptr());
    }
}

pub unsafe fn generated_nursing_account() -> String {
    let building_index = selected_ward_building_index();
    let floor = selected_ward_floor() as i32;
    let offset = match WARD_BUILDINGS[building_index] {
        "C" => -3,
        "D" => -2,
        _ => -3,
    };
    let value = ((floor * 2 + offset).max(0) * 100) as u32;
    format!("b{:04}", value)
}


