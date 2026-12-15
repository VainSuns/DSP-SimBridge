use super::{runner::*, *};
use crate::matlab::{self, Choice};
use crate::{
    model::{Id, Selection},
    output::{Action, Preview},
};
use egui::{ComboBox, Panel, Ui};
use simbridge_ui::{form, icons, theme, widgets};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};
type Review = (Box<Preview>, Sender<Option<Box<Preview>>>);

const SETTINGS_PAGES: [(&str, &str); 6] = [
    ("常规", icons::SETTINGS),
    ("CCS · 工具链", icons::WRENCH),
    ("MATLAB · 环境", icons::TERMINAL),
    ("会话管理", icons::PLUG),
    ("MEX 编译", icons::BRACES),
    ("输出与清理", icons::FOLDER_OUTPUT),
];

fn radio_pair(ui: &mut Ui, label: &str, value: &mut bool, options: [&str; 2]) {
    form::row(ui, label, |ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for style in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.noninteractive,
        ] {
            style.fg_stroke.color = theme::ACCENT;
            style.bg_stroke = egui::Stroke::new(1., theme::MUTED.gamma_multiply(0.55));
        }
        for (choice, text) in [false, true].into_iter().zip(options) {
            ui.radio_value(value, choice, egui::RichText::new(text).color(theme::TEXT));
        }
    });
}

