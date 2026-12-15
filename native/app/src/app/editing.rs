//! Apply object-editing intents through the project rules.
use super::*;
use crate::project_edit;

pub(super) enum EditIntent {
    Target,
    Peripheral(Id),
    Algorithm,
    Device,
    Copy(Id),
    Delete(Selection),
    Configure {
        device: Id,
        target: Option<Id>,
        peripheral: Option<Id>,
    },
}
impl SimBridgeApp {
    pub(super) fn edit_request(&mut self, request: PageRequest) {
        let empty = || vec![("名称".into(), String::new())];
        let (intent, dialog) = match request {
            PageRequest::AddTarget => (
                EditIntent::Target,
                Dialog::form(
                    "添加板卡",
                    "",
                    empty(),
                    vec!["F28377D".into(), "C6655".into()],
                ),
            ),
            PageRequest::AddPeripheral(id) => {
                let Some(target) = self.session.project.target(id) else {
                    return;
                };
                let choices = crate::devices::available_peripherals(target.kind)
                    .iter()
                    .map(|kind| kind.label().to_owned())
                    .collect();
                (
                    EditIntent::Peripheral(id),
                    Dialog::form(
                        "添加外设",
                        format!("所属板卡「{}」", target.name),
                        empty(),
                        choices,
                    ),
                )
            }
            PageRequest::AddAlgorithm => (
                EditIntent::Algorithm,
                Dialog::form(
                    "添加算法",
                    "",
                    vec![
                        ("显示名称".into(), String::new()),
                        (
                            "生成名称".into(),
                            project_edit::suggest_algorithm_name(&self.session.project),
                        ),
                    ],
                    vec![],
                ),
            ),
            PageRequest::AddIoDevice => (
                EditIntent::Device,
                Dialog::form("添加 IoDevice", "", empty(), vec![]),
            ),
            PageRequest::CopyAlgorithm(id) => {
                let Some(algorithm) = self.session.project.algorithm(id) else {
                    return;
                };
                let mut fields = vec![
                    ("显示名称".into(), format!("{} 副本", algorithm.name)),
                    (
                        "生成名称".into(),
                        project_edit::suggest_algorithm_name(&self.session.project),
                    ),
                ];
                match self
                    .session
                    .project
                    .device_for(algorithm)
                    .map(|d| d.channel)
                {
                    Some(Channel::W5300Tcp { .. } | Channel::W5300Udp { .. }) => {
                        fields.push(("Socket".into(), String::new()));
                        fields.push(("端口".into(), String::new()));
                    }
                    Some(Channel::NdkUdp { .. }) => fields.push(("UDP 端口".into(), String::new())),
                    _ => {}
                }
                (
                    EditIntent::Copy(id),
                    Dialog::copy_algorithm(&algorithm.name, fields),
                )
            }
            PageRequest::Delete(selection) => {
                let project = &self.session.project;
                let (kind, name) = match selection {
                    Selection::Target(id) => ("板卡", project.target(id).map(|t| t.name.as_str())),
                    Selection::Peripheral { target, peripheral } => (
                        "外设",
                        project
                            .peripheral(target, peripheral)
                            .map(|p| p.name.as_str()),
                    ),
                    Selection::IoDevice(id) => {
                        ("IoDevice", project.io_device(id).map(|d| d.name.as_str()))
                    }
                    Selection::Algorithm(id) => {
                        ("算法", project.algorithm(id).map(|a| a.name.as_str()))
                    }
                    _ => ("对象", None),
                };
                (
                    EditIntent::Delete(selection),
                    Dialog::delete(kind, name.unwrap_or_default()),
                )
            }
            PageRequest::SelectIoDevice { algorithm, device } => {
                match project_edit::bind_algorithm(&mut self.session.project, algorithm, device) {
                    Ok(()) => self.changed(),
                    Err(error) => self.dialog = Some(Dialog::failure("无法更换通信设备", error)),
                }
                return;
            }
            PageRequest::ConfigureIoDevice {
                device,
                target,
                peripheral,
            } => {
                let previous = self.session.project.io_device(device).map(|d| d.channel);
                if previous == Some(Channel::Unassigned) {
                    match project_edit::configure_device(
                        &mut self.session.project,
                        device,
                        target,
                        peripheral,
                    ) {
                        Ok(()) => self.changed(),
                        Err(error) => self.dialog = Some(Dialog::failure("无法更换外设", error)),
                    }
                    return;
                }
                (
                    EditIntent::Configure {
                        device,
                        target,
                        peripheral,
                    },
                    Dialog::confirmation("更换外设", "更换后，不适用的通信参数将重置。是否继续？"),
                )
            }
            _ => return,
        };
        self.edit_intent = Some(intent);
        self.dialog = Some(dialog);
    }
    pub(super) fn finish_edit(&mut self, fields: Vec<String>, choice: usize) {
        let value = |index: usize| fields.get(index).cloned().unwrap_or_default();
        let project = &mut self.session.project;
        let result = match &self.edit_intent {
            Some(EditIntent::Target) => project_edit::add_target(
                project,
                value(0),
                if choice == 0 {
                    TargetKind::F28377D
                } else {
                    TargetKind::C6655
                },
            ),
            Some(EditIntent::Peripheral(id)) => project
                .target(*id)
                .ok_or_else(|| "板卡不存在。".to_owned())
                .and_then(|target| {
                    crate::devices::available_peripherals(target.kind)
                        .get(choice)
                        .copied()
                        .ok_or_else(|| "请选择外设类型。".to_owned())
                })
                .and_then(|kind| project_edit::add_peripheral(project, *id, value(0), kind)),
            Some(EditIntent::Algorithm) => project_edit::add_algorithm(project, value(0), value(1)),
            Some(EditIntent::Device) => project_edit::add_device(project, value(0)),
            Some(EditIntent::Delete(selection)) => {
                project_edit::delete(project, *selection).map(|()| Selection::Project)
            }
            Some(EditIntent::Configure {
                device,
                target,
                peripheral,
            }) => project_edit::configure_device(project, *device, *target, *peripheral)
                .map(|()| Selection::IoDevice(*device)),
            Some(EditIntent::Copy(id)) => {
                let resources = match fields.len() {
                    4 => value(2)
                        .parse::<u16>()
                        .and_then(|socket| value(3).parse::<u16>().map(|port| Some((socket, port))))
                        .map_err(|_| "请输入有效的 Socket 和端口。".to_owned()),
                    3 => value(2)
                        .parse::<u16>()
                        .map(|port| Some((0, port)))
                        .map_err(|_| "请输入有效的 UDP 端口。".to_owned()),
                    _ => Ok(None),
                };
                resources.and_then(|resources| {
                    project_edit::copy_algorithm(project, *id, value(0), value(1), resources)
                })
            }
            None => {
                self.dialog = None;
                return;
            }
        };
        match result {
            Ok(selection) => {
                self.selected = selection;
                self.dialog = None;
                self.edit_intent = None;
                self.changed();
            }
            Err(error) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.set_error(error);
                }
            }
        }
    }
    pub(super) fn changed(&mut self) {
        self.session.mark_edited();
        self.preview_stale = self.generation_report.is_some()
            || self
                .preview
                .as_ref()
                .is_none_or(|preview| !preview.matches_project(&self.session.project));
        if let Some(page) = self.page_states.get_mut(&Selection::Preview) {
            page.edited_since_preview = self.preview_stale;
        }
        self.issues.clear();
    }
}
