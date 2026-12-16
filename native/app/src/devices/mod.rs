//! Device rules and resolved dependencies; generation consumes these results.
mod c6655;
mod catalog;
mod channels;
mod network;
mod paths;
mod sci;
use crate::{
    interface::{self, InterfaceReport},
    model::*,
};
pub(crate) use c6655::MAR_WINDOW as C6655_NDK_BYTES;
pub use catalog::{PeripheralKind, available_peripherals};
pub use channels::{adapt_channel, copy_channel, default_channel};
pub use network::{canonical_ip, default_network, ipv4_u32, mac_octets};

pub(crate) use paths::validate_outputs;
pub use sci::{
    SCI_BAUDS, SCI_MODULES, SciDescriptor, baud, control_pins, default_serial, sci_pins,
};
use std::collections::{HashMap, HashSet};

/// First-release IoDevice budget per C6655 NDK module, independent of FD_SETSIZE.
pub const NDK_CHANNEL_LIMIT: usize = 16;
pub const W5300_SOCKET_COUNT: u16 = 8;
/// Initial DSP transfer and Host step budgets. Generated user headers remain editable.
pub const DEFAULT_TRANSFER_TIMEOUT_MS: u32 = 1000;

#[derive(Clone, Debug)]
pub enum HostBinding {
    Tcp { ip: String, port: u16 },
    Udp { ip: String, port: u16 },
    Serial { baud: u32 },
}
#[derive(Clone, Debug)]
pub struct ResolvedInstance {
    pub algorithm_id: Id,
    pub target_id: Id,
    pub peripheral_id: Id,
    pub channel: Channel,
    pub host: HostBinding,
    pub interface: InterfaceReport,
}
#[derive(Clone, Debug)]
pub struct ResolvedPeripheral {
    pub id: Id,
    pub settings: PeripheralSettings,
    pub sci: Option<SciDescriptor>,
}
#[derive(Clone, Debug)]
pub struct ResolvedTarget {
    pub id: Id,
    pub kind: TargetKind,
    pub c6655: Option<C6655Config>,
    pub board_source: SourceConfig,
    pub custom_files: Vec<crate::sources::ResolvedCustomFile>,
    pub package: String,
    pub abi: String,
    pub peripherals: Vec<ResolvedPeripheral>,
}
#[derive(Clone, Debug)]
pub struct ResolvedProject {
    pub targets: Vec<ResolvedTarget>,
    pub instances: Vec<ResolvedInstance>,
}
pub struct Resolution {
    pub issues: Vec<Issue>,
    pub resolved: Option<ResolvedProject>,
}

pub fn resolve(project: &Project) -> Resolution {
    resolve_with_outputs(project, true)
}

pub fn resolve_content(project: &Project) -> Resolution {
    resolve_with_outputs(project, false)
}

