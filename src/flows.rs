use super::*;

// extracted from main.rs lines 6055-6420
pub fn run_builtin_flow(kind: FlowKind, options: Options, disease_index: usize) {
    if let FlowKind::FirstCourse = kind {
        run_first_course_flow(options, disease_index);
        return;
    }
    if let FlowKind::DischargeCertificate = kind {
        run_discharge_certificate_flow(disease_index);
        return;
    }

    let phrases = load_phrases();
    let fixed_texts = load_fixed_texts();
    let template_file = match kind {
        FlowKind::SeniorFirst => "senior_round.txt",
        FlowKind::PreopDiscussion => "preop_discussion.txt",
        FlowKind::PostSeniorFirst => "post_senior_first.txt",
        FlowKind::PostDaily => "post_op_daily.txt",
        _ => unreachable!(),
    };
    let template_fields = load_disease_template_fields(disease_index, template_file);
    let placeholders = load_disease_placeholders(disease_index, template_file);
    let vitals = random_vitals(options);
    let steps = match kind {
        FlowKind::FirstCourse => unreachable!(),
        FlowKind::SeniorFirst => SENIOR_FIRST_FLOW,
        FlowKind::PreopDiscussion => PREOP_DISCUSSION_FLOW,
        FlowKind::PostSeniorFirst => POST_SENIOR_FIRST_FLOW,
        FlowKind::PostDaily => POST_DAILY_FLOW,
        FlowKind::DischargeCertificate => unreachable!(),
    };

    for step in steps {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }

        match *step {
            FlowStep::Delay(ms) => template_sleep(ms),
            FlowStep::Key(key) => press_named_key(key),
            FlowStep::RepeatKey(key, count) => {
                for _ in 0..count {
                    press_named_key(key);
                    template_sleep(120);
                }
            }
            FlowStep::Editable(key) => {
                if let Some(text) = field_or_fallback(&template_fields, key, fixed_texts.get(key)) {
                    type_text(text);
                } else {
                    log_event(&format!("固定文本缺少键：{}", key));
                }
            }
            FlowStep::Phrase(code) => {
                if let Some(text) = field_or_fallback(&template_fields, code, phrases.get(code)) {
                    type_text(text);
                } else {
                    log_event(&format!("短语集缺少键：{}", code));
                }
            }
            FlowStep::Placeholder(field, fallback_phrase) => {
                let text = placeholder_text(&placeholders, field);
                if !text.is_empty() {
                    type_text(text);
                } else if !fallback_phrase.is_empty() {
                    if let Some(text) = phrases.get(fallback_phrase) {
                        type_text(text);
                    } else {
                        log_event(&format!("短语集缺少占位符回退键：{}", fallback_phrase));
                    }
                }
            }
            FlowStep::Vital(field) => enter_vital_field(vitals, field),
        }

        template_sleep(130);
    }
}

pub fn run_discharge_certificate_flow(disease_index: usize) {
    let advice = discharge_advice_text(disease_index);

    press_named_key("Tab");
    template_sleep(520);
    press_named_key("Enter");
    template_sleep(520);
    press_named_key("Enter");
    template_sleep(620);
    press_named_key("Down");
    template_sleep(420);
    type_text(discharge_certificate_diagnosis_marker());
    template_sleep(260);

    for _ in 0..3 {
        press_named_key("Down");
        template_sleep(180);
    }

    press_named_key("Enter");
    template_sleep(220);
    type_text(&advice);
    template_sleep(260);

    press_named_key("Right");
    template_sleep(180);
    press_shift_repeat_key("Down", 5);
    template_sleep(180);
    press_named_key("Delete");
    template_sleep(240);

    for _ in 0..4 {
        press_named_key("Tab");
        template_sleep(220);
        press_named_key("Enter");
        template_sleep(180);
        press_named_key("Enter");
        template_sleep(240);
    }

    press_named_key("Tab");
    template_sleep(220);
    press_named_key("Enter");
    template_sleep(180);
    press_named_key("Enter");
    template_sleep(240);
    press_named_key("Enter");
    template_sleep(180);
    press_named_key("Enter");
    template_sleep(240);
}

pub fn discharge_certificate_diagnosis_marker() -> &'static str {
    " "
}

