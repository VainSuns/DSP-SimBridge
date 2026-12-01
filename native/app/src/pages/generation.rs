use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::Project;
use egui::Ui;

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        fields::section(ui, "输出目录");
        let (edited, browse) =
            fields::path(ui, "DSP 目录", "dsp_output", &mut project.dsp_output, state);
        out.edited |= edited;
        if browse {
            out.requests.push(PageRequest::BrowseDsp);
        }
        let (edited, browse) = fields::path(
            ui,
            "S-Function 目录",
            "sfun_output",
            &mut project.sfun_output,
            state,
        );
        out.edited |= edited;
        if browse {
            out.requests.push(PageRequest::BrowseSfun);
        }
    });
}