fn resolve_with_outputs(project: &Project, check_outputs: bool) -> Resolution {
    let mut issues = Vec::new();
    let mut names = HashSet::new();
    let mut typed_names = HashSet::new();
    let mut used_devices = HashSet::new();
    let mut used_peripherals = HashSet::new();
    let mut instances = Vec::new();
    let mut claims = HashMap::<(Id, String), String>::new();
    let mut endpoints = HashSet::new();
    let mut ndk_counts = HashMap::<Id, usize>::new();
    check_identities(project, &mut issues);
    if check_outputs {
        paths::validate_outputs(project, &mut issues);
    }
    if project.algorithms.is_empty() {
        error(
            &mut issues,
            Selection::Project,
            "algorithms",
            "请至少添加一个算法。",
        );
    }

    for algorithm in &project.algorithms {
        let selection = Selection::Algorithm(algorithm.id);
        if algorithm.name.is_empty() {
            error(&mut issues, selection, "name", "请输入算法显示名称。");
        }
        if let Err(message) = interface::validate_name(&algorithm.generated_name) {
            error(&mut issues, selection, "generated_name", &message);
        } else {
            if !names.insert(algorithm.generated_name.to_ascii_lowercase()) {
                error(
                    &mut issues,
                    selection,
                    "generated_name",
                    "算法生成名称重复（不区分大小写）。",
                );
            }
            let typed = typed_prefix(&algorithm.generated_name);
            if !typed_names.insert(typed) {
                error(
                    &mut issues,
                    selection,
                    "generated_name",
                    "算法名称生成的 C 类型或回调前缀重复。",
                );
            }
        }
        if !algorithm.sample_time.is_finite() || algorithm.sample_time <= 0. {
            error(
                &mut issues,
                selection,
                "sample_time",
                "采样周期须为有限正数。",
            );
        }
        paths::validate_source(
            &algorithm.source,
            &crate::sources::builtins::ALGORITHM,
            Selection::Algorithm(algorithm.id),
            &mut issues,
        );
        let interface = match interface::report(algorithm) {
            Ok(report) => Some(report),
            Err(mut errors) => {
                issues.append(&mut errors);
                None
            }
        };
        let Some(device) = project.device_for(algorithm) else {
            error(&mut issues, selection, "binding", "请选择有效的 IoDevice。");
            continue;
        };
        if !used_devices.insert(device.id) {
            error(
                &mut issues,
                selection,
                "binding",
                "此 IoDevice 已被其他算法使用。",
            );
        }
        let device_selection = Selection::IoDevice(device.id);
        let Some(target) = device.target_id.and_then(|id| project.target(id)) else {
            error(&mut issues, device_selection, "binding", "请选择有效板卡。");
            continue;
        };
        let Some(peripheral) = device
            .peripheral_id
            .and_then(|id| project.peripheral(target.id, id))
        else {
            error(
                &mut issues,
                device_selection,
                "binding",
                "请选择此板卡上的有效外设。",
            );
            continue;
        };
        used_peripherals.insert((target.id, peripheral.id));
        let host = match (&device.channel, &peripheral.settings, target.kind) {
            (
                Channel::W5300Tcp { socket, port },
                PeripheralSettings::W5300(net),
                TargetKind::F28377D,
            )
            | (
                Channel::W5300Udp { socket, port },
                PeripheralSettings::W5300(net),
                TargetKind::F28377D,
            ) => {
                if *socket >= W5300_SOCKET_COUNT {
                    error(
                        &mut issues,
                        device_selection,
                        "socket",
                        "W5300 Socket 编号须为0至7。",
                    );
                }
                claim(
                    &mut claims,
                    &mut issues,
                    target.id,
                    format!("w5300:{}:socket:{socket}", peripheral.id),
                    device_selection,
                    "socket",
                    &device.name,
                );
                let udp = matches!(device.channel, Channel::W5300Udp { .. });
                let protocol = if udp { "udp" } else { "tcp" };
                claim(
                    &mut claims,
                    &mut issues,
                    target.id,
                    format!("w5300:{}:{protocol}:port:{port}", peripheral.id),
                    device_selection,
                    "port",
                    &device.name,
                );
                check_port(&mut issues, device_selection, *port);
                if udp {
                    check_udp_limit(&mut issues, algorithm);
                }
                if udp {
                    HostBinding::Udp {
                        ip: normalized_ip(&net.ip),
                        port: *port,
                    }
                } else {
                    HostBinding::Tcp {
                        ip: normalized_ip(&net.ip),
                        port: *port,
                    }
                }
            }
            (Channel::Serial, PeripheralSettings::Sci(serial), TargetKind::F28377D) => {
                claim(
                    &mut claims,
                    &mut issues,
                    target.id,
                    format!("sci-device:{}", peripheral.id),
                    device_selection,
                    "binding",
                    &device.name,
                );
                if let Some(message) = interface
                    .as_ref()
                    .and_then(|layout| sci::timeout_warning(serial.baud, layout))
                {
                    issues.push(Issue {
                        severity: Severity::Warning,
                        selection: Selection::Peripheral {
                            target: target.id,
                            peripheral: peripheral.id,
                        },
                        field: "baud",
                        message,
                    });
                }
                HostBinding::Serial { baud: serial.baud }
            }
            (Channel::NdkUdp { port }, PeripheralSettings::Ndk(net), TargetKind::C6655) => {
                *ndk_counts.entry(target.id).or_default() += 1;
                claim(
                    &mut claims,
                    &mut issues,
                    target.id,
                    format!("ndk:udp:port:{port}"),
                    device_selection,
                    "port",
                    &device.name,
                );
                check_port(&mut issues, device_selection, *port);
                check_udp_limit(&mut issues, algorithm);
                HostBinding::Udp {
                    ip: normalized_ip(&net.ip),
                    port: *port,
                }
            }
            _ => {
                error(
                    &mut issues,
                    device_selection,
                    "binding",
                    "通信方式与板卡外设不匹配。",
                );
                continue;
            }
        };
        let endpoint = match &host {
            HostBinding::Tcp { ip, port } => Some(format!("tcp:{ip}:{port}")),
            HostBinding::Udp { ip, port } => Some(format!("udp:{ip}:{port}")),
            HostBinding::Serial { .. } => None,
        };
        if let Some(endpoint) = endpoint {
            if !endpoints.insert(endpoint) {
                error(
                    &mut issues,
                    device_selection,
                    "port",
                    "此网络地址和端口已被另一通信设备使用。",
                );
            }
        }
        if let Some(interface) = interface {
            instances.push(ResolvedInstance {
                algorithm_id: algorithm.id,
                target_id: target.id,
                peripheral_id: peripheral.id,
                channel: device.channel,
                host,
                interface,
            });
        }
    }

    let mut targets = Vec::new();
    let mut mac_addresses = HashSet::new();
    for target in &project.targets {
        let active: Vec<_> = target
            .peripherals
            .iter()
            .filter(|peripheral| used_peripherals.contains(&(target.id, peripheral.id)))
            .collect();
        if active.is_empty() {
            continue;
        }
        let selection = Selection::Target(target.id);
        paths::validate_source(
            &target.board_source,
            crate::sources::builtins::board(target.kind),
            selection,
            &mut issues,
        );
        let mut custom_files = Vec::new();
        let mut init_names = std::collections::HashSet::new();
        for file in &target.custom_files {
            if let Some(init) = &file.init {
                if !crate::sources::init::is_c(&file.source_path) {
                    error(
                        &mut issues,
                        selection,
                        "custom_files",
                        "仅 .c 文件可以指定初始化函数。",
                    );
                } else if !init_names.insert(&init.name) {
                    error(
                        &mut issues,
                        selection,
                        "custom_files",
                        &format!("板卡 {} 重复选择了初始化函数 {}。", target.name, init.name),
                    );
                }
            }
            match crate::sources::resolve_custom(file) {
                Ok(resolved) => custom_files.push(resolved),
                Err(message) => error(&mut issues, selection, "custom_files", &message),
            }
        }
        if target.name.is_empty() {
            error(&mut issues, selection, "name", "请输入板卡名称。");
        }
        match target.kind {
            TargetKind::F28377D => {
                if target.ccs.enabled
                    && let Some(path) = &target.ccs.custom_cmd
                {
                    let file = std::path::Path::new(path);
                    let msg = if !file.is_absolute()
                        || !file
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("cmd"))
                    {
                        Some("请选择绝对路径的 .cmd 文件。")
                    } else if !file.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
                        Some("自定义 CMD 文件不存在、无法读取或为空。")
                    } else {
                        None
                    };
                    if let Some(msg) = msg {
                        error(&mut issues, selection, "custom_cmd", msg);
                    }
                }
                if target.package != "PTP" {
                    error(&mut issues, selection, "package", "F28377D 封装须为 PTP。");
                }
                if !["eabi", "coffabi"].contains(&target.abi.as_str()) {
                    error(&mut issues, selection, "abi", "ABI 须为 eabi 或 coffabi。");
                }
            }
            TargetKind::C6655 => {
                if let Some(config) = target.c6655 {
                    c6655::validate(config, selection, &mut issues);
                } else {
                    error(&mut issues, selection, "cpu_mhz", "缺少 C6655 板卡配置。");
                }
                if target.abi != "eabi" {
                    error(&mut issues, selection, "abi", "C6655 使用 eabi。");
                }
                if ndk_counts.get(&target.id).copied().unwrap_or(0) > NDK_CHANNEL_LIMIT {
                    error(
                        &mut issues,
                        selection,
                        "peripherals",
                        "网络通信设备数量超过此固件的16路调度预算。",
                    );
                }
            }
        }
        let w5300_count = active
            .iter()
            .filter(|p| matches!(p.settings, PeripheralSettings::W5300(_)))
            .count();
        let ndk_count = active
            .iter()
            .filter(|p| matches!(p.settings, PeripheralSettings::Ndk(_)))
            .count();
        if w5300_count > 1 {
            error(
                &mut issues,
                selection,
                "peripherals",
                "此板卡的固定 EMIF 接线仅支持一个 W5300 外设。",
            );
        }
        if ndk_count > 1 {
            error(
                &mut issues,
                selection,
                "peripherals",
                "此板卡仅有一个 NDK 物理网络接口。",
            );
        }
        if w5300_count > 0 {
            for pin in [
                28, 31, 37, 38, 39, 40, 41, 44, 45, 46, 47, 48, 49, 50, 51, 52, 69, 70, 71, 72, 73,
                74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 85, 86, 87, 88, 89, 90, 91, 92, 93, 99,
            ] {
                claims.insert((target.id, format!("gpio:{pin}")), "W5300".into());
            }
        }
        let mut peripherals = Vec::new();
        for peripheral in active {
            let selection = Selection::Peripheral {
                target: target.id,
                peripheral: peripheral.id,
            };
            let sci = match &peripheral.settings {
                PeripheralSettings::W5300(net) | PeripheralSettings::Ndk(net) => {
                    let ndk = matches!(peripheral.settings, PeripheralSettings::Ndk(_));
                    if ndk && net.phy_addr > 31 {
                        error(&mut issues, selection, "phy_addr", "PHY 地址须为 0 至 31。");
                    }
                    let manual_mac = !ndk || net.mac_source == MacSource::Project;
                    if manual_mac
                        && network::mac_octets(&net.mac).is_some_and(|m| !mac_addresses.insert(m))
                    {
                        error(
                            &mut issues,
                            selection,
                            "mac",
                            "此 MAC 地址已被其他网络接口使用。",
                        );
                    }
                    for (field, message) in network::validate(net, manual_mac) {
                        error(&mut issues, selection, field, &message);
                    }
                    None
                }
                PeripheralSettings::Sci(serial) => {
                    if SCI_MODULES.contains(&serial.module.as_str()) {
                        claim(
                            &mut claims,
                            &mut issues,
                            target.id,
                            format!("sci-module:{}", serial.module),
                            selection,
                            "module",
                            &peripheral.name,
                        );
                    }
                    // Resource claims remain discoverable even when another field is invalid.
                    for (field, value, choices) in [
                        ("rx_gpio", &serial.rx_gpio, sci_pins(&serial.module, false)),
                        ("tx_gpio", &serial.tx_gpio, sci_pins(&serial.module, true)),
                        ("ctrl_gpio", &serial.ctrl_gpio, control_pins()),
                    ] {
                        if value != "None" && choices.contains(value) {
                            let pin = value.strip_prefix("GPIO").unwrap();
                            claim(
                                &mut claims,
                                &mut issues,
                                target.id,
                                format!("gpio:{pin}"),
                                selection,
                                field,
                                &peripheral.name,
                            );
                        }
                    }
                    match sci::describe(serial) {
                        Ok(descriptor) => Some(descriptor),
                        Err(errors) => {
                            for (field, message) in errors {
                                error(&mut issues, selection, field, &message);
                            }
                            None
                        }
                    }
                }
            };
            peripherals.push(ResolvedPeripheral {
                id: peripheral.id,
                settings: peripheral.settings.clone(),
                sci,
            });
        }
        targets.push(ResolvedTarget {
            id: target.id,
            kind: target.kind,
            c6655: target.c6655,
            board_source: target.board_source.clone(),
            custom_files,
            package: target.package.clone(),
            abi: target.abi.clone(),
            peripherals,
        });
    }
    let valid = !issues.iter().any(|issue| issue.severity == Severity::Error);
    Resolution {
        issues,
        resolved: valid.then_some(ResolvedProject { targets, instances }),
    }
}

