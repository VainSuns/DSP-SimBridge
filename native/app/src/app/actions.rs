//! Workspace commands and preview dialogs.
use super::*;

impl SimBridgeApp {
    pub(super) fn command(&mut self, command: Command, ctx: &egui::Context) {
        if self.is_busy() || self.dialog.is_some() {
            return;
        }
        match command {
            Command::Preview => self.build_preview(ctx),
            Command::Cleanup => {
                let project = self.session.project.clone();
                self.selected = Selection::Preview;
                self.preview_stale = true;
                self.spawn_work(ctx, move || {
                    crate::generation::cleanup_preview(&project).map(WorkResult::Previewed)
                });
            }
            Command::Generate => self.generate(ctx),
            Command::Project => self.selected = Selection::Project,
            Command::Messages => self.messages.open = !self.messages.open,
            Command::AddTarget => self.request(PageRequest::AddTarget, ctx),
            Command::AddPeripheral => {
                if let Selection::Target(id) = self.selected {
                    self.request(PageRequest::AddPeripheral(id), ctx);
                }
            }
            Command::AddAlgorithm => self.request(PageRequest::AddAlgorithm, ctx),
            Command::AddIoDevice => self.request(PageRequest::AddIoDevice, ctx),
            Command::Copy => {
                if let Selection::Algorithm(id) = self.selected {
                    self.request(PageRequest::CopyAlgorithm(id), ctx);
                }
            }
            Command::Delete => self.request(PageRequest::Delete(self.selected), ctx),
            Command::About => {
                self.dialog = Some(Dialog::information(
                    format!("关于 {}", crate::APP_NAME),
                    format!("{} V5\nPIL 项目配置与代码生成工具", crate::APP_NAME),
                ))
            }
            Command::ResetDemo => {
                self.transition(Transition::Loaded(demo::project(), None, false), ctx)
            }
            Command::Exit => self.transition(Transition::Exit, ctx),
            Command::New => self.transition(Transition::New, ctx),
            Command::Open => self.open_project(ctx),
            Command::Save => self.save_project(false, ctx),
            Command::SaveAs => self.save_project(true, ctx),
            Command::Validate => self.validate_project(None, ctx),
        }
    }

    pub(super) fn request(&mut self, request: PageRequest, ctx: &egui::Context) {
        if self.is_busy() || self.dialog.is_some() {
            return;
        }
        match request {
            PageRequest::Select(selection) => self.selected = selection,
            PageRequest::BrowseDsp
            | PageRequest::BrowseSfun
            | PageRequest::BrowseSource(_)
            | PageRequest::BrowseBoard(_)
            | PageRequest::AddCustom(_) => {
                self.browse_path(request, ctx);
            }
            other => self.edit_request(other),
        }
    }
}