#[derive(Default)]
struct BuildEdit {
    page: usize,
    global: matlab::Config,
    project: matlab::Options,
    project_scope: bool,
    names: Vec<String>,
    selected: String,
    pending: Option<Receiver<Result<serde_json::Value, String>>>,
    cancel: Arc<AtomicBool>,
    release: bool,
}
impl BuildEdit {
    fn panel(
        &mut self,
        ui: &mut Ui,
        owner: isize,
        service: &matlab::Service,
        session: &mut serde_json::Value,
        status: &mut String,
        out: &Path,
    ) {
        use serde_json::json;
        if self.page == 0 {
            form::row(ui, "自动编译", |ui| {
                ui.checkbox(&mut self.project.auto_dsp, "DSP");
                ui.checkbox(&mut self.project.auto_mex, "S-Function");
            });
            ui.weak("工程生成成功后，自动编译勾选的目标。");
            ui.separator();
            radio_pair(ui, "CCS 构建配置", &mut self.release, ["Debug", "Release"]);
            return;
        }
        if self.page == 5 {
            form::section(ui, "MEX 产物目录");
            ui.add(egui::Label::new(out.display().to_string()).wrap());
            ui.separator();
            ui.label("清理仅处理当前构建目标和所选实例的受管产物。");
            ui.label("编译失败时保留旧 MEX 并标记过期。");
            return;
        }
        form::row(ui, "配置范围", |ui| {
            ui.selectable_value(&mut self.project_scope, false, "全局默认");
            ui.selectable_value(&mut self.project_scope, true, "当前工程");
            if self.project_scope {
                let mut enable = self.project.matlab.is_some();
                if ui.checkbox(&mut enable, "覆盖全局配置").changed() {
                    self.project.matlab = enable.then(|| self.global.clone());
                }
            }
        });
        let editable = !self.project_scope || self.project.matlab.is_some();
        let c = if self.project_scope {
            self.project.matlab.as_mut().unwrap_or(&mut self.global)
        } else {
            &mut self.global
        };
        ui.separator();
        if self.page == 2 {
            ui.add_enabled_ui(editable, |ui| {
                path_field(ui, "MATLAB 根目录", &mut c.root, owner);
                path_field(ui, "MinGW（可选）", &mut c.mingw, owner);
                radio_pair(ui, "自动启动", &mut c.desktop, ["后台", "桌面"]);
            });
            ui.add_space(theme::GROUP_GAP);
            ui.weak("使用指定安装目录中的 MATLAB C++ Engine。");
            ui.weak("MinGW 路径仅传给新启动的进程。");
        } else if self.page == 4 {
            ui.add_enabled_ui(editable, |ui| {
                form::row(ui, "MATLAB 路径", |ui| {
                    ui.checkbox(&mut c.add_path, "成功后将 mex 目录加入当前 MATLAB 搜索路径");
                });
                form::row(ui, "单次操作超时", |ui| {
                    ui.add_sized(
                        [96., theme::ROW_HEIGHT],
                        egui::DragValue::new(&mut c.timeout).range(1..=86400),
                    );
                    ui.label("秒");
                });
            });
            ui.add_space(theme::GROUP_GAP);
            ui.weak("按源码、头文件、脚本、工具链及产物摘要增量编译。");
            ui.weak("重新构建会忽略缓存。");
        } else {
            let mut request = None;
            ui.weak("在已有 MATLAB 中执行 matlab.engine.shareEngine 可供连接。");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                form::row(ui, "可用会话", |ui| {
                    ComboBox::from_id_salt("matlab_sessions")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(if self.selected.is_empty() {
                            "自动选择"
                        } else {
                            &self.selected
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.selected, String::new(), "自动选择");
                            for n in &self.names {
                                ui.selectable_value(&mut self.selected, n.clone(), n);
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(widgets::icon_button(icons::REFRESH, "刷新"))
                        .clicked()
                    {
                        request = Some(json!({"op":"list"}))
                    }
                    if ui.add(widgets::icon_button(icons::PLUG, "连接")).clicked() {
                        request = Some(if self.selected.is_empty() {
                            json!({"op":"connect"})
                        } else {
                            json!({"op":"connect","name":self.selected,"explicit":true})
                        })
                    }
                    if ui
                        .add(widgets::icon_button(icons::UNPLUG, "断开"))
                        .clicked()
                    {
                        request = Some(json!({"op":"disconnect"}))
                    }
                });
            });
            if let Some(req) = request {
                let service = service.clone();
                let cfg = c.clone();
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                self.cancel = Default::default();
                let cancel = self.cancel.clone();
                *status = String::new();
                std::thread::spawn(move || {
                    let _ = tx.send(service.request(&cfg, req, &cancel, &|_| {}));
                });
            }
            ui.separator();
            form::readonly(ui, "当前会话", session["name"].as_str().unwrap_or("未连接"));
            form::readonly(ui, "版本", session["version"].as_str().unwrap_or("—"));
            form::readonly(
                ui,
                "C 编译器",
                session["compiler"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("未检测到"),
            );
        }
    }
}

pub struct Controls {
    draft: BuildEdit,
    defaults: matlab::Defaults,
    service: matlab::Service,
    out: PathBuf,
    session: serde_json::Value,
    pub(crate) environments: Vec<Environment>,
    env_index: usize,
    edit: Option<Vec<Environment>>,
    status: String,
    scope: u8,
    selected: BTreeSet<Id>,
    release: bool,
    rx: Option<Receiver<Event>>,
    stop: Arc<AtomicBool>,
    review: Option<Review>,
    pub(crate) show: bool,
    tab: usize,
    log: String,
    active: PathBuf,
    source: Option<(PathBuf, usize)>,
    problems: Vec<(PathBuf, String)>,
    results: Vec<(String, PathBuf)>,
    counts: [usize; 2],
}
impl Default for Controls {
    fn default() -> Self {
        let list = load();
        let status = list.as_ref().err().cloned().unwrap_or_default();
        Self {
            defaults: matlab::Defaults::load().unwrap_or_default(),
            service: Default::default(),
            out: Default::default(),
            session: Default::default(),
            draft: Default::default(),
            env_index: 0,
            environments: list.unwrap_or_default(),
            edit: None,
            status,
            scope: 0,
            selected: Default::default(),
            release: false,
            rx: None,
            stop: Default::default(),
            review: None,
            show: false,
            tab: 0,
            log: String::new(),
            active: Default::default(),
            source: None,
            problems: vec![],
            results: vec![],
            counts: [0; 2],
        }
    }
}
fn diagnostic(base: &Path, s: &str) -> Option<(PathBuf, usize)> {
    // GCC and MSVC refer to the temporary copy; open the corresponding input instead.
    for suffix in [".c", ".h", ".inc"] {
        if let Some((file, rest)) = s.split_once(&format!("{suffix}:"))
            && let Some(n) = rest.split(':').next().and_then(|n| n.parse::<usize>().ok())
        {
            let path = PathBuf::from(format!("{}{suffix}", file.trim()));
            return Some((base.join(path.file_name()?), n));
        }
        if let Some((file, rest)) = s.split_once(&format!("{suffix}("))
            && let Some(n) = rest
                .split([')', ','])
                .next()
                .and_then(|n| n.parse::<usize>().ok())
        {
            let path = PathBuf::from(format!("{}{suffix}", file.trim()));
            return Some((base.join(path.file_name()?), n));
        }
    }
    let (file, rest) = s.trim().strip_prefix('"')?.split_once("\", line ")?;
    let line = rest.split(':').next()?.parse().ok()?;
    Some((base.join(file), line))
}
fn build_icon(choice: Choice) -> &'static str {
    match choice {
        Choice::All => icons::HAMMER,
        Choice::Dsp => icons::CPU,
        Choice::Mex => icons::BRACES,
    }
}

fn current(p: &Project, s: Selection) -> Option<Id> {
    match s {
        Selection::Target(id) | Selection::Peripheral { target: id, .. } => Some(id),
        Selection::Algorithm(id) => p.algorithm(id).and_then(|a| p.device_for(a))?.target_id,
        Selection::IoDevice(id) => p.io_device(id)?.target_id,
        _ => None,
    }
}
fn choose_directory(p: &mut Project, owner: isize) -> bool {
    if let Ok(Some(path)) = crate::file_picker::directory(owner)
        && let Ok(path) = crate::project_paths::normalize_path(&path.to_string_lossy())
    {
        p.dsp_output = path;
        return true;
    }
    false
}
fn path_field(ui: &mut Ui, label: &str, path: &mut PathBuf, owner: isize) -> bool {
    const BROWSE_WIDTH: f32 = 96.;
    form::row(ui, label, |ui| {
        let mut s = path.display().to_string();
        let width = (ui.available_width() - BROWSE_WIDTH - ui.spacing().item_spacing.x).max(48.);
        let mut changed = ui
            .add(egui::TextEdit::singleline(&mut s).desired_width(width))
            .on_hover_text(path.display().to_string())
            .changed();
        if changed {
            *path = s.into()
        }
        if ui
            .add_sized(
                [BROWSE_WIDTH, theme::ROW_HEIGHT],
                widgets::icon_button(icons::FOLDER_OPEN, "浏览…"),
            )
            .clicked()
            && let Ok(Some(p)) = crate::file_picker::directory(owner)
        {
            *path = p;
            changed = true
        }
        changed
    })
}