pub fn typed_prefix(name: &str) -> String {
    name.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            let first = chars.next().unwrap();
            first.to_ascii_uppercase().to_string() + chars.as_str()
        })
        .collect()
}

fn normalized_ip(value: &str) -> String {
    canonical_ip(value).unwrap_or_else(|| value.into())
}
fn check_port(issues: &mut Vec<Issue>, selection: Selection, port: u16) {
    if port == 0 {
        error(issues, selection, "port", "端口须为1至65535。");
    }
}
fn check_udp_limit(issues: &mut Vec<Issue>, algorithm: &Algorithm) {
    if algorithm.payload_limit > 1468 {
        error(
            issues,
            Selection::Algorithm(algorithm.id),
            "payload_limit",
            "UDP 最大载荷不能超过1468字节。",
        );
    }
}
fn claim(
    claims: &mut HashMap<(Id, String), String>,
    issues: &mut Vec<Issue>,
    target: Id,
    key: String,
    selection: Selection,
    field: &'static str,
    owner: &str,
) {
    if let Some(prior) = claims.get(&(target, key.clone())) {
        error(
            issues,
            selection,
            field,
            &format!("资源已被“{prior}”占用。"),
        );
    } else {
        claims.insert((target, key), owner.into());
    }
}
pub(super) fn error(
    issues: &mut Vec<Issue>,
    selection: Selection,
    field: &'static str,
    message: &str,
) {
    issues.push(Issue {
        severity: Severity::Error,
        selection,
        field,
        message: message.into(),
    });
}

