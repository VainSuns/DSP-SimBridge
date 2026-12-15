//! Example configuration, loaded explicitly; never opens a device.
use crate::model::*;

pub fn project() -> Project {
    let mut devices = Vec::new();
    let mut make_algorithm = |id, name, generated_name, binding: Option<(Id, Id)>, channel| {
        devices.push(IoDevice {
            id,
            name: format!("PIL_{}", id),
            target_id: binding.map(|(t, _)| t),
            peripheral_id: binding.map(|(_, p)| p),
            channel,
        });
        algorithm(id, name, generated_name)
    };
    let mut project = Project {
        project_id: uuid::Uuid::new_v4().to_string(),
        counters: IdCounters::default(),
        name: "多板卡 PIL 示例".into(),
        dsp_output: String::new(),
        build: Default::default(),
        sfun_output: String::new(),
        targets: vec![
            Target {
                ccs: Default::default(),
                board_source: Default::default(),
                custom_files: Vec::new(),
                id: 1,
                name: "板卡 A".into(),
                kind: TargetKind::F28377D,
                c6655: None,
                package: "PTP".into(),
                abi: "eabi".into(),
                peripherals: vec![
                    Peripheral {
                        id: 11,
                        name: "网络接口".into(),
                        settings: PeripheralSettings::W5300(network(
                            "192.168.1.100",
                            "00:08:DC:01:02:03",
                        )),
                    },
                    Peripheral {
                        id: 12,
                        name: "SCI-A".into(),
                        settings: PeripheralSettings::Sci(serial("SCI-A")),
                    },
                    Peripheral {
                        id: 13,
                        name: "SCI-B".into(),
                        settings: PeripheralSettings::Sci(serial("SCI-B")),
                    },
                ],
            },
            Target {
                ccs: Default::default(),
                board_source: Default::default(),
                custom_files: Vec::new(),
                id: 2,
                name: "板卡 B".into(),
                kind: TargetKind::C6655,
                c6655: Some(C6655Config::default()),
                package: String::new(),
                abi: "eabi".into(),
                peripherals: vec![Peripheral {
                    id: 21,
                    name: "网络接口".into(),
                    settings: PeripheralSettings::Ndk(network("192.168.1.101", "")),
                }],
            },
            Target {
                ccs: Default::default(),
                board_source: Default::default(),
                custom_files: Vec::new(),
                id: 3,
                name: "板卡 C".into(),
                kind: TargetKind::C6655,
                c6655: Some(C6655Config::default()),
                package: String::new(),
                abi: "eabi".into(),
                peripherals: vec![Peripheral {
                    id: 31,
                    name: "网络接口".into(),
                    settings: PeripheralSettings::Ndk(network("192.168.1.102", "")),
                }],
            },
        ],
        io_devices: Vec::new(),
        algorithms: vec![
            make_algorithm(
                101,
                "电流环",
                "current_loop",
                Some((1, 11)),
                Channel::W5300Tcp {
                    socket: 0,
                    port: 5000,
                },
            ),
            make_algorithm(
                102,
                "电压环",
                "voltage_loop",
                Some((1, 11)),
                Channel::W5300Udp {
                    socket: 1,
                    port: 5001,
                },
            ),
            make_algorithm(
                103,
                "状态估算",
                "state_estimator",
                Some((1, 12)),
                Channel::Serial,
            ),
            make_algorithm(
                104,
                "控制算法",
                "controller",
                Some((2, 21)),
                Channel::NdkUdp { port: 5000 },
            ),
            make_algorithm(
                105,
                "滤波算法",
                "filter",
                Some((2, 21)),
                Channel::NdkUdp { port: 5001 },
            ),
            make_algorithm(
                106,
                "观测器",
                "observer",
                Some((3, 31)),
                Channel::NdkUdp { port: 5000 },
            ),
        ],
    };
    project.io_devices = devices;
    project.counters = IdCounters::from_project(&project);
    project
}

pub fn network(ip: &str, mac: &str) -> Network {
    Network {
        mac: mac.into(),
        phy_addr: default_phy_address(),
        mac_source: MacSource::default(),
        ip: ip.into(),
        subnet: "255.255.255.0".into(),
        gateway: "192.168.1.1".into(),
    }
}

pub fn serial(module: &str) -> Serial {
    let mut serial = crate::devices::default_serial(module);
    if module == "SCI-A" {
        serial.rx_gpio = "GPIO9".into();
        serial.tx_gpio = "GPIO8".into();
    }
    serial
}

pub fn algorithm(id: Id, name: &str, generated_name: &str) -> Algorithm {
    Algorithm {
        id,
        name: name.into(),
        generated_name: generated_name.into(),
        interface_hash: 0,
        io_device_id: Some(id),
        sample_time: 1e-4,
        payload_limit: 1024,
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
    }
}