fn settings_status(ui: &mut Ui, status: &str, pending: bool) {
    if status.is_empty() {
        return;
    }
    let (icon, color) = if pending {
        (icons::INFO, theme::MUTED)
    } else if status == "已通过检查" {
        (icons::CHECK, theme::ACCENT)
    } else {
        (icons::ERROR, theme::ERROR)
    };
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let glyph = icons::centered_glyph(icon, 16., Some(color));
        ui.add(egui::WidgetAtom::new(glyph));
        ui.add(egui::Label::new(egui::RichText::new(status).color(color)).truncate())
            .on_hover_text(status);
    });
}

fn toolchain_panel(ui: &mut Ui, e: &mut Environment, owner: isize, status: &mut String) -> bool {
    let mut remove = false;
    let mut updated = form::row(ui, "环境名称", |ui| {
        ui.add(egui::TextEdit::singleline(&mut e.label).desired_width(f32::INFINITY))
            .changed()
    });
    updated |= path_field(ui, "CCS 根目录", &mut e.ccs, owner);
    updated |= path_field(ui, "SDK 根目录", &mut e.sdk, owner);
    if updated {
        status.clear()
    }
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(widgets::icon_button(icons::FILE_SEARCH, "自动检测"))
            .clicked()
        {
            let auto = Environment::detect();
            if auto.ccs.is_dir() {
                e.ccs = auto.ccs
            }
            if auto.sdk.is_dir() {
                e.sdk = auto.sdk
            }
            *status = e.check().err().unwrap_or_else(|| "已通过检查".into());
        }
        if ui
            .add(widgets::icon_button(icons::CHECK, "检查环境"))
            .clicked()
        {
            *status = e.check().err().unwrap_or_else(|| "已通过检查".into());
        }
        if ui
            .add(widgets::icon_button(icons::DELETE, "移除环境"))
            .on_hover_text("仅移除本机配置，应用后生效")
            .clicked()
        {
            remove = true
        }
    });
    ui.add_space(8.);
    ui.separator();
    form::section(ui, "配套版本");
    form::readonly(ui, "编译工具", "C6000 8.3.5   ·   XDCtools 3.60.02.34");
    form::readonly(
        ui,
        "运行库",
        "SYS/BIOS 6.76.03.01   ·   NDK 3.61.01.01   ·   PDK 2.0.16",
    );
    remove
}

