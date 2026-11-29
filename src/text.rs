use super::*;

// extracted from main.rs lines 5371-5613
pub fn parse_base_date(value: &str) -> Result<SimpleDate, String> {
    let date_text = value
        .trim()
        .split_whitespace()
        .next()
        .ok_or_else(|| "请输入YYYY-MM-DD HH:MM:SS".to_string())?;
    let parts: Vec<&str> = date_text.split('-').collect();
    if parts.len() != 3 {
        return Err("请输入YYYY-MM-DD HH:MM:SS".to_string());
    }
    let date = SimpleDate {
        year: parts[0].parse().map_err(|_| "年份无效".to_string())?,
        month: parts[1].parse().map_err(|_| "月份无效".to_string())?,
        day: parts[2].parse().map_err(|_| "日期无效".to_string())?,
    };
    if date.year < 2000
        || date.year > 2100
        || date.month == 0
        || date.month > 12
        || date.day == 0
        || date.day > days_in_month(date.year, date.month)
    {
        return Err("日期超出有效范围".to_string());
    }
    Ok(date)
}

pub fn parse_base_datetime(value: &str) -> Result<(SimpleDate, String), String> {
    let date = parse_base_date(value)?;
    let parts =
        parse_datetime_parts(value).ok_or_else(|| "请输入完整的YYYY-MM-DD HH:MM:SS".to_string())?;
    Ok((
        date,
        format!("{:02}:{:02}:{:02}", parts[3], parts[4], parts[5]),
    ))
}

pub fn add_days(mut date: SimpleDate, days: u32) -> SimpleDate {
    for _ in 0..days {
        date.day += 1;
        if date.day > days_in_month(date.year, date.month) {
            date.day = 1;
            date.month += 1;
            if date.month > 12 {
                date.month = 1;
                date.year += 1;
            }
        }
    }
    date
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => 0,
    }
}

pub fn date_from_unix_days(days: i64) -> SimpleDate {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    }
    .div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    SimpleDate {
        year: year as i32,
        month: month as u32,
        day: day as u32,
    }
}

pub fn disease_placeholder_path() -> PathBuf {
    editable_text_path("disease_placeholders.txt")
}

pub fn editable_text_path(relative: impl AsRef<Path>) -> PathBuf {
    editable_text_root().join(relative.as_ref())
}

pub fn editable_text_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside_exe = dir.join(EDITABLE_TEXT_FOLDER);
            let project_root = dir.join("..").join("..").join(EDITABLE_TEXT_FOLDER);
            if project_root.exists() {
                return project_root;
            }
            if beside_exe.exists() {
                return beside_exe;
            }
            return beside_exe;
        }
    }
    PathBuf::from(EDITABLE_TEXT_FOLDER)
}

pub fn ensure_editable_text_files() {
    let files = [
        (
            "create_courses_config.txt",
            include_str!("../可修改文本/create_courses_config.txt"),
        ),
        (
            "disease_placeholders.txt",
            include_str!("../可修改文本/disease_placeholders.txt"),
        ),
        ("短语集.txt", include_str!("../可修改文本/短语集.txt")),
        ("固定文本.txt", include_str!("../可修改文本/固定文本.txt")),
        (
            "项目检索索引.csv",
            include_str!("../可修改文本/项目检索索引.csv"),
        ),
        (
            "人员名单.csv",
            include_str!("../可修改文本/人员名单.csv"),
        ),
        (
            "院内电话.csv",
            include_str!("../可修改文本/院内电话.csv"),
        ),
        (
            "病程模板/director_round.txt",
            include_str!("../可修改文本/病程模板/director_round.txt"),
        ),
        (
            "病程模板/discharge_certificate.txt",
            include_str!("../可修改文本/病程模板/discharge_certificate.txt"),
        ),
        (
            "病程模板/discharge_record.txt",
            include_str!("../可修改文本/病程模板/discharge_record.txt"),
        ),
        (
            "病程模板/first_visit.txt",
            include_str!("../可修改文本/病程模板/first_visit.txt"),
        ),
        (
            "病程模板/post_op_daily.txt",
            include_str!("../可修改文本/病程模板/post_op_daily.txt"),
        ),
        (
            "病程模板/post_op_first.txt",
            include_str!("../可修改文本/病程模板/post_op_first.txt"),
        ),
        (
            "病程模板/preop_summary.txt",
            include_str!("../可修改文本/病程模板/preop_summary.txt"),
        ),
        (
            "病程模板/senior_round.txt",
            include_str!("../可修改文本/病程模板/senior_round.txt"),
        ),
    ];
    for (relative, content) in files {
        let path = editable_text_path(relative);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, content);
    }
    ensure_disease_template_files();
}

