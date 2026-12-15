//! Validation, preview and generation commands; file-dialog workflow stays separate.
use super::*;

impl SimBridgeApp {
    pub(super) fn validate_project(&mut self, save_as: Option<bool>, ctx: &egui::Context) {
        let project = self.session.project.clone();
        self.spawn_work(ctx, move || {
            Ok(WorkResult::Validated(
                crate::generation::validate(&project),
                save_as,
            ))
        });
    }
    pub(super) fn build_preview(&mut self, ctx: &egui::Context) {
        self.selected = Selection::Preview;
        let project = self.session.project.clone();
        self.spawn_work(ctx, move || {
            crate::generation::content_preview(&project).map(WorkResult::Previewed)
        });
    }
    pub(super) fn generate(&mut self, ctx: &egui::Context) {
        if self.preview_stale {
            self.dialog = Some(Dialog::information("请重新预览", "配置已修改。"));
            return;
        }
        let Some(preview) = self.preview.clone() else {
            return;
        };
        let project = self.session.project.clone();
        if preview.is_content_only() {
            if project.dsp_output.is_empty() || project.sfun_output.is_empty() {
                self.selected = Selection::Generation;
                self.dialog = Some(Dialog::information(
                    "选择输出目录",
                    "请选择 DSP 和 S-Function 输出目录。",
                ));
                return;
            }
            self.spawn_work(ctx, move || {
                crate::generation::prepare_write(&preview, &project).map(WorkResult::Previewed)
            });
            return;
        }
        self.spawn_work(ctx, move || {
            crate::generation::commit(&preview, &project)
                .map(|r| WorkResult::Generated(r, preview.cleanup()))
        });
    }
}
