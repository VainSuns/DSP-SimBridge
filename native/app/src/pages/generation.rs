use super::{PageRequest, PageResponse, PageState, fields};
use crate::model::Project;
use egui::Ui;

pub fn show(ui: &mut Ui, project: &mut Project, state: &mut PageState, out: &mut PageResponse) {
    fields::form(ui, |ui| {
        fields::section(ui, "输出目录");
        let (edited, browse) = fields::path(
            ui,
            "DSP 目录",
            "dsp_output",
            "输入或选择 DSP 输出目录",
            &mut project.dsp_output,
            state,
        );
        out.edited |= edited;
        if browse {
            out.requests.push(PageRequest::BrowseDsp);
        }
        let (edited, browse) = fields::path(
            ui,
            "S-Function 目录",
            "sfun_output",
            "输入或选择 S-Function 输出目录",
            &mut project.sfun_output,
            state,
        );
        out.edited |= edited;
        if browse {
            out.requests.push(PageRequest::BrowseSfun);
        }
    });
}