pub fn ensure_disease_template_files() {
    let phrases = load_phrases();
    let fixed_texts = load_fixed_texts();
    for (disease_index, disease) in DISEASE_ITEMS.iter().enumerate() {
        let legacy = load_legacy_disease_placeholders(disease_index);
        for source in DISEASE_TEMPLATE_SOURCES {
            let path = disease_template_path(disease, source);
            if path.exists() {
                continue;
            }
            let base = fs::read_to_string(template_path(source)).unwrap_or_default();
            let mut text = String::from("# 可修改病程内容\n# 方括号内为字段名称；直接修改字段下方文字即可。\n\n[模板正文]\n");
            text.push_str(&base);
            text.push_str("\n\n[鉴别诊断]\n");
            text.push_str(&legacy.differential);
            text.push_str("\n\n[诊疗计划]\n");
            text.push_str(&legacy.treatment_plan);
            text.push_str("\n\n[上级医师指示]\n");
            text.push_str(&legacy.senior_instruction);
            text.push_str("\n\n[查体]\n");
            text.push_str(&legacy.exam);

            for key in template_field_keys(source) {
                let value = fixed_texts
                    .get(*key)
                    .or_else(|| phrases.get(*key))
                    .map(String::as_str)
                    .unwrap_or_default();
                text.push_str("\n\n[");
                text.push_str(key);
                text.push_str("]\n");
                text.push_str(value);
            }

            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, text);
        }
    }
}

pub fn template_field_keys(source: &str) -> &'static [&'static str] {
    match source {
        "first_visit.txt" => &[
            "first_course_type",
            "first_course_differential_fallback",
            "first_course_plan_fallback",
        ],
        "senior_round.txt" => &[
            "bq2", "zs2", "jws1", "ct2", "jc2", "td2", "zd2", "yb2", "jh2",
        ],
        "post_op_daily.txt" => &["sh4", "post_daily_status", "ct3", "jc3", "sh5"],
        "post_senior_first.txt" => &[
            "post_senior_summary",
            "post_senior_complaint",
            "post_senior_exam",
            "post_senior_tests",
            "post_senior_plan",
        ],
        "preop_discussion.txt" => &[
            "preop_anesthesia",
            "preop_history",
            "preop_attending_speech",
            "preop_chief_speech",
            "preop_conclusion",
        ],
        "discharge_certificate.txt" => &["discharge_advice_default"],
        _ => &[],
    }
}


// extracted from main.rs lines 5614-6054
pub unsafe fn read_options() -> Options {
    Options {
        hypertension: checkbox_checked(ID_HTN),
        diabetes: checkbox_checked(ID_DM),
        fast_hr: checkbox_checked(ID_FAST_HR),
        severe: checkbox_checked(ID_SEVERE),
    }
}

pub enum InputJob {
    Text(String),
    Flow {
        kind: FlowKind,
        options: Options,
        disease_index: usize,
    },
}

pub fn prepare_job(button: ButtonDef, options: Options, disease_index: usize) -> InputJob {
    match button.action {
        ButtonAction::Template(file) => {
            let template = load_disease_template(disease_index, file);
            InputJob::Text(render_template(&template, options))
        }
        ButtonAction::Flow(kind) => InputJob::Flow {
            kind,
            options,
            disease_index,
        },
    }
}

pub fn run_job(job: InputJob) {
    match job {
        InputJob::Text(text) => type_text(&text),
        InputJob::Flow {
            kind,
            options,
            disease_index,
        } => run_builtin_flow(kind, options, disease_index),
    }
}

pub fn load_template(file: &str) -> String {
    fs::read_to_string(template_path(file)).unwrap_or_else(|_| format!("未找到模板文件：{}", file))
}

pub fn template_path(file: &str) -> PathBuf {
    editable_text_path(PathBuf::from(TEMPLATE_TEXT_FOLDER).join(file))
}

