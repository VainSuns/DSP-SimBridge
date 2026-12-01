//! Collect user input; application services execute the requested operation.
use egui::Context;
use simbridge_ui::{form, theme, widgets};

pub enum DialogOutcome {
    Cancel,
    Submit { fields: Vec<String>, choice: usize },
}

pub struct Dialog {
    title: String,
    message: String,
    fields: Vec<(String, String)>,
    choices: Vec<String>,
    choice: usize,
    destructive: bool,
    confirm: bool,
    error: Option<String>,
}

impl Dialog {
    pub fn information(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            fields: vec![],
            choices: vec![],
            choice: 0,
            destructive: false,
            confirm: false,
            error: None,
        }
    }

    pub fn form(
        title: impl Into<String>,
        message: impl Into<String>,
        fields: Vec<(String, String)>,
        choices: Vec<String>,
    ) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            fields,
            choices,
            choice: 0,
            destructive: false,
            confirm: true,
            error: None,
        }
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self.confirm = true;
        self
    }

    pub fn confirmation(title: impl Into<String>, message: impl Into<String>) -> Self {
        let mut dialog = Self::information(title, message);
        dialog.confirm = true;
        dialog
    }
    pub fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
    pub fn show(&mut self, ctx: &Context) -> Option<DialogOutcome> {
        let mut result = None;
        let is_form = !self.fields.is_empty() || !self.choices.is_empty();
        let modal = egui::Modal::new(egui::Id::unique("operation-dialog"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(420.0_f32.min((ctx.content_rect().width() - 40.).max(240.)));
                widgets::dialog_heading(ui, &self.title);
                if is_form {
                    form::form(ui, |ui| {
                        if !self.choices.is_empty() {
                            form::row(ui, "类型", |ui| {
                                egui::ComboBox::from_id_salt("type")
                                    .selected_text(&self.choices[self.choice])
                                    .width(ui.available_width())
                                    .show_ui(ui, |ui| {
                                        for (index, choice) in self.choices.iter().enumerate() {
                                            ui.selectable_value(&mut self.choice, index, choice);
                                        }
                                    });
                            });
                        }
                        for (label, value) in &mut self.fields {
                            form::row(ui, label, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(value).desired_width(f32::INFINITY),
                                );
                            });
                        }
                    });
                } else {
                    ui.add(egui::Label::new(&self.message).wrap());
                }
                if let Some(error) = &self.error {
                    ui.add(egui::Label::new(egui::RichText::new(error).color(theme::ERROR)).wrap());
                }
                widgets::dialog_actions(ui);
                widgets::dialog_buttons(ui, |ui| {
                    if self.confirm {
                        let button = if self.destructive {
                            widgets::danger_button("删除")
                        } else {
                            widgets::primary_button("确认")
                        };
                        if ui.add(button).clicked() {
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
                    if ui
                        .button(if self.confirm { "取消" } else { "关闭" })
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
