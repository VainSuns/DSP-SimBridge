//! Collect user input; application services execute the requested operation.
use egui::{Context, RichText, Ui};
use simbridge_ui::{form, icons, theme, widgets};

pub enum DialogOutcome {
    Cancel,
    Submit { fields: Vec<String>, choice: usize },
}

#[derive(Clone, Copy)]
enum Kind {
    Info,
    Error,
    About,
    Add,
    Copy,
    Delete,
    Confirm,
}

pub struct Dialog {
    kind: Kind,
    title: String,
    message: String,
    fields: Vec<(String, String)>,
    choices: Vec<String>,
    choice: usize,
    error: Option<String>,
}

pub(super) fn heading(ui: &mut Ui, width: f32, icon: &str, color: egui::Color32, title: &str) {
    ui.set_width(width.min((ui.ctx().content_rect().width() - 48.).max(240.)));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GROUP_GAP;
        ui.add(egui::WidgetAtom::new(icons::centered_glyph(
            icon,
            16.,
            Some(color),
        )));
        ui.label(RichText::new(title).font(theme::heading_font()));
    });
    ui.add_space(theme::GROUP_GAP);
}

pub(super) fn body(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt("dialog-body")
        .auto_shrink([false, true])
        .min_scrolled_height(0.)
        .max_height((ui.ctx().content_rect().height() - 180.).max(80.))
        .show(ui, contents);
    widgets::dialog_actions(ui);
}

impl Dialog {
    fn new(kind: Kind, title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            message: message.into(),
            fields: vec![],
            choices: vec![],
            choice: 0,
            error: None,
        }
    }

    pub fn information(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Kind::Info, title, message)
    }

    pub fn failure(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Kind::Error, title, message)
    }

    pub fn about() -> Self {
        Self::new(Kind::About, "关于", "")
    }

    pub fn form(
        title: impl Into<String>,
        message: impl Into<String>,
        fields: Vec<(String, String)>,
        choices: Vec<String>,
    ) -> Self {
        Self {
            fields,
            choices,
            ..Self::new(Kind::Add, title, message)
        }
    }

    pub fn copy_algorithm(source: &str, fields: Vec<(String, String)>) -> Self {
        Self {
            fields,
            ..Self::new(Kind::Copy, "复制算法", format!("源算法「{source}」"))
        }
    }

    pub fn delete(kind: &str, name: &str) -> Self {
        let object = if name.is_empty() {
            format!("所选{kind}")
        } else {
            format!("「{name}」")
        };
        Self::new(
            Kind::Delete,
            format!("删除{kind}"),
            format!("确定删除{object}？已生成的文件会保留。"),
        )
    }

    pub fn confirmation(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Kind::Confirm, title, message)
    }

    pub fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    fn contents(&mut self, ui: &mut Ui) {
        if matches!(self.kind, Kind::About) {
            about_product(ui);
            return;
        }
        if !self.message.is_empty() {
            let text = RichText::new(&self.message);
            let text = match self.kind {
                Kind::Copy | Kind::Add => text.color(theme::MUTED),
                _ => text,
            };
            ui.add(egui::Label::new(text).wrap().selectable(true));
        }
        if !self.fields.is_empty() || !self.choices.is_empty() {
            form::form(ui, |ui| {
                if !self.choices.is_empty() {
                    form::row(ui, "类型", |ui| {
                        egui::ComboBox::from_id_salt("type")
                            .selected_text(&self.choices[self.choice])
                            .width(ui.available_width())
                            .truncate()
                            .show_ui(ui, |ui| {
                                for (index, choice) in self.choices.iter().enumerate() {
                                    ui.selectable_value(&mut self.choice, index, choice);
                                }
                            });
                    });
                }
                for (label, value) in &mut self.fields {
                    form::row(ui, label, |ui| {
                        ui.add_sized(
                            [ui.available_width(), theme::ROW_HEIGHT],
                            egui::TextEdit::singleline(value).desired_width(f32::INFINITY),
                        );
                    });
                }
            });
        }
        if let Some(error) = &self.error {
            ui.add(egui::Label::new(RichText::new(error).color(theme::ERROR)).wrap());
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<DialogOutcome> {
        let mut result = None;
        let (icon, color, submit) = match self.kind {
            Kind::Add => (icons::ADD, theme::ACCENT, Some("添加")),
            Kind::Copy => (icons::COPY, theme::ACCENT, Some("复制")),
            Kind::Delete => (icons::DELETE, theme::ERROR, Some("删除")),
            Kind::Confirm => (icons::WARNING, theme::WARNING, Some("确认")),
            Kind::Error => (icons::ERROR, theme::ERROR, None),
            Kind::Info | Kind::About => (icons::INFO, theme::ACCENT, None),
        };
        let modal = egui::Modal::new(egui::Id::unique("operation-dialog"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                let width = if self.fields.is_empty() { 400. } else { 448. };
                heading(ui, width, icon, color, &self.title);
                body(ui, |ui| self.contents(ui));
                widgets::dialog_buttons(ui, |ui| {
                    if let Some(label) = submit {
                        let button = match self.kind {
                            Kind::Delete => widgets::danger_button(label),
                            Kind::Confirm => widgets::warning_button(label),
                            _ => widgets::primary_button(label),
                        };
                        if ui.add_sized([80., theme::ROW_HEIGHT], button).clicked() {
                            result = Some(DialogOutcome::Submit {
                                fields: self
                                    .fields
                                    .iter()
                                    .map(|(_, value)| value.clone())
                                    .collect(),
                                choice: self.choice,
                            });
                        }
                    }
                    let label = if submit.is_some() { "取消" } else { "关闭" };
                    if ui
                        .add_sized([80., theme::ROW_HEIGHT], egui::Button::new(label))
                        .clicked()
                    {
                        result = Some(DialogOutcome::Cancel);
                    }
                });
            });
        if result.is_none() && modal.should_close() {
            result = Some(DialogOutcome::Cancel);
        }
        result
    }
}

fn about_product(ui: &mut Ui) {
    let key = egui::Id::unique("about-product-icon");
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let icon = crate::app_icon::window_icon();
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            let texture =
                ui.ctx()
                    .load_texture("product-icon", image, egui::TextureOptions::LINEAR);
            ui.data_mut(|data| data.insert_temp(key, texture.clone()));
            texture
        });
    ui.horizontal(|ui| {
        ui.image((texture.id(), egui::vec2(48., 48.)));
        ui.vertical(|ui| {
            ui.heading(crate::APP_NAME);
            ui.weak(format!("版本 {}", env!("CARGO_PKG_VERSION")));
        });
    });
    ui.add_space(theme::GROUP_GAP);
    ui.label("PIL 项目配置与代码生成工具");
    ui.weak("支持 F28377D 和 C6655");
}
