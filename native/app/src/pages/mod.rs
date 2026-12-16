mod algorithm;
mod columns;
mod custom_files;
mod fields;
mod generation;
mod io;
mod io_device;
mod peripheral;
mod preview;
mod project;
mod sources;
mod target;

use crate::model::*;
use egui::Ui;

#[derive(Default)]
pub struct PageState {
    pub source_algorithm: Option<Id>,
    pub source_target: Option<Id>,
    pub focus_field: Option<&'static str>,
    pub input_selected: Option<usize>,
    pub output_selected: Option<usize>,
    pub show_outputs: bool,
    pub preview_selected: usize,
    pub preview_result: bool,
    pub edited_since_preview: bool,
}

#[derive(Clone, Debug)]
pub enum PageRequest {
    BrowseDsp,
    BrowseSfun,
    BrowseSource(Id),
    BrowseBoard(Id),
    BrowseCmd(Id),
    AddCustom(Id),
    AddTarget,
    AddPeripheral(Id),
    AddAlgorithm,
    AddIoDevice,
    SelectIoDevice {
        algorithm: Id,
        device: Option<Id>,
    },
    CopyAlgorithm(Id),
    Delete(Selection),
    Select(Selection),
    ConfigureIoDevice {
        device: Id,
        target: Option<Id>,
        peripheral: Option<Id>,
    },
}

#[derive(Default)]
pub struct PageResponse {
    pub edited: bool,
    pub requests: Vec<PageRequest>,
}

pub fn show(
    ui: &mut Ui,
    project: &mut Project,
    selection: Selection,
    state: &mut PageState,
    environments: &[crate::ccs::Environment],
) -> PageResponse {
    let mut response = PageResponse::default();
    ui.push_id(format!("{selection:?}"), |ui| match selection {
        Selection::Project => project::show(ui, project, state, &mut response),
        Selection::Target(id) => target::show(ui, project, id, state, &mut response, environments),
        Selection::Peripheral { target, peripheral } => {
            peripheral::show(ui, project, target, peripheral, state, &mut response)
        }
        Selection::Algorithm(id) => algorithm::show(ui, project, id, state, &mut response),
        Selection::IoDevice(id) => io_device::show(ui, project, id, state, &mut response),
        Selection::Sources => sources::show(ui, project, state, &mut response),
        Selection::BoardSources => sources::board(ui, project, state, &mut response),
        Selection::CustomFiles => custom_files::show(ui, project, state, &mut response),
        Selection::Generation => generation::show(ui, project, state, &mut response),
        Selection::Preview => {}
    });
    response
}

pub fn show_preview(
    ui: &mut Ui,
    project: &Project,
    state: &mut PageState,
    preview: Option<&mut crate::output::Preview>,
    report: Option<&crate::output::CommitReport>,
    stale: bool,
) -> PageResponse {
    preview::show(ui, project, state, preview, report, stale);
    PageResponse::default()
}
