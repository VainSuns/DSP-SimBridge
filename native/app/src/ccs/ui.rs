use super::{runner::*, *};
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
pub struct Controls {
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
    show: bool,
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
    let (file, rest) = s.trim().strip_prefix('"')?.split_once("\", line ")?;
    let line = rest.split(':').next()?.parse().ok()?;
    Some((base.join(file), line))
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
                    self.log.push_str(&format!("{line}\n"));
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
    fn start(&mut self, p: &Project, ids: Vec<Id>, mode: Mode) {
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
            tx,
            stop: self.stop.clone(),
            release: self.release,
            mode,
            home: data(),
        };
        let project = p.clone();
        std::thread::spawn(move || job.run(&project, &ids));
    }
    pub fn toolbar(
        &mut self,
        ui: &mut Ui,
        p: &mut Project,
        s: Selection,
        owner: isize,
        blocked: bool,
    ) -> bool {
        let mut changed = false;
        let busy = self.busy();
        let compact = ui.available_width() < 620.;
        let width = if compact { 440. } else { 484. };
        ui.add_space((ui.available_width() - width).max(0.));
        ui.add_enabled_ui(!blocked && !busy, |ui| {
            let id = current(p, s);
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
            if ui
                .add_enabled(
                    enabled,
                    widgets::primary_button((
                        icons::toolbar_glyph(icons::FILE_OUTPUT),
                        "生成并编译",
                    )),
                )
                .clicked()
            {
                action = Some(Mode::Both)
            }
            ui.menu_button("构建", |ui| {
                widgets::context_menu_style(ui);
                for (label, icon, mode) in [
                    ("生成工程", icons::FILE_CODE, Mode::Generate),
                    ("增量编译", icons::CPU, Mode::Build),
                    ("重新构建", icons::REFRESH, Mode::Rebuild),
                    ("清理构建产物", icons::DELETE, Mode::Clean),
                    ("重建工作空间", icons::FOLDER, Mode::Reset),
                ] {
                    if ui
                        .add_enabled(enabled, widgets::context_menu_button(icon, label))
                        .clicked()
                    {
                        action = Some(mode);
                        ui.close();
                    }
                }
                ui.separator();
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
            if let Some(mode) = action {
                if p.dsp_output.is_empty() {
                    changed = choose_directory(p, owner);
                }
                if !p.dsp_output.is_empty() {
                    self.start(p, ids, mode);
                }
            }
        });
        if busy {
            ui.spinner();
            if ui.button("停止").clicked() {
                self.stop.store(true, Ordering::Relaxed)
            }
        } else if ui
            .add_enabled(
                !blocked,
                widgets::icon_button(icons::SETTINGS, if compact { "" } else { "设置" }),
            )
            .on_hover_text("全局设置 · DSP 开发环境")
            .clicked()
        {
            self.open_settings();
        }
        if ui
            .add(
                widgets::icon_button(icons::MESSAGES, if compact { "" } else { "输出" })
                    .selected(self.show),
            )
            .on_hover_text("构建输出")
            .clicked()
        {
            self.show = !self.show;
        }
        changed
    }
    pub fn open_settings(&mut self) {
        self.edit = Some(self.environments.clone());
        self.status.clear();
    }
    pub fn settings_open(&self) -> bool {
        self.edit.is_some()
    }
    pub fn dialogs(&mut self, ui: &mut Ui, owner: isize) {
        self.settings(ui.ctx(), owner);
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
    fn settings(&mut self, ctx: &egui::Context, owner: isize) {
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
                ui.label(egui::RichText::new("全局设置").size(20.).strong());
                ui.colored_label(theme::MUTED, "开发环境在本机所有项目间共享");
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
                                ui.colored_label(theme::MUTED, "开发环境");
                                ui.add_space(4.);
                                egui::ScrollArea::vertical()
                                    .id_salt("env_list")
                                    .max_height(height - 74.)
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
        if apply {
            let mut names = BTreeSet::new();
            let validation = list.iter().enumerate().find_map(|(i, e)| {
                if !names.insert(e.label.trim()) {
                    Some((i, "环境名称重复".to_string()))
                } else {
                    e.check().err().map(|msg| (i, msg))
                }
            });
            if let Some((i, msg)) = validation {
                self.env_index = i;
                self.status = msg
            } else {
                match save(list) {
                    Ok(()) => {
                        self.environments = list.clone();
                        close = true
                    }
                    Err(e) => self.status = e,
                }
            }
        }
        if close || modal.should_close() {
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
            diagnostic(base, r#""../core/pil.c", line 15: error #20: failed"#),
            Some((base.join("../core/pil.c"), 15))
        );
    }
}
