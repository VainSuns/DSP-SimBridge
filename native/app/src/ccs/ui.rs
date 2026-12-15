use super::{runner::*, *};
use crate::matlab::{self, Choice};
use crate::{
    model::{Id, Selection},
    output::{Action, Preview},
};
use egui::{ComboBox, Panel, Ui};
use simbridge_ui::{icons, theme, widgets};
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
            ui.heading("常规");
            ui.label("工程生成成功后自动编译");
            ui.checkbox(&mut self.project.auto_dsp, "DSP");
            ui.checkbox(&mut self.project.auto_mex, "S-Function");
            ui.separator();
            ui.label("CCS 构建参数");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.release, false, "Debug");
                ui.radio_value(&mut self.release, true, "Release");
            });
            return;
        }
        if self.page == 5 {
            ui.heading("输出与清理");
            ui.label("MEX 产物目录");
            ui.label(out.display().to_string());
            ui.label("清理仅处理当前构建目标和所选实例的受管产物。");
            ui.label("编译失败时保留旧 MEX 并标记过期。");
            return;
        }
        ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    ui.label("自动启动");
                    ui.radio_value(&mut c.desktop, false, "后台");
                    ui.radio_value(&mut c.desktop, true, "桌面");
                });
            });
            ui.label("使用指定安装目录中的 MATLAB C++ Engine。");
            ui.label("MinGW 路径仅传给新启动的进程。");
        } else if self.page == 4 {
            ui.add_enabled_ui(editable, |ui| {
                ui.checkbox(&mut c.add_path, "成功后将 mex 目录加入当前 MATLAB 搜索路径");
                ui.horizontal(|ui| {
                    ui.label("单次操作超时（秒）");
                    ui.add(egui::DragValue::new(&mut c.timeout).range(1..=86400));
                });
            });
            ui.label("按源码、头文件、脚本、工具链及产物摘要增量编译。");
            ui.label("重新构建会忽略缓存。");
        } else {
            let mut request = None;
            ui.label("在已有 MATLAB 中执行 matlab.engine.shareEngine 可供连接。");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt("matlab_sessions")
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
                    if ui.button("刷新").clicked() {
                        request = Some(json!({"op":"list"}))
                    }
                    if ui.button("连接").clicked() {
                        request = Some(if self.selected.is_empty() {
                            json!({"op":"connect"})
                        } else {
                            json!({"op":"connect","name":self.selected,"explicit":true})
                        })
                    }
                    if ui.button("断开").clicked() {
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
            ui.label(format!(
                "会话 · {}",
                session["name"].as_str().unwrap_or("未连接")
            ));
            ui.label(format!(
                "版本 · {}",
                session["version"].as_str().unwrap_or("—")
            ));
            ui.label(format!(
                "C 编译器 · {}",
                session["compiler"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("未检测到")
            ));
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
    simbridge_ui::form::row(ui, label, |ui| {
        let mut s = path.display().to_string();
        let mut changed = ui
            .add(
                egui::TextEdit::singleline(&mut s)
                    .desired_width((ui.available_width() - 72.).max(48.)),
            )
            .on_hover_text(path.display().to_string())
            .changed();
        if changed {
            *path = s.into()
        }
        if ui.button("浏览…").clicked()
            && let Ok(Some(p)) = crate::file_picker::directory(owner)
        {
            *path = p;
            changed = true
        }
        changed
    })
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
                let size = egui::vec2(
                    (ctx.content_rect().width() - 64.).clamp(420., 840.),
                    (ctx.content_rect().height() - 96.).clamp(340., 494.),
                );
                ui.set_width(size.x);
                ui.label(egui::RichText::new("构建设置").size(20.).strong());
                ui.colored_label(
                    theme::MUTED,
                    "全局设置保存在本机，工程覆盖和自动编译选项随工程保存",
                );
                ui.add_space(6.);
                ui.separator();
                ui.add_space(8.);
                let height = size.y - 136.;
                ui.allocate_ui_with_layout(
                    egui::vec2(size.x, height),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(158., height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(158.);
                                ui.set_min_height(height);
                                for (i, title) in [
                                    "常规",
                                    "CCS · 工具链",
                                    "MATLAB · 环境",
                                    "会话管理",
                                    "MEX 编译",
                                    "输出与清理",
                                ]
                                .iter()
                                .enumerate()
                                {
                                    if widgets::navigation_row(
                                        ui,
                                        self.draft.page == i,
                                        (icons::toolbar_glyph(icons::SETTINGS), *title),
                                    )
                                    .clicked()
                                    {
                                        self.draft.page = i;
                                    }
                                }
                                if self.draft.page != 1 {
                                    return;
                                }
                                ui.separator();
                                ui.add_space(4.);
                                egui::ScrollArea::vertical()
                                    .id_salt("env_list")
                                    .max_height((height - 248.).max(48.))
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
                                            ui.add_space(4.);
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
                        ui.add_space(10.);
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            if self.draft.page != 1 {
                                egui::ScrollArea::vertical()
                                    .id_salt("build-settings")
                                    .max_height(height)
                                    .show(ui, |ui| {
                                        self.draft.panel(
                                            ui,
                                            owner,
                                            &self.service,
                                            &mut self.session,
                                            &mut self.status,
                                            &self.out,
                                        );
                                    });
                                return;
                            }
                            ui.label(
                                egui::RichText::new("DSP 工具链")
                                    .heading()
                                    .color(theme::ACCENT),
                            );
                            ui.colored_label(
                                theme::MUTED,
                                "C6655  ·  Code Composer Studio 9.3  ·  Processor SDK RTOS",
                            );
                            ui.add_space(5.);
                            ui.separator();
                            ui.add_space(6.);
                            self.env_index = self.env_index.min(list.len().saturating_sub(1));
                            let Some(e) = list.get_mut(self.env_index) else {
                                ui.label("添加开发环境后可配置工具链路径。");
                                return;
                            };
                            let mut remove = false;
                            ui.push_id(e.id.clone(), |ui| {
                                egui::ScrollArea::vertical()
                                .max_height(height - 66.)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let mut updated =
                                        simbridge_ui::form::row(ui, "环境名称", |ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(&mut e.label)
                                                    .desired_width(f32::INFINITY),
                                            )
                                            .changed()
                                        });
                                    updated |= path_field(ui, "CCS 根目录", &mut e.ccs, owner);
                                    updated |= path_field(ui, "SDK 根目录", &mut e.sdk, owner);
                                    if updated {
                                        self.status.clear()
                                    }
                                    ui.add_space(6.);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .add(widgets::icon_button(
                                                icons::FILE_SEARCH,
                                                "自动检测",
                                            ))
                                            .clicked()
                                        {
                                            let auto = Environment::detect();
                                            if auto.ccs.is_dir() {
                                                e.ccs = auto.ccs
                                            }
                                            if auto.sdk.is_dir() {
                                                e.sdk = auto.sdk
                                            }
                                            self.status = e
                                                .check()
                                                .err()
                                                .unwrap_or_else(|| "已通过检查".into());
                                        }
                                        if ui
                                            .add(widgets::icon_button(icons::CHECK, "检查环境"))
                                            .clicked()
                                        {
                                            self.status = e
                                                .check()
                                                .err()
                                                .unwrap_or_else(|| "已通过检查".into());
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
                                    ui.strong("配套版本");
                                    simbridge_ui::form::readonly(
                                        ui,
                                        "编译工具",
                                        "C6000 8.3.5   ·   XDCtools 3.60.02.34",
                                    );
                                    simbridge_ui::form::readonly(
                                        ui,
                                        "运行库",
                                        "SYS/BIOS 6.76.03.01   ·   NDK 3.61.01.01   ·   PDK 2.0.16",
                                    );
                                });
                            });
                            if remove {
                                list.remove(self.env_index);
                                self.status.clear();
                            }
                        });
                    },
                );
                ui.separator();
                ui.horizontal(|ui| {
                    let status_width = (ui.available_width() - 206.).max(50.);
                    let color = if self.status == "已通过检查" {
                        theme::ACCENT
                    } else {
                        theme::ERROR
                    };
                    ui.allocate_ui(egui::vec2(status_width, 30.), |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(&self.status).color(color))
                                .truncate(),
                        )
                        .on_hover_text(&self.status);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_sized([88., 28.], widgets::primary_button("应用"))
                            .clicked()
                        {
                            apply = true
                        }
                        if ui
                            .add_sized([88., 28.], egui::Button::new("取消"))
                            .clicked()
                        {
                            close = true
                        }
                    });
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
                ui.horizontal(|ui| {
                    let problems = format!("问题 ({})", self.problems.len());
                    for (index, title) in ["输出日志", problems.as_str(), "构建结果"]
                        .into_iter()
                        .enumerate()
                    {
                        if widgets::tab(ui, self.tab == index, title).clicked() {
                            self.tab = index;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                // Even empty tabs must occupy the size chosen by the resize handle.
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .min_scrolled_height(0.)
                    .id_salt(("ccs", self.tab))
                    .stick_to_bottom(self.tab == 0)
                    .show(ui, |ui| match self.tab {
                        0 => {
                            ui.monospace(&self.log);
                        }
                        1 => {
                            for (dir, s) in &self.problems {
                                if let Some((file, line)) = diagnostic(dir, s) {
                                    if ui.link(s).on_hover_text("查看源码位置").clicked() {
                                        self.source = Some((file, line))
                                    }
                                } else {
                                    ui.label(s);
                                }
                            }
                        }
                        _ => {
                            for (line, root) in &self.results {
                                ui.horizontal(|ui| {
                                    if root.is_dir() && ui.button("目录").clicked() {
                                        let _ = std::process::Command::new("explorer.exe")
                                            .arg(root)
                                            .spawn();
                                    }
                                    if let Some((_, path)) = line.rsplit_once("   ")
                                        && path.ends_with(".out")
                                        && Path::new(path).with_extension("map").is_file()
                                        && ui.button("Map").clicked()
                                    {
                                        let _ = std::process::Command::new("notepad.exe")
                                            .arg(Path::new(path).with_extension("map"))
                                            .spawn();
                                    }
                                    ui.label(line);
                                });
                            }
                        }
                    });
            });
    }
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