impl Controls {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.rx.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        loop {
            match self.rx.as_ref().unwrap().try_recv() {
                Ok(Event::MatlabLine(src, s)) => {
                    if s.contains("error:") || s.contains("warning:") || s.contains("error C") {
                        self.problems.push((src, s.clone()));
                    }
                    self.log.push_str(&format!("[MATLAB] {s}\n"));
                }
                Ok(Event::Session(v)) => {
                    self.session = v;
                }
                Ok(Event::MatlabResult(name, r, time, root)) => {
                    let label = r.unwrap_or_else(|e| {
                        self.problems.push((root.clone(), format!("{name} · {e}")));
                        format!("失败 · {e}")
                    });
                    let line = format!("[MATLAB] {name}   {:.1} s   {label}", time.as_secs_f32());
                    self.log.push_str(&format!("{line}\n"));
                    self.results.push((line, root));
                }
                Ok(Event::Started(dir)) => self.active = dir,
                Ok(Event::Line(s)) => {
                    let lower = s.to_ascii_lowercase();
                    let severity = if lower.contains("error #")
                        || lower.contains("error:")
                        || lower.contains("fatal error")
                    {
                        Some(0)
                    } else if lower.contains("warning #") || lower.contains("warning:") {
                        Some(1)
                    } else {
                        None
                    };
                    if let Some(i) = severity {
                        self.counts[i] += 1;
                        self.problems.push((self.active.clone(), s.clone()));
                    }
                    self.log.push_str("[DSP] ");
                    self.log.push_str(&s);
                    self.log.push('\n');
                }
                Ok(Event::Review(mut p, tx)) => {
                    for f in &mut p.files {
                        if f.action == Action::Decide && f.choices.contains(&Action::Keep) {
                            f.action = Action::Keep
                        }
                    }
                    self.review = Some((p, tx));
                }
                Ok(Event::Result(id, result, time, root)) => {
                    let label = match result {
                        Ok(msg) => msg,
                        Err(e) => format!("未完成 · {e}"),
                    };
                    let line = format!(
                        "目标 {id}   {:.1} s   {} 错误 / {} 警告   {label}",
                        time.as_secs_f32(),
                        self.counts[0],
                        self.counts[1]
                    );
                    self.log.push_str(&format!("[DSP] {line}\n"));
                    self.results.push((line, root));
                    self.counts = [0; 2];
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.rx = None;
                    self.review = None;
                    self.tab = 2;
                    break;
                }
            }
        }
    }
    pub fn auto(&mut self, p: &Project, path: Option<&Path>) {
        self.out = matlab::directory(path, p);
        if let Some(choice) = Job::automatic(p) {
            self.start(
                p,
                p.targets.iter().map(|t| t.id).collect(),
                Mode::Build,
                choice,
                None,
            );
        }
    }
    fn start(&mut self, p: &Project, ids: Vec<Id>, mode: Mode, choice: Choice, one: Option<Id>) {
        self.log.clear();
        self.results.clear();
        self.problems.clear();
        self.show = true;
        self.tab = 0;
        self.counts = [0; 2];
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.stop = Default::default();
        let job = Job {
            tx: tx.clone(),
            stop: self.stop.clone(),
            release: self.release,
            mode,
            home: data(),
        };
        let batch = matlab::Batch {
            tx,
            stop: self.stop.clone(),
            config: p
                .build
                .matlab
                .clone()
                .unwrap_or_else(|| self.defaults.config.clone()),
            service: self.service.clone(),
            out: self.out.clone(),
        };
        let project = p.clone();
        std::thread::spawn(move || job.schedule(project, ids, batch, choice, one));
    }
    pub fn toolbar(
        &mut self,
        ui: &mut Ui,
        p: &mut Project,
        s: Selection,
        owner: isize,
        blocked: bool,
        file: Option<&Path>,
    ) -> bool {
        let mut changed = false;
        self.out = matlab::directory(file, p);
        let busy = self.busy();
        let id = current(p, s);
        let choice = self.defaults.choice;
        // The toolbar and menu share commands, but group them in different orders.
        let generate = [
            ("生成工程", icons::FILE_CODE, Mode::Generate, Choice::Dsp),
            (
                "生成并全部构建",
                icons::FILE_OUTPUT,
                Mode::Both,
                Choice::All,
            ),
        ];
        let compile = [Choice::All, Choice::Dsp, Choice::Mex]
            .map(|kind| (kind.label(), build_icon(kind), Mode::Build, kind));
        let maintain = [
            ("重新构建", icons::REFRESH, Mode::Rebuild, choice),
            ("清理构建产物", icons::DELETE, Mode::Clean, choice),
        ];
        let (ids, enabled, mut action) = egui::Aligned::new(egui::Align2::RIGHT_CENTER)
            .show(ui, |ui| {
                let compact = ui.available_width() < 620.;
                ui.spacing_mut().item_spacing.x = if compact { 4. } else { 6. };
                ui.spacing_mut().button_padding.x = if compact { 5. } else { 8. };
                let controls = ui.add_enabled_ui(!blocked && !busy, |ui| {
                    ComboBox::from_id_salt("targets")
                        .width(112.)
                        .truncate()
                        .selected_text(match self.scope {
                            1 => id
                                .map(|id| format!("当前目标 {id}"))
                                .unwrap_or("未选择目标".into()),
                            2 => format!("已选 {} 项", self.selected.len()),
                            _ => "全部目标".into(),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.scope, 0, "全部目标");
                            ui.selectable_value(&mut self.scope, 1, "当前目标");
                            ui.separator();
                            for t in &p.targets {
                                let mut on = self.selected.contains(&t.id);
                                if ui
                                    .checkbox(&mut on, format!("{} · {}", t.id, t.name))
                                    .changed()
                                {
                                    self.scope = 2;
                                    if on {
                                        self.selected.insert(t.id);
                                    } else {
                                        self.selected.remove(&t.id);
                                    }
                                }
                            }
                        });
                    let ids = p
                        .targets
                        .iter()
                        .filter(|t| match self.scope {
                            1 => id == Some(t.id),
                            2 => self.selected.contains(&t.id),
                            _ => true,
                        })
                        .map(|t| t.id)
                        .collect::<Vec<_>>();
                    ComboBox::from_id_salt("configuration")
                        .width(80.)
                        .selected_text(if self.release { "Release" } else { "Debug" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.release, false, "Debug");
                            ui.selectable_value(&mut self.release, true, "Release");
                        });
                    let enabled = !ids.is_empty() && self.edit.is_none();
                    let mut action = None;
                    ui.spacing_mut().button_padding.x = 5.;
                    ui.spacing_mut().item_spacing.x = if compact { 2. } else { 4. };
                    for group in [&generate[..], &compile[..], &maintain[..]] {
                        ui.add(egui::Separator::default().shrink(5.));
                        for &(label, icon, mode, kind) in group {
                            let hint = if matches!(mode, Mode::Rebuild | Mode::Clean) {
                                let scope = match kind {
                                    Choice::All => "DSP 和 S-Function",
                                    Choice::Dsp => "DSP",
                                    Choice::Mex => "S-Function",
                                };
                                format!("{label} · {scope}")
                            } else {
                                label.to_owned()
                            };
                            if ui
                                .add_enabled(enabled, widgets::icon_button(icon, ""))
                                .on_hover_text(hint)
                                .on_disabled_hover_text(label)
                                .clicked()
                            {
                                action = Some((mode, kind, None));
                            }
                        }
                    }
                    (ids, enabled, action)
                });
                if busy {
                    ui.add(egui::Separator::default().shrink(5.));
                    ui.add(egui::Spinner::new().size(16.));
                    if ui
                        .add(widgets::icon_button(icons::CIRCLE_STOP, "停止"))
                        .clicked()
                    {
                        self.stop.store(true, Ordering::Relaxed)
                    }
                }
                controls.inner
            })
            .inner;
        ui.add_enabled_ui(!blocked && !busy, |ui| {
            ui.menu_button("构建", |ui| {
                widgets::context_menu_style(ui);
                for (label, icon, mode, kind) in compile {
                    if ui
                        .add_enabled(enabled, widgets::context_menu_button(icon, label))
                        .clicked()
                    {
                        action = Some((mode, kind, None));
                        ui.close();
                    }
                }
                if let Selection::Algorithm(a) = s
                    && ui
                        .add_enabled(
                            id.is_some(),
                            widgets::context_menu_button(icons::FUNCTION, "编译当前 S-Function"),
                        )
                        .clicked()
                {
                    action = Some((Mode::Build, Choice::Mex, Some(a)));
                    ui.close();
                }
                ui.separator();
                let reset = (
                    "重建 CCS 工作空间",
                    icons::FOLDER_SYNC,
                    Mode::Reset,
                    Choice::Dsp,
                );
                for (label, icon, mode, kind) in generate.into_iter().chain(maintain).chain([reset])
                {
                    if ui
                        .add_enabled(enabled, widgets::context_menu_button(icon, label))
                        .clicked()
                    {
                        action = Some((mode, kind, None));
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .add(widgets::context_menu_button(icons::SETTINGS, "构建设置…"))
                    .clicked()
                {
                    self.open_settings(p);
                    ui.close();
                }
                if ui
                    .add(widgets::context_menu_button(
                        icons::FOLDER_OPEN,
                        "DSP 输出目录…",
                    ))
                    .on_hover_text(&p.dsp_output)
                    .clicked()
                {
                    changed = choose_directory(p, owner);
                    ui.close();
                }
            });
            if let Some((mode, choice, one)) = action {
                if (mode == Mode::Both
                    || mode == Mode::Generate && p.build.auto_mex
                    || choice == Choice::Mex && mode != Mode::Clean)
                    && p.sfun_output.is_empty()
                {
                    let Ok(Some(path)) = crate::file_picker::directory(owner) else {
                        return;
                    };
                    let Ok(path) = crate::project_paths::normalize_path(&path.to_string_lossy())
                    else {
                        return;
                    };
                    p.sfun_output = path;
                    self.out = matlab::directory(file, p);
                    changed = true;
                }
                if choice != Choice::Mex && p.dsp_output.is_empty() && mode != Mode::Clean {
                    let chosen = choose_directory(p, owner);
                    changed |= chosen;
                    if !chosen && (choice == Choice::Dsp || mode == Mode::Both) {
                        return;
                    }
                }
                if mode == Mode::Build && self.defaults.choice != choice {
                    self.defaults.choice = choice;
                    if let Err(e) = self.defaults.save() {
                        self.status = e;
                    }
                }
                self.start(
                    p,
                    if one.is_some() {
                        id.into_iter().collect()
                    } else {
                        ids
                    },
                    mode,
                    choice,
                    one,
                );
            }
        });
        changed
    }
    fn open_settings(&mut self, p: &Project) {
        self.draft = BuildEdit {
            global: self.defaults.config.clone(),
            project: p.build.clone(),
            project_scope: p.build.matlab.is_some(),
            release: self.release,
            ..Default::default()
        };
        self.edit = Some(self.environments.clone());
        self.status.clear();
    }
    pub fn settings_open(&self) -> bool {
        self.edit.is_some()
    }
    pub fn dialogs(&mut self, ui: &mut Ui, owner: isize, p: &mut Project) {
        self.settings(ui.ctx(), owner, p);
        if self.review.is_some() {
            self.conflicts(ui.ctx())
        }
        if let Some((path, line)) = &self.source {
            let mut open = true;
            egui::Window::new(format!("{} · 第 {} 行", path.display(), line))
                .open(&mut open)
                .default_width(720.)
                .show(ui.ctx(), |ui| {
                    if let Ok(src) = fs::read_to_string(path) {
                        egui::ScrollArea::both().show(ui, |ui| {
                            for (n, text) in src
                                .lines()
                                .enumerate()
                                .skip(line.saturating_sub(10))
                                .take(21)
                            {
                                let text =
                                    egui::RichText::new(format!("{:5}  {text}", n + 1)).monospace();
                                ui.label(if n + 1 == *line {
                                    text.color(ui.visuals().warn_fg_color)
                                } else {
                                    text
                                });
                            }
                        });
                    } else {
                        ui.label("无法读取源文件");
                    }
                });
            if !open {
                self.source = None
            }
        }
    }
    fn settings(&mut self, ctx: &egui::Context, owner: isize, p: &mut Project) {
        if let Some(rx) = &self.draft.pending {
            ctx.request_repaint_after(Duration::from_millis(100));
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                response => {
                    self.draft.pending = None;
                    self.status.clear();
                    match response.unwrap_or_else(|_| Err("会话连接中断".into())) {
                        Err(e) => {
                            self.status = e;
                            self.session = Default::default();
                        }
                        Ok(v) if v["names"].is_array() => {
                            self.draft.names =
                                serde_json::from_value(v["names"].clone()).unwrap_or_default();
                            if !self
                                .draft
                                .names
                                .iter()
                                .any(|n| Some(n.as_str()) == self.session["name"].as_str())
                            {
                                self.session = Default::default();
                            }
                            if !self.draft.names.contains(&self.draft.selected) {
                                self.draft.selected.clear();
                            }
                        }
                        Ok(v) => {
                            if v["name"].is_null() {
                                self.draft.names.clear();
                                self.draft.selected.clear();
                            }
                            self.session = v;
                        }
                    }
                }
            }
        }
        let Some(list) = &mut self.edit else { return };
        let mut close = false;
        let mut apply = false;
        let id = egui::Id::unique("global-settings");
        let modal = egui::Modal::new(id)
            .frame(widgets::dialog_frame())
            .area(
                egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, egui::vec2(0., 48.)),
            )
            .show(ctx, |ui| {
                let width = (ctx.content_rect().width() - 64.).clamp(420., 840.);
                let height = (ctx.content_rect().height() - 208.).clamp(240., 320.);
                ui.set_width(width);
                ui.spacing_mut().icon_spacing = 8.;
                ui.label(egui::RichText::new("构建设置").size(20.).strong());
                ui.weak("全局设置保存在本机，工程覆盖和自动编译选项随工程保存");
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(width, height),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        const NAV_WIDTH: f32 = 158.;
                        ui.allocate_ui_with_layout(
                            egui::vec2(NAV_WIDTH, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(NAV_WIDTH);
                                ui.set_height(height);
                                ui.spacing_mut().item_spacing.y = 3.;
                                for (i, &(title, icon)) in SETTINGS_PAGES.iter().enumerate() {
                                    let selected = self.draft.page == i;
                                    let tint = if selected {
                                        theme::ACCENT
                                    } else {
                                        theme::MUTED
                                    };
                                    let glyph = icons::centered_glyph(icon, 16., Some(tint));
                                    if widgets::navigation_row(ui, selected, (glyph, title))
                                        .clicked()
                                    {
                                        self.draft.page = i;
                                    }
                                }
                                if self.draft.page != 1 {
                                    return;
                                }
                                ui.separator();
                                let list_height = ui.available_height()
                                    - theme::ROW_HEIGHT
                                    - ui.spacing().item_spacing.y;
                                egui::ScrollArea::vertical()
                                    .id_salt("env_list")
                                    .max_height(list_height.max(0.))
                                    .min_scrolled_height(0.)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for (i, e) in list.iter().enumerate() {
                                            let label = if e.label.trim().is_empty() {
                                                "未命名环境"
                                            } else {
                                                &e.label
                                            };
                                            if ui
                                                .push_id(i, |ui| {
                                                    widgets::navigation_row(
                                                        ui,
                                                        self.env_index == i,
                                                        (icons::toolbar_glyph(icons::CPU), label),
                                                    )
                                                })
                                                .inner
                                                .on_hover_text(label)
                                                .clicked()
                                            {
                                                self.env_index = i;
                                                self.status.clear();
                                            }
                                        }
                                    });
                                if ui
                                    .add(widgets::icon_button(icons::ADD, "添加环境"))
                                    .clicked()
                                {
                                    self.env_index = list.len();
                                    self.status.clear();
                                    list.push(Environment {
                                        id: uuid::Uuid::new_v4().to_string(),
                                        label: format!("C6655_{}", list.len() + 1),
                                        ..Environment::detect()
                                    });
                                }
                            },
                        );
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.set_height(height);
                            let page = self.draft.page;
                            ui.heading(SETTINGS_PAGES[page].0);
                            ui.separator();
                            let environment = if page == 1 {
                                self.env_index = self.env_index.min(list.len().saturating_sub(1));
                                list.get(self.env_index).map(|e| e.id.as_str())
                            } else {
                                None
                            };
                            let scroll_width = ui.spacing().scroll.bar_width + 4.;
                            let body_width = (ui.available_width() - scroll_width).max(0.);
                            egui::ScrollArea::vertical()
                                .id_salt(("build-settings", page, environment))
                                .auto_shrink([false, false])
                                .min_scrolled_height(0.)
                                .show(ui, |ui| {
                                    ui.set_width(body_width);
                                    if page != 1 {
                                        self.draft.panel(
                                            ui,
                                            owner,
                                            &self.service,
                                            &mut self.session,
                                            &mut self.status,
                                            &self.out,
                                        );
                                        return;
                                    }
                                    ui.weak(
                                        "C6655  ·  Code Composer Studio 9.3  ·  Processor SDK RTOS",
                                    );
                                    let Some(e) = list.get_mut(self.env_index) else {
                                        ui.label("添加开发环境后可配置工具链路径。");
                                        return;
                                    };
                                    let remove = ui
                                        .push_id(e.id.clone(), |ui| {
                                            toolchain_panel(ui, e, owner, &mut self.status)
                                        })
                                        .inner;
                                    if remove {
                                        list.remove(self.env_index);
                                        self.status.clear();
                                    }
                                });
                        });
                    },
                );
                ui.separator();
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button_size = [88., theme::ROW_HEIGHT];
                        if ui
                            .add_sized(button_size, widgets::primary_button("应用"))
                            .clicked()
                        {
                            apply = true
                        }
                        if ui
                            .add_sized(button_size, egui::Button::new("取消"))
                            .clicked()
                        {
                            close = true
                        }
                        settings_status(ui, &self.status, self.draft.pending.is_some());
                    })
                });
            });
        if apply && self.draft.pending.is_none() {
            let mut names = BTreeSet::new();
            let validation = (self.environments != *list)
                .then(|| {
                    list.iter().enumerate().find_map(|(i, e)| {
                        if !names.insert(e.label.trim()) {
                            Some((i, "环境名称重复".to_string()))
                        } else {
                            e.check().err().map(|msg| (i, msg))
                        }
                    })
                })
                .flatten();
            let config_error = [Some(&self.draft.global), self.draft.project.matlab.as_ref()]
                .into_iter()
                .flatten()
                .filter(|c| !c.root.as_os_str().is_empty())
                .find_map(|c| c.validate().err());
            if let Some(e) = config_error {
                self.status = e;
                self.draft.page = 2;
            } else if let Some((i, msg)) = validation {
                self.draft.page = 1;
                self.env_index = i;
                self.status = msg
            } else {
                let mut next = self.defaults.clone();
                next.config = self.draft.global.clone();
                match (if self.environments != *list {
                    save(list)
                } else {
                    Ok(())
                })
                .and_then(|_| next.save())
                {
                    Ok(()) => {
                        self.defaults = next;
                        self.release = self.draft.release;
                        p.build = self.draft.project.clone();
                        self.environments = list.clone();
                        close = true
                    }
                    Err(e) => self.status = e,
                }
            }
        }
        if self.draft.pending.is_some() {
            self.status = "正在处理 MATLAB 会话…".into();
        }
        if close || modal.should_close() {
            self.draft.cancel.store(true, Ordering::Relaxed);
            self.edit = None;
            self.status.clear();
        }
    }
    fn conflicts(&mut self, ctx: &egui::Context) {
        let (p, _) = self.review.as_mut().unwrap();
        let mut decision = None;
        egui::Window::new("核对工程文件")
            .collapsible(false)
            .default_width(720.)
            .vscroll(true)
            .show(ctx, |ui| {
                for path in p.adoption() {
                    ui.label(format!("已有目录 {}", path.display()));
                }
                if !p.adoption().is_empty() {
                    ui.checkbox(p.approve_adoption(), "确认接管已有输出目录");
                }
                for path in p.unknown() {
                    ui.label(format!("未登记的源码 {}", path.display()));
                }
                for i in 0..p.files.len() {
                    let f = &mut p.files[i];
                    if f.choices.is_empty() {
                        continue;
                    }
                    ui.separator();
                    ui.label(f.candidate.path.display().to_string());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&f.note);
                        for a in &f.choices {
                            ui.selectable_value(&mut f.action, *a, a.label());
                        }
                    });
                    ui.push_id(i, |ui| {
                        ui.collapsing("查看差异（− 本地 / + 生成）", |ui| {
                            let local = String::from_utf8_lossy(p.existing(i).unwrap_or_default());
                            let new = String::from_utf8_lossy(&p.files[i].candidate.bytes);
                            let a: Vec<_> = local.lines().collect();
                            let b: Vec<_> = new.lines().collect();
                            egui::ScrollArea::both().max_height(220.).show(ui, |ui| {
                                for n in 0..a.len().max(b.len()) {
                                    if a.get(n) != b.get(n) {
                                        if let Some(s) = a.get(n) {
                                            ui.monospace(format!("− {} {s}", n + 1));
                                        }
                                        if let Some(s) = b.get(n) {
                                            ui.monospace(format!("+ {} {s}", n + 1));
                                        }
                                    }
                                }
                            });
                        });
                    });
                }
                ui.separator();
                ui.label("覆盖冲突文件前会自动归档。");
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            (p.adoption().is_empty() || *p.approve_adoption())
                                && p.files.iter().all(|f| f.action != Action::Decide),
                            egui::Button::new("继续生成"),
                        )
                        .clicked()
                    {
                        decision = Some(true)
                    }
                    if ui.button("取消此目标").clicked() {
                        decision = Some(false)
                    }
                });
            });
        if let Some(ok) = decision
            && let Some((p, tx)) = self.review.take()
        {
            let _ = tx.send(ok.then_some(p));
        }
    }
    pub fn output(&mut self, ui: &mut Ui) {
        if !self.show {
            return;
        }
        let max_height = (ui.available_height() - 130.).max(88.);
        Panel::bottom("ccs_output")
            .resizable(true)
            .default_size(185.)
            .min_size(88.)
            .max_size(max_height)
            .frame(
                egui::Frame::NONE
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    let problems = format!("问题 ({})", self.problems.len());
                    for (index, (icon, title)) in [
                        (icons::TERMINAL, "输出日志"),
                        (icons::WARNING, problems.as_str()),
                        (icons::FOLDER_OUTPUT, "构建结果"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if widgets::icon_tab(ui, self.tab == index, icon, title).clicked() {
                            self.tab = index;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().button_padding = egui::vec2(5., 5.);
                        if ui
                            .add(widgets::icon_button(icons::CLOSE, "").frame_when_inactive(false))
                            .on_hover_text("收起面板")
                            .clicked()
                        {
                            self.show = false;
                        }
                        if ui
                            .add(widgets::icon_button(icons::COPY, "").frame_when_inactive(false))
                            .on_hover_text("复制日志")
                            .clicked()
                        {
                            ui.ctx().copy_text(self.log.clone());
                        }
                    });
                });
                egui::Frame::NONE
                    .fill(theme::TOOLBAR)
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        // Even empty tabs must occupy the size chosen by the resize handle.
                        egui::ScrollArea::both()
                            .auto_shrink([false, false])
                            .min_scrolled_height(0.)
                            .id_salt(("ccs", self.tab))
                            .stick_to_bottom(self.tab == 0)
                            .show(ui, |ui| match self.tab {
                                0 if self.log.is_empty() => {
                                    ui.weak("暂无输出日志");
                                }
                                0 => {
                                    let log = egui::RichText::new(&self.log)
                                        .monospace()
                                        .line_height(Some(20.));
                                    ui.add(egui::Label::new(log).extend().selectable(true));
                                }
                                1 => self.problem_rows(ui),
                                _ => self.result_rows(ui),
                            });
                    });
            });
    }

    fn problem_rows(&mut self, ui: &mut Ui) {
        if self.problems.is_empty() {
            ui.weak("暂无问题记录");
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.;
        for (dir, message) in &self.problems {
            ui.horizontal(|ui| {
                // Prefer the compiler's first severity marker over words in the explanation.
                let (icon, color, severity) = problem_marker(message);
                let glyph = icons::centered_glyph(icon, 16., Some(color));
                ui.add(egui::WidgetAtom::new(glyph)).on_hover_text(severity);
                if let Some((file, line)) = diagnostic(dir, message) {
                    if ui
                        .link(egui::RichText::new(message).color(theme::ACCENT))
                        .on_hover_ui(|ui| {
                            ui.label(format!("查看源码位置 · 第 {line} 行"));
                            ui.weak(file.display().to_string());
                        })
                        .clicked()
                    {
                        self.source = Some((file, line));
                    }
                } else {
                    ui.label(message);
                }
            });
        }
    }

    fn result_rows(&self, ui: &mut Ui) {
        if self.results.is_empty() {
            ui.weak("暂无构建结果");
            return;
        }
        ui.spacing_mut().button_padding = egui::vec2(6., 4.);
        egui::Grid::new("build-results")
            .min_col_width(0.)
            .min_row_height(theme::ROW_HEIGHT)
            .spacing([10., 2.])
            .show(ui, |ui| {
                for (line, root) in &self.results {
                    if root.is_dir() {
                        if ui
                            .add(widgets::icon_button(icons::FOLDER_OPEN, "目录"))
                            .on_hover_ui(|ui| {
                                ui.label(root.display().to_string());
                            })
                            .clicked()
                        {
                            let _ = std::process::Command::new("explorer.exe").arg(root).spawn();
                        }
                    } else {
                        ui.label("");
                    }
                    if let Some((_, path)) = line.rsplit_once("   ")
                        && path.ends_with(".out")
                        && Path::new(path).with_extension("map").is_file()
                    {
                        if ui
                            .add(widgets::icon_button(icons::FILE_SEARCH, "Map"))
                            .on_hover_text("查看 Map 文件")
                            .clicked()
                        {
                            let _ = std::process::Command::new("notepad.exe")
                                .arg(Path::new(path).with_extension("map"))
                                .spawn();
                        }
                    } else {
                        ui.label("");
                    }
                    // Keep the full final field, including spaces in paths and diagnostics.
                    let mut fields = line.splitn(3, "   ");
                    ui.add(egui::Label::new(fields.next().unwrap_or_default()).extend());
                    let time = egui::RichText::new(fields.next().unwrap_or_default())
                        .monospace()
                        .color(theme::MUTED);
                    ui.add(egui::Label::new(time).extend());
                    ui.add(egui::Label::new(fields.next().unwrap_or_default()).extend());
                    ui.end_row();
                }
            });
    }
}

fn problem_marker(message: &str) -> (&'static str, egui::Color32, &'static str) {
    let mut words = message.split_ascii_whitespace().peekable();
    while let Some(word) = words.next() {
        let marker = word.split_once(':').map_or(word, |(prefix, _)| prefix);
        if marker.eq_ignore_ascii_case("error") {
            break;
        }
        if marker.eq_ignore_ascii_case("warning")
            && (word.contains(':') || words.peek().is_some_and(|next| next.starts_with('#')))
        {
            return (icons::WARNING, theme::WARNING, "警告");
        }
    }
    (icons::ERROR, theme::ERROR, "错误")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiler_location() {
        let base = Path::new("target_2/Debug");
        assert_eq!(
            diagnostic(base, "temp/f.c:12:4: error: failed"),
            Some((base.join("f.c"), 12))
        );
        assert_eq!(
            diagnostic(base, "temp/f.h(7): error C0001"),
            Some((base.join("f.h"), 7))
        );
        assert_eq!(
            diagnostic(base, r#""../core/pil.c", line 15: error #20: failed"#),
            Some((base.join("../core/pil.c"), 15))
        );
    }
}