fn check_identities(project: &Project, issues: &mut Vec<Issue>) {
    let mut target_ids = HashSet::new();
    for target in &project.targets {
        if target.id == 0 || !target_ids.insert(target.id) {
            error(
                issues,
                Selection::Target(target.id),
                "name",
                "板卡编号须为非零唯一值。",
            );
        }
        let mut ids = HashSet::new();
        for peripheral in &target.peripherals {
            if peripheral.id == 0 || !ids.insert(peripheral.id) {
                error(
                    issues,
                    Selection::Peripheral {
                        target: target.id,
                        peripheral: peripheral.id,
                    },
                    "name",
                    "外设编号须在板卡内唯一。",
                );
            }
        }
    }
    let mut device_ids = HashSet::new();
    for device in &project.io_devices {
        let selection = Selection::IoDevice(device.id);
        if device.id == 0 || !device_ids.insert(device.id) {
            error(issues, selection, "name", "IoDevice 编号须为非零唯一值。");
        }
        if let Some(id) = device.target_id {
            if project.target(id).is_none() {
                error(issues, selection, "binding", "引用的板卡不存在。");
            }
        }
        if let Some(id) = device.peripheral_id {
            if device
                .target_id
                .and_then(|target| project.peripheral(target, id))
                .is_none()
            {
                error(issues, selection, "binding", "引用的外设不存在。");
            }
        }
    }
    let mut algorithm_ids = HashSet::new();
    for algorithm in &project.algorithms {
        if algorithm.id == 0 || !algorithm_ids.insert(algorithm.id) {
            error(
                issues,
                Selection::Algorithm(algorithm.id),
                "name",
                "算法编号须为非零唯一值。",
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Algorithm, IoDevice, Variable, VariableType};
    fn project(directory: &std::path::Path) -> Project {
        Project {
            project_id: uuid::Uuid::new_v4().to_string(),
            counters: IdCounters {
                target: 1,
                io_device: 1,
                algorithm: 1,
                peripheral: 1,
            },
            name: "验证项目".into(),
            dsp_output: crate::project_paths::normalize_path(
                directory.join("dsp").to_str().unwrap(),
            )
            .unwrap(),
            build: Default::default(),
            sfun_output: crate::project_paths::normalize_path(
                directory.join("sfun").to_str().unwrap(),
            )
            .unwrap(),
            targets: vec![Target {
                ccs: Default::default(),
                board_source: Default::default(),
                custom_files: Vec::new(),
                id: 1,
                name: "板卡 A".into(),
                kind: TargetKind::F28377D,
                c6655: None,
                package: "PTP".into(),
                abi: "eabi".into(),
                peripherals: vec![Peripheral {
                    id: 1,
                    name: "W5300".into(),
                    settings: PeripheralSettings::W5300(default_network()),
                }],
            }],
            io_devices: vec![IoDevice {
                id: 1,
                name: "通信1".into(),
                target_id: Some(1),
                peripheral_id: Some(1),
                channel: Channel::W5300Tcp {
                    socket: 0,
                    port: 5000,
                },
            }],
            algorithms: vec![Algorithm {
                id: 1,
                name: "电流环".into(),
                generated_name: "current_loop".into(),
                io_device_id: Some(1),
                sample_time: 0.0001,
                payload_limit: 1024,
                interface_hash: 0,
                source: Default::default(),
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
            }],
        }
    }
    fn add_algorithm(project: &mut Project, device: IoDevice) {
        let mut algorithm = project.algorithms[0].clone();
        algorithm.id = device.id;
        algorithm.generated_name = format!("loop_{}", device.id);
        algorithm.io_device_id = Some(device.id);
        project.algorithms.push(algorithm);
        project.io_devices.push(device);
    }
    #[test]
    fn tcp_udp_share_socket_pool_but_boards_have_independent_resources() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = project(directory.path());
        add_algorithm(
            &mut project,
            IoDevice {
                id: 2,
                name: "通信2".into(),
                target_id: Some(1),
                peripheral_id: Some(1),
                channel: Channel::W5300Udp {
                    socket: 0,
                    port: 5001,
                },
            },
        );
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "socket")
        );
        let mut second = project.targets[0].clone();
        second.id = 2;
        if let PeripheralSettings::W5300(network) = &mut second.peripherals[0].settings {
            network.ip = "192.168.1.101".into();
            network.mac = "00:08:DC:01:02:04".into();
        }
        project.targets.push(second);
        project.io_devices[1].target_id = Some(2);
        let valid = resolve(&project);
        assert!(valid.resolved.is_some(), "{:?}", valid.issues);
        assert_eq!(valid.resolved.unwrap().targets.len(), 2);
    }
    #[test]
    fn unused_peripherals_are_excluded_and_active_gpio_conflicts_are_reported() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = project(directory.path());
        project.targets[0].peripherals.push(Peripheral {
            id: 2,
            name: "SCI-A".into(),
            settings: PeripheralSettings::Sci(default_serial("SCI-A")),
        });
        let resolved = resolve(&project).resolved.unwrap();
        assert_eq!(resolved.targets[0].peripherals.len(), 1);
        add_algorithm(
            &mut project,
            IoDevice {
                id: 2,
                name: "串口".into(),
                target_id: Some(1),
                peripheral_id: Some(2),
                channel: Channel::Serial,
            },
        );
        if let PeripheralSettings::Sci(serial) = &mut project.targets[0].peripherals[1].settings {
            serial.rx_gpio = "GPIO28".into();
            serial.tx_gpio = "GPIO8".into();
        }
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "rx_gpio" && issue.message.contains("W5300"))
        );
        if let PeripheralSettings::Sci(serial) = &mut project.targets[0].peripherals[1].settings {
            serial.rx_gpio = "GPIO9".into();
        }
        assert!(resolve(&project).resolved.is_some());
    }
    #[test]
    fn sci_warns_only_when_a_single_frame_exceeds_the_default_timeout() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = project(directory.path());
        let mut serial = default_serial("SCI-A");
        serial.rx_gpio = "GPIO9".into();
        serial.tx_gpio = "GPIO8".into();
        serial.baud = 9600;
        project.targets[0].peripherals[0].settings = PeripheralSettings::Sci(serial);
        project.io_devices[0].channel = Channel::Serial;

        // At 9600 baud, 960 octets take one second. Each step frame adds 8 octets.
        for (input, output, warn) in [(128, 128, false), (239, 1, true), (1, 239, true)] {
            project.algorithms[0].inputs[0].dimension = input;
            project.algorithms[0].outputs[0].dimension = output;
            let result = resolve_content(&project);
            assert!(result.resolved.is_some());
            assert_eq!(
                result
                    .issues
                    .iter()
                    .any(|issue| issue.severity == Severity::Warning && issue.field == "baud"),
                warn
            );
        }
    }
    #[test]
    fn ndk_channels_have_one_stack_port_scope_and_udp_payload_limit() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = project(directory.path());
        project.targets[0].kind = TargetKind::C6655;
        project.targets[0].c6655 = Some(C6655Config::default());
        project.targets[0].peripherals[0].settings = PeripheralSettings::Ndk(default_network());
        project.io_devices[0].channel = Channel::NdkUdp { port: 5000 };
        add_algorithm(
            &mut project,
            IoDevice {
                id: 2,
                name: "UDP2".into(),
                target_id: Some(1),
                peripheral_id: Some(1),
                channel: Channel::NdkUdp { port: 5000 },
            },
        );
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "port")
        );
        project.io_devices[1].channel = Channel::NdkUdp { port: 5001 };
        assert!(resolve(&project).resolved.is_some());
        project.algorithms[1].payload_limit = 1470;
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "payload_limit")
        );
        project.algorithms[1].payload_limit = 1024;
        for id in 3..=17 {
            add_algorithm(
                &mut project,
                IoDevice {
                    id,
                    name: format!("UDP{id}"),
                    target_id: Some(1),
                    peripheral_id: Some(1),
                    channel: Channel::NdkUdp {
                        port: 5000 + id as u16,
                    },
                },
            );
        }
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.message.contains("16"))
        );
    }
    #[test]
    fn generated_names_and_output_roots_cannot_alias() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = project(directory.path());
        project.algorithms[0].generated_name = "test_case".into();
        add_algorithm(
            &mut project,
            IoDevice {
                id: 2,
                name: "UDP2".into(),
                target_id: Some(1),
                peripheral_id: Some(1),
                channel: Channel::W5300Udp {
                    socket: 1,
                    port: 5001,
                },
            },
        );
        project.algorithms[1].generated_name = "TestCase".into();
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "generated_name")
        );
        project.algorithms[1].generated_name = "second".into();
        project.sfun_output = project.dsp_output.clone();
        assert!(
            resolve(&project)
                .issues
                .iter()
                .any(|issue| issue.field == "dsp_output")
        );
    }
}