pub fn disease_template_file_name(file: &str) -> &'static str {
    match file {
        "first_visit.txt" => "首次病程.txt",
        "senior_round.txt" => "首次查房.txt",
        "director_round.txt" => "主任查房.txt",
        "preop_summary.txt" => "术前小结.txt",
        "preop_discussion.txt" => "术前讨论.txt",
        "post_op_first.txt" => "术后首程.txt",
        "post_senior_first.txt" => "术后首次上级查房.txt",
        "post_op_daily.txt" => "术后日常.txt",
        "discharge_certificate.txt" => "诊断证明.txt",
        "discharge_record.txt" => "出院记录.txt",
        _ => "未分类模板.txt",
    }
}

pub const DISEASE_TEMPLATE_SOURCES: [&str; 10] = [
    "first_visit.txt",
    "senior_round.txt",
    "director_round.txt",
    "preop_summary.txt",
    "preop_discussion.txt",
    "post_op_first.txt",
    "post_senior_first.txt",
    "post_op_daily.txt",
    "discharge_certificate.txt",
    "discharge_record.txt",
];

pub fn disease_template_path(disease: &str, file: &str) -> PathBuf {
    editable_text_path(
        PathBuf::from(DISEASE_TEMPLATE_FOLDER)
            .join(disease)
            .join(disease_template_file_name(file)),
    )
}

pub fn parse_bracketed_fields(text: &str) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    let mut current: Option<String> = None;
    let mut value = String::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
            if let Some(key) = current.take() {
                fields.insert(key, value.trim().to_string());
                value.clear();
            }
            current = Some(trimmed[1..trimmed.len() - 1].trim().to_string());
        } else if current.is_some() {
            value.push_str(line);
            value.push('\n');
        }
    }
    if let Some(key) = current {
        fields.insert(key, value.trim().to_string());
    }
    fields
}

pub fn load_disease_template_fields(disease_index: usize, file: &str) -> HashMap<String, String> {
    let disease = DISEASE_ITEMS[disease_index.min(DISEASE_ITEMS.len() - 1)];
    fs::read_to_string(disease_template_path(disease, file))
        .map(|text| parse_bracketed_fields(&text))
        .unwrap_or_default()
}

pub fn load_disease_template(disease_index: usize, file: &str) -> String {
    let fields = load_disease_template_fields(disease_index, file);
    fields
        .get("模板正文")
        .cloned()
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| load_template(file))
}

pub fn field_or_fallback<'a>(
    fields: &'a HashMap<String, String>,
    key: &str,
    fallback: Option<&'a String>,
) -> Option<&'a str> {
    fields
        .get(key)
        .map(String::as_str)
        .filter(|text| !text.trim().is_empty())
        .or_else(|| {
            fallback
                .map(String::as_str)
                .filter(|text| !text.trim().is_empty())
        })
}

pub fn script_path(file: &str) -> PathBuf {
    asset_path("scripts", file)
}

pub fn asset_path(folder: &str, file: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside_exe = dir.join(folder).join(file);
            if beside_exe.exists() {
                return beside_exe;
            }
            let project_root = dir.join("..").join("..").join(folder).join(file);
            if project_root.exists() {
                return project_root;
            }
        }
    }
    PathBuf::from(folder).join(file)
}

pub fn load_phrases() -> HashMap<String, String> {
    let mut phrases = HashMap::new();
    let Ok(text) = fs::read_to_string(editable_text_path("短语集.txt")) else {
        return phrases;
    };

    let mut current_key: Option<String> = None;
    let mut current_value = String::new();

    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim_start().starts_with(';') || line.trim().is_empty() {
            continue;
        }

        if let Some((left, right)) = line.split_once('=') {
            if let Some(key) = current_key.take() {
                phrases.insert(key, current_value.trim_end().to_string());
                current_value.clear();
            }

            let Some((code, order)) = left.split_once(',') else {
                continue;
            };
            let key = format!("{}{}", code.trim(), order.trim()).to_lowercase();
            if right.is_empty() {
                current_key = Some(key);
            } else {
                phrases.insert(key, right.to_string());
            }
        } else if current_key.is_some() {
            current_value.push_str(line);
            current_value.push('\n');
        }
    }

    if let Some(key) = current_key {
        phrases.insert(key, current_value.trim_end().to_string());
    }

    phrases
}

