//! Project editing rules; no UI, file access or device communication.
use crate::{interface, model::*};

fn next_id(values: impl Iterator<Item = Id>) -> Result<Id, String> {
    values
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "对象数量超出范围。".into())
}
fn display_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        Err("请输入名称。".into())
    } else {
        Ok(())
    }
}
fn algorithm_name(project: &Project, name: &str) -> Result<(), String> {
    interface::validate_name(name)?;
    if project
        .algorithms
        .iter()
        .any(|a| a.generated_name.eq_ignore_ascii_case(name))
    {
        return Err("生成名称已存在。".into());
    }
    Ok(())
}
pub fn add_target(
    project: &mut Project,
    name: String,
    kind: TargetKind,
) -> Result<Selection, String> {
    display_name(&name)?;
    let id = next_id(project.targets.iter().map(|t| t.id))?;
    project.targets.push(Target {
        id,
        name,
        kind,
        package: if kind == TargetKind::F28377D {
            "PTP".into()
        } else {
            String::new()
        },
        abi: "eabi".into(),
        peripherals: vec![],
    });
    Ok(Selection::Target(id))
}
pub fn add_peripheral(
    project: &mut Project,
    target: Id,
    name: String,
    kind: crate::devices::PeripheralKind,
) -> Result<Selection, String> {
    display_name(&name)?;
    let target = project
        .targets
        .iter_mut()
        .find(|t| t.id == target)
        .ok_or("板卡不存在。")?;
    let id = next_id(target.peripherals.iter().map(|p| p.id))?;
    if !kind.supports(target.kind) {
        return Err("外设类型不适用于所选板卡。".into());
    }
    if target.peripherals.iter().any(|p| kind.matches(&p.settings)) {
        return Err("该板卡已配置此外设。".into());
    }
    let settings = kind.default_settings();
    target.peripherals.push(Peripheral { id, name, settings });
    Ok(Selection::Peripheral {
        target: target.id,
        peripheral: id,
    })
}
pub fn add_device(project: &mut Project, name: String) -> Result<Selection, String> {
    display_name(&name)?;
    let id = next_id(project.io_devices.iter().map(|d| d.id))?;
    project.io_devices.push(IoDevice {
        id,
        name,
        target_id: None,
        peripheral_id: None,
        channel: Channel::Unassigned,
    });
    Ok(Selection::IoDevice(id))
}
pub fn add_algorithm(
    project: &mut Project,
    name: String,
    generated_name: String,
) -> Result<Selection, String> {
    display_name(&name)?;
    algorithm_name(project, &generated_name)?;
    let id = next_id(project.algorithms.iter().map(|a| a.id))?;
    project.algorithms.push(Algorithm {
        id,
        name,
        generated_name,
        interface_hash: 0,
        io_device_id: None,
        sample_time: 1e-4,
        payload_limit: 1024,
        source_mode: SourceMode::GeneratedExample,
        source_path: String::new(),
        inputs: vec![Variable {
            name: "input_value".into(),
            data_type: VariableType::Single,
            dimension: 1,
        }],
        outputs: vec![Variable {
            name: "output_value".into(),
            data_type: VariableType::Single,
            dimension: 1,
        }],
    });
    Ok(Selection::Algorithm(id))
}
pub fn bind_algorithm(
    project: &mut Project,
    algorithm: Id,
    device: Option<Id>,
) -> Result<(), String> {
    if let Some(id) = device {
        if project.io_device(id).is_none() {
            return Err("通信设备不存在。".into());
        }
        if project
            .algorithms
            .iter()
            .any(|a| a.id != algorithm && a.io_device_id == Some(id))
        {
            return Err("该通信设备已被其他算法使用。".into());
        }
    }
    project
        .algorithms
        .iter_mut()
        .find(|a| a.id == algorithm)
        .ok_or("算法不存在。")?
        .io_device_id = device;
    Ok(())
}
pub fn configure_device(
    project: &mut Project,
    id: Id,
    target: Option<Id>,
    peripheral: Option<Id>,
) -> Result<(), String> {
    if let Some(target) = target {
        if project.target(target).is_none() {
            return Err("板卡不存在。".into());
        }
    }
    let previous = project.io_device(id).ok_or("通信设备不存在。")?.channel;
    let physical = peripheral
        .map(|peripheral| {
            target
                .and_then(|t| project.peripheral(t, peripheral))
                .map(|p| &p.settings)
                .ok_or("外设不属于所选板卡。")
        })
        .transpose()?;
    let channel = crate::devices::adapt_channel(previous, physical);
    let device = project
        .io_devices
        .iter_mut()
        .find(|d| d.id == id)
        .ok_or("通信设备不存在。")?;
    device.target_id = target;
    device.peripheral_id = peripheral;
    device.channel = channel;
    Ok(())
}
pub fn delete(project: &mut Project, selection: Selection) -> Result<(), String> {
    match selection {
        Selection::Target(id) => {
            if project.io_devices.iter().any(|d| d.target_id == Some(id)) {
                return Err("板卡仍被通信设备引用，请先更换或解除引用。".into());
            }
            if project.target(id).is_none() {
                return Err("板卡不存在。".into());
            }
            project.targets.retain(|t| t.id != id);
        }
        Selection::Peripheral { target, peripheral } => {
            if project
                .io_devices
                .iter()
                .any(|d| d.target_id == Some(target) && d.peripheral_id == Some(peripheral))
            {
                return Err("外设仍被通信设备引用，请先更换或解除引用。".into());
            }
            let t = project
                .targets
                .iter_mut()
                .find(|t| t.id == target)
                .ok_or("板卡不存在。")?;
            if !t.peripherals.iter().any(|p| p.id == peripheral) {
                return Err("外设不存在。".into());
            }
            t.peripherals.retain(|p| p.id != peripheral);
        }
        Selection::IoDevice(id) => {
            if project
                .algorithms
                .iter()
                .any(|a| a.io_device_id == Some(id))
            {
                return Err("通信设备仍被算法使用，请先更换或解除引用。".into());
            }
            if project.io_device(id).is_none() {
                return Err("通信设备不存在。".into());
            }
            project.io_devices.retain(|d| d.id != id);
        }
        Selection::Algorithm(id) => {
            if project.algorithm(id).is_none() {
                return Err("算法不存在。".into());
            }
            project.algorithms.retain(|a| a.id != id);
        }
        _ => return Err("请选择要删除的对象。".into()),
    }
    Ok(())
}
pub fn copy_algorithm(
    project: &mut Project,
    source: Id,
    name: String,
    generated_name: String,
    resources: Option<(u16, u16)>,
) -> Result<Selection, String> {
    display_name(&name)?;
    algorithm_name(project, &generated_name)?;
    let mut algorithm = project.algorithm(source).ok_or("算法不存在。")?.clone();
    interface::validate_variables(&algorithm).map_err(|issues| {
        issues
            .into_iter()
            .map(|issue| issue.message)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let id = next_id(project.algorithms.iter().map(|a| a.id))?;
    let mut device = project.device_for(&algorithm).cloned();
    if let Some(device) = &mut device {
        device.id = next_id(project.io_devices.iter().map(|d| d.id))?;
        device.name = format!("{} 副本", device.name);
        let previous = device.channel;
        device.channel = crate::devices::copy_channel(project, device, resources)?;
        match previous {
            Channel::W5300Tcp { .. } | Channel::W5300Udp { .. } | Channel::NdkUdp { .. } => {
                algorithm.source_path.clear()
            }
            Channel::Serial => device.peripheral_id = None,
            Channel::Unassigned => {}
        }
        algorithm.io_device_id = Some(device.id);
    }
    algorithm.id = id;
    algorithm.name = name;
    algorithm.generated_name = generated_name;
    if let Some(device) = device {
        project.io_devices.push(device);
    }
    project.algorithms.push(algorithm);
    Ok(Selection::Algorithm(id))
}

fn suggest_unique_name<'a>(prefix: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let used: std::collections::HashSet<_> = existing.map(str::to_ascii_lowercase).collect();
    (1..=used.len() + 1)
        .map(|index| format!("{prefix}_{index}"))
        .find(|name| !used.contains(&name.to_ascii_lowercase()))
        .expect("one more candidate than existing names")
}

pub fn suggest_algorithm_name(project: &Project) -> String {
    suggest_unique_name(
        "instance",
        project.algorithms.iter().map(|a| a.generated_name.as_str()),
    )
}

pub fn add_variable(
    inputs: &mut Vec<Variable>,
    outputs: &mut Vec<Variable>,
    output: bool,
) -> usize {
    let name = suggest_unique_name(
        if output {
            "output_value"
        } else {
            "input_value"
        },
        inputs.iter().chain(outputs.iter()).map(|v| v.name.as_str()),
    );
    let variables = if output { outputs } else { inputs };
    variables.push(Variable {
        name,
        data_type: VariableType::Single,
        dimension: 1,
    });
    variables.len() - 1
}

pub fn remove_variable(variables: &mut Vec<Variable>, index: usize) -> Option<usize> {
    if variables.len() <= 1 || index >= variables.len() {
        return None;
    }
    variables.remove(index);
    Some(index.min(variables.len() - 1))
}

pub fn move_variable(variables: &mut [Variable], from: usize, to: usize) -> bool {
    if from >= variables.len() || to >= variables.len() || from == to {
        return false;
    }
    variables.swap(from, to);
    true
}

pub fn set_source_mode(algorithm: &mut Algorithm, mode: SourceMode) {
    if algorithm.source_mode != mode && mode == SourceMode::GeneratedExample {
        algorithm.source_path.clear();
    }
    algorithm.source_mode = mode;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variable_edits_keep_numbered_names_unique_and_preserve_the_last_port() {
        let mut inputs = vec![Variable {
            name: "INPUT_VALUE_1".into(),
            data_type: VariableType::Double,
            dimension: 2,
        }];
        let mut outputs = vec![Variable {
            name: "input_value_2".into(),
            data_type: VariableType::Int16,
            dimension: 1,
        }];
        assert_eq!(add_variable(&mut inputs, &mut outputs, false), 1);
        assert_eq!(inputs[1].name, "input_value_3");
        assert!(move_variable(&mut inputs, 1, 0));
        assert_eq!(inputs[0].name, "input_value_3");
        assert_eq!(inputs[1].data_type, VariableType::Double);
        assert!(!move_variable(&mut inputs, 2, 0));
        assert_eq!(remove_variable(&mut inputs, 0), Some(0));
        assert_eq!(remove_variable(&mut inputs, 0), None);
        assert_eq!(inputs[0].dimension, 2);
        let mut p = crate::demo::project();
        p.algorithms[0].generated_name = "INSTANCE_1".into();
        assert_eq!(suggest_algorithm_name(&p), "instance_2");
        let a = &mut p.algorithms[0];
        a.source_mode = SourceMode::ExternalCopy;
        a.source_path = "external.c".into();
        set_source_mode(a, SourceMode::ExternalReference);
        assert_eq!(a.source_path, "external.c");
        set_source_mode(a, SourceMode::GeneratedExample);
        assert!(a.source_path.is_empty());
    }

    #[test]
    fn references_are_exclusive_and_deletion_never_cascades() {
        let mut p = crate::session::Session::new().project;
        add_target(&mut p, "A".into(), TargetKind::F28377D).unwrap();
        add_peripheral(
            &mut p,
            1,
            "网络".into(),
            crate::devices::PeripheralKind::W5300,
        )
        .unwrap();
        add_device(&mut p, "通道".into()).unwrap();
        configure_device(&mut p, 1, Some(1), Some(1)).unwrap();
        add_algorithm(&mut p, "算法".into(), "loop1".into()).unwrap();
        add_algorithm(&mut p, "算法2".into(), "loop2".into()).unwrap();
        bind_algorithm(&mut p, 1, Some(1)).unwrap();
        let before = p.clone();
        assert!(bind_algorithm(&mut p, 2, Some(1)).is_err());
        assert!(delete(&mut p, Selection::IoDevice(1)).is_err());
        assert!(delete(&mut p, Selection::Target(1)).is_err());
        assert_eq!(p, before);
        delete(&mut p, Selection::Algorithm(1)).unwrap();
        assert_eq!(p.io_devices.len(), 1);
    }
    #[test]
    fn copy_requires_new_exclusive_resources_and_preserves_source() {
        let mut p = crate::demo::project();
        let before = p.clone();
        assert!(
            copy_algorithm(
                &mut p,
                101,
                "copy".into(),
                "copy_loop".into(),
                Some((0, 5000))
            )
            .is_err()
        );
        assert_eq!(p, before);
        let Selection::Algorithm(id) = copy_algorithm(
            &mut p,
            101,
            "copy".into(),
            "copy_loop".into(),
            Some((3, 5010)),
        )
        .unwrap() else {
            panic!()
        };
        let new = p.algorithm(id).unwrap();
        assert_eq!(new.inputs, before.algorithm(101).unwrap().inputs);
        assert_ne!(
            new.io_device_id,
            before.algorithm(101).unwrap().io_device_id
        );
    }
}