pub fn run_first_course_flow(options: Options, disease_index: usize) {
    let vitals = random_vitals(options);
    let template_fields = load_disease_template_fields(disease_index, "first_visit.txt");
    let placeholders = load_disease_placeholders(disease_index, "first_visit.txt");
    let fixed_texts = load_fixed_texts();
    let differential_items = numbered_items(&placeholders.differential);
    let treatment_plan_items = numbered_items(&placeholders.treatment_plan);

    press_named_key("Tab");
    template_sleep(480);
    press_named_key("Enter");
    template_sleep(520);
    press_named_key("Down");
    template_sleep(220);
    press_named_key("Down");
    template_sleep(260);
    press_named_key("Enter");
    template_sleep(360);
    press_named_key("Tab");
    template_sleep(260);
    if let Some(text) = field_or_fallback(
        &template_fields,
        "first_course_type",
        fixed_texts.get("first_course_type"),
    ) {
        type_text(text);
    }
    template_sleep(260);

    press_named_key("Tab");
    template_sleep(240);
    type_text(&vital_text(vitals, VitalField::Temp));
    template_sleep(160);
    press_named_key("Tab");
    template_sleep(160);
    type_text(&vital_text(vitals, VitalField::Hr));
    template_sleep(160);
    press_named_key("Tab");
    template_sleep(160);
    type_text(&vital_text(vitals, VitalField::Rr));
    template_sleep(160);
    press_named_key("Tab");
    template_sleep(160);
    type_text(&vital_text(vitals, VitalField::Sbp));
    template_sleep(160);
    press_named_key("Tab");
    template_sleep(160);
    type_text(&vital_text(vitals, VitalField::Dbp));
    template_sleep(200);

    press_named_key("Tab");
    template_sleep(240);
    press_named_key("Up");
    template_sleep(160);
    press_named_key("Up");
    template_sleep(180);
    press_named_key("Enter");
    template_sleep(240);
    if differential_items.is_empty() {
        if let Some(text) = field_or_fallback(
            &template_fields,
            "first_course_differential_fallback",
            fixed_texts.get("first_course_differential_fallback"),
        ) {
            type_text(text);
        }
    } else {
        type_numbered_items(&differential_items);
    }
    template_sleep(260);

    press_named_key("Down");
    template_sleep(220);
    press_named_key("Enter");
    template_sleep(240);
    if treatment_plan_items.is_empty() {
        if let Some(text) = field_or_fallback(
            &template_fields,
            "first_course_plan_fallback",
            fixed_texts.get("first_course_plan_fallback"),
        ) {
            type_text(text);
        }
    } else {
        type_numbered_items(&treatment_plan_items);
    }
    template_sleep(260);
    press_alt_combo(0x44);
}

pub fn numbered_items(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut starts = Vec::new();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for i in 0..chars.len().saturating_sub(1) {
        let ch = chars[i].1;
        let next = chars[i + 1].1;
        let boundary = i == 0
            || matches!(
                chars[i.saturating_sub(1)].1,
                '；' | ';' | '。' | '\n' | '\r'
            );
        if boundary && ch.is_ascii_digit() && next == '、' {
            starts.push(chars[i].0);
        }
    }
    if starts.len() <= 1 {
        return vec![text.to_string()];
    }
    let mut items = Vec::new();
    for (idx, start) in starts.iter().enumerate() {
        let end = starts.get(idx + 1).copied().unwrap_or(text.len());
        let item = text[*start..end]
            .trim()
            .trim_end_matches('；')
            .trim_end_matches(';')
            .trim()
            .to_string();
        if !item.is_empty() {
            items.push(item);
        }
    }
    items
}

pub fn type_numbered_items(items: &[String]) {
    for (idx, item) in items.iter().enumerate() {
        if STOP_TYPING.load(Ordering::SeqCst) {
            return;
        }
        type_text(item);
        if idx + 1 < items.len() {
            template_sleep(160);
            press_named_key("Enter");
            template_sleep(180);
        }
    }
}

pub fn discharge_advice_text(disease_index: usize) -> String {
    let fields = load_disease_template_fields(disease_index, "discharge_certificate.txt");
    let text = fields
        .get("discharge_advice_default")
        .cloned()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| load_disease_template(disease_index, "discharge_certificate.txt"));
    let text = text.trim();
    if text.is_empty() || text.contains("待完善") {
        load_fixed_texts()
            .remove("discharge_advice_default")
            .unwrap_or_default()
    } else {
        text.to_string()
    }
}

pub fn vital_text(vitals: Vitals, field: VitalField) -> String {
    match field {
        VitalField::Sbp => vitals.sbp.to_string(),
        VitalField::Dbp => vitals.dbp.to_string(),
        VitalField::Hr => vitals.hr.to_string(),
        VitalField::Rr => vitals.rr.to_string(),
        VitalField::Temp => format!("{}.{}", vitals.temp10 / 10, vitals.temp10 % 10),
    }
}

pub fn enter_vital_field(vitals: Vitals, field: VitalField) {
    press_named_key("Tab");
    template_sleep(360);
    press_named_key("Enter");
    template_sleep(520);
    type_text(&vital_text(vitals, field));
    template_sleep(260);
    press_named_key("Enter");
    template_sleep(500);
}

#[derive(Clone, Copy)]
pub enum OpenLaunchTarget {
    Medical,
    Order,
}

#[derive(Clone)]
pub struct LoginCredentials {
    pub username: String,
    pub password: String,
}

pub struct OpenProgramQueue {
    pub running: bool,
    pub medical: Option<LoginCredentials>,
    pub order: Option<LoginCredentials>,
}

impl OpenProgramQueue {
    pub const fn new() -> Self {
        Self {
            running: false,
            medical: None,
            order: None,
        }
    }

    pub fn enqueue(&mut self, target: OpenLaunchTarget, credentials: LoginCredentials) -> bool {
        match target {
            OpenLaunchTarget::Medical => self.medical = Some(credentials),
            OpenLaunchTarget::Order => self.order = Some(credentials),
        }
        let start_worker = !self.running;
        self.running = true;
        start_worker
    }

    pub fn take_batch(&mut self) -> Option<(Option<LoginCredentials>, Option<LoginCredentials>)> {
        if self.medical.is_none() && self.order.is_none() {
            self.running = false;
            return None;
        }
        Some((self.order.take(), self.medical.take()))
    }

    pub fn cancel(&mut self) {
        self.medical = None;
        self.order = None;
        self.running = false;
    }
}