pub fn load_fixed_texts() -> HashMap<String, String> {
    let Ok(text) = fs::read_to_string(editable_text_path("固定文本.txt")) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|raw| {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_string(), value.trim().replace("\\n", "\n")))
        })
        .collect()
}

#[derive(Default)]
pub struct DiseasePlaceholderSet {
    pub senior_instruction: String,
    pub exam: String,
    pub treatment_plan: String,
    pub differential: String,
}

#[derive(Clone, Copy)]
pub enum PlaceholderField {
    TreatmentPlan,
    Differential,
}

pub fn load_legacy_disease_placeholders(disease_index: usize) -> DiseasePlaceholderSet {
    let disease = DISEASE_ITEMS[disease_index.min(DISEASE_ITEMS.len() - 1)];
    let Ok(text) = fs::read_to_string(disease_placeholder_path()) else {
        return DiseasePlaceholderSet::default();
    };

    let mut in_section = false;
    let mut result = DiseasePlaceholderSet::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = &line[1..line.len() - 1] == disease;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "上级医师指示" => result.senior_instruction = value.trim().to_string(),
                "查体" => result.exam = value.trim().to_string(),
                "诊疗计划" => result.treatment_plan = value.trim().to_string(),
                "鉴别诊断" => result.differential = value.trim().to_string(),
                _ => {}
            }
        }
    }
    result
}

pub fn load_disease_placeholders(disease_index: usize, template_file: &str) -> DiseasePlaceholderSet {
    let legacy = load_legacy_disease_placeholders(disease_index);
    let fields = load_disease_template_fields(disease_index, template_file);
    DiseasePlaceholderSet {
        senior_instruction: field_or_fallback(
            &fields,
            "上级医师指示",
            Some(&legacy.senior_instruction),
        )
        .unwrap_or_default()
        .to_string(),
        exam: field_or_fallback(&fields, "查体", Some(&legacy.exam))
            .unwrap_or_default()
            .to_string(),
        treatment_plan: field_or_fallback(&fields, "诊疗计划", Some(&legacy.treatment_plan))
            .unwrap_or_default()
            .to_string(),
        differential: field_or_fallback(&fields, "鉴别诊断", Some(&legacy.differential))
            .unwrap_or_default()
            .to_string(),
    }
}

pub fn placeholder_text<'a>(
    placeholders: &'a DiseasePlaceholderSet,
    field: PlaceholderField,
) -> &'a str {
    match field {
        PlaceholderField::TreatmentPlan => &placeholders.treatment_plan,
        PlaceholderField::Differential => &placeholders.differential,
    }
}

#[derive(Clone, Copy)]
pub enum FlowStep {
    Delay(u64),
    Key(&'static str),
    RepeatKey(&'static str, usize),
    Editable(&'static str),
    Phrase(&'static str),
    Placeholder(PlaceholderField, &'static str),
    Vital(VitalField),
}

#[derive(Clone, Copy)]
pub enum VitalField {
    Sbp,
    Dbp,
    Hr,
    Rr,
    Temp,
}

pub const SENIOR_FIRST_FLOW: &[FlowStep] = &[
    FlowStep::Key("Tab"),
    FlowStep::Delay(300),
    FlowStep::Key("Enter"),
    FlowStep::Delay(500),
    FlowStep::Key("Down"),
    FlowStep::Delay(220),
    FlowStep::Key("Enter"),
    FlowStep::Delay(650),
    FlowStep::Vital(VitalField::Sbp),
    FlowStep::Vital(VitalField::Dbp),
    FlowStep::Vital(VitalField::Hr),
    FlowStep::Vital(VitalField::Rr),
    FlowStep::Vital(VitalField::Temp),
    FlowStep::Key("Tab"),
    FlowStep::Delay(450),
    FlowStep::Phrase("bq2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("zs2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("jws1"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("ct2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("jc2"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("td2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("zd2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("yb2"),
    FlowStep::Key("Tab"),
    FlowStep::Placeholder(PlaceholderField::Differential, ""),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Placeholder(PlaceholderField::TreatmentPlan, "jh2"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("yb2"),
    FlowStep::Key("Tab"),
];

pub const POST_DAILY_FLOW: &[FlowStep] = &[
    FlowStep::Key("Tab"),
    FlowStep::Delay(300),
    FlowStep::Phrase("sh4"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("post_daily_status"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Vital(VitalField::Temp),
    FlowStep::Vital(VitalField::Hr),
    FlowStep::Vital(VitalField::Rr),
    FlowStep::Vital(VitalField::Sbp),
    FlowStep::Vital(VitalField::Dbp),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("ct3"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("jc3"),
    FlowStep::Key("Tab"),
    FlowStep::Phrase("sh5"),
];

pub const POST_SENIOR_FIRST_FLOW: &[FlowStep] = &[
    FlowStep::Key("Tab"),
    FlowStep::Delay(260),
    FlowStep::Key("Tab"),
    FlowStep::Delay(260),
    FlowStep::Key("Enter"),
    FlowStep::Delay(360),
    FlowStep::Key("Down"),
    FlowStep::Delay(220),
    FlowStep::Key("Enter"),
    FlowStep::Delay(500),
    FlowStep::Vital(VitalField::Sbp),
    FlowStep::Vital(VitalField::Dbp),
    FlowStep::Vital(VitalField::Hr),
    FlowStep::Vital(VitalField::Rr),
    FlowStep::Vital(VitalField::Temp),
    FlowStep::Key("Tab"),
    FlowStep::Delay(320),
    FlowStep::Editable("post_senior_summary"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("post_senior_complaint"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("post_senior_exam"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("post_senior_tests"),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("post_senior_plan"),
];

pub const PREOP_DISCUSSION_FLOW: &[FlowStep] = &[
    FlowStep::Key("Tab"),
    FlowStep::Delay(240),
    FlowStep::RepeatKey("Enter", 2),
    FlowStep::Key("Tab"),
    FlowStep::Key("Tab"),
    FlowStep::RepeatKey("Enter", 2),
    FlowStep::RepeatKey("Tab", 6),
    FlowStep::Editable("preop_anesthesia"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("preop_history"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("preop_attending_speech"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("preop_chief_speech"),
    FlowStep::Key("Tab"),
    FlowStep::Editable("preop_conclusion"),
    FlowStep::RepeatKey("Delete", 15),
];


// extracted from main.rs lines 8963-9056
pub fn render_template(template: &str, options: Options) -> String {
    let vitals = random_vitals(options);
    let temp = format!("{}.{}", vitals.temp10 / 10, vitals.temp10 % 10);
    template
        .replace("{SBP}", &vitals.sbp.to_string())
        .replace("{DBP}", &vitals.dbp.to_string())
        .replace("{HR}", &vitals.hr.to_string())
        .replace("{RR}", &vitals.rr.to_string())
        .replace("{TEMP}", &temp)
        .replace("{CONDITIONS}", &condition_text(options))
}

pub fn condition_text(options: Options) -> String {
    let mut parts = Vec::new();
    if options.hypertension {
        parts.push("既往高血压，注意血压控制");
    }
    if options.diabetes {
        parts.push("合并糖尿病，注意血糖监测");
    }
    if options.fast_hr {
        parts.push("心率偏快，需动态观察");
    }
    if options.severe {
        parts.push("病情偏重，需严密监护");
    }
    if parts.is_empty() {
        "未勾选特殊情况".to_string()
    } else {
        parts.join("；")
    }
}

pub fn random_vitals(options: Options) -> Vitals {
    let mut rng = SimpleRng::new();
    let sbp = if options.hypertension {
        rng.range(150, 160)
    } else {
        rng.range(130, 140)
    };
    let dbp = if options.hypertension {
        rng.range(90, 100)
    } else {
        rng.range(75, 88)
    };
    let hr = if options.fast_hr {
        rng.range(105, 125)
    } else {
        rng.range(76, 96)
    };
    let rr = if options.severe {
        rng.range(22, 28)
    } else {
        rng.range(16, 20)
    };
    let temp10 = if options.severe {
        rng.range(373, 385)
    } else {
        rng.range(363, 371)
    };
    Vitals {
        sbp,
        dbp,
        hr,
        rr,
        temp10,
    }
}

pub struct SimpleRng {
    pub state: u64,
}

impl SimpleRng {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(88172645463393265);
        Self {
            state: nanos ^ 0x9E3779B97F4A7C15,
        }
    }

    fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state >> 32) as u32
    }

    fn range(&mut self, min: u32, max: u32) -> u32 {
        min + (self.next() % (max - min + 1))
    }
}


