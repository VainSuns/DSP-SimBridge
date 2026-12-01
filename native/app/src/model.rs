//! Project configuration and UI object references; device rules live outside the model.
use serde::{Deserialize, Serialize};

pub type Id = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selection {
    Project,
    Target(Id),
    Peripheral { target: Id, peripheral: Id },
    Algorithm(Id),
    IoDevice(Id),
    Sources,
    Generation,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub selection: Selection,
    pub field: &'static str,
    pub message: String,
}

impl Issue {
    pub fn editor(&self) -> Selection {
        match (self.selection, self.field) {
            (Selection::Algorithm(_), "source_mode" | "source_path") => Selection::Sources,
            _ => self.selection,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
    pub dsp_output: String,
    pub sfun_output: String,
    pub targets: Vec<Target>,
    pub algorithms: Vec<Algorithm>,
    pub io_devices: Vec<IoDevice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetKind {
    F28377D,
    C6655,
}

impl TargetKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::F28377D => "F28377D",
            Self::C6655 => "C6655",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub id: Id,
    pub name: String,
    pub kind: TargetKind,
    pub package: String,
    pub abi: String,
    pub peripherals: Vec<Peripheral>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peripheral {
    pub id: Id,
    pub name: String,
    pub settings: PeripheralSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "settings",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum PeripheralSettings {
    W5300(Network),
    Sci(Serial),
    Ndk(Network),
}

impl PeripheralSettings {
    pub fn label(&self) -> &'static str {
        match self {
            Self::W5300(_) => "W5300",
            Self::Sci(_) => "SCI",
            Self::Ndk(_) => "UDP",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    pub mac: String,
    pub ip: String,
    pub subnet: String,
    pub gateway: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Serial {
    pub module: String,
    pub baud: u32,
    pub rx_gpio: String,
    pub tx_gpio: String,
    pub rx_pin_type: String,
    pub rx_qualification: String,
    pub tx_pin_type: String,
    pub ctrl_gpio: String,
    pub ctrl_pin_type: String,
    pub ctrl_tx_active_level: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Channel {
    W5300Tcp { socket: u16, port: u16 },
    W5300Udp { socket: u16, port: u16 },
    Serial,
    NdkUdp { port: u16 },
    Unassigned,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Self::W5300Tcp { .. } => "TCP",
            Self::W5300Udp { .. } | Self::NdkUdp { .. } => "UDP",
            Self::Serial => "串口",
            Self::Unassigned => "待配置",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceMode {
    GeneratedExample,
    ExternalCopy,
    ExternalReference,
}

impl SourceMode {
    pub const ALL: [Self; 3] = [
        Self::GeneratedExample,
        Self::ExternalCopy,
        Self::ExternalReference,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::GeneratedExample => "生成示例",
            Self::ExternalCopy => "复制外部源码",
            Self::ExternalReference => "引用外部源码",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariableType {
    Int16,
    Uint16,
    Int32,
    Uint32,
    Single,
    Double,
}

impl VariableType {
    pub const ALL: [Self; 6] = [
        Self::Int16,
        Self::Uint16,
        Self::Int32,
        Self::Uint32,
        Self::Single,
        Self::Double,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Int16 => "int16",
            Self::Uint16 => "uint16",
            Self::Int32 => "int32",
            Self::Uint32 => "uint32",
            Self::Single => "single",
            Self::Double => "double",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub name: String,
    pub data_type: VariableType,
    pub dimension: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IoDevice {
    pub id: Id,
    pub name: String,
    pub target_id: Option<Id>,
    pub peripheral_id: Option<Id>,
    pub channel: Channel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Algorithm {
    pub id: Id,
    pub name: String,
    pub generated_name: String,
    #[serde(default)]
    pub interface_hash: u32,
    pub io_device_id: Option<Id>,
    pub sample_time: f64,
    pub payload_limit: u32,
    pub source_mode: SourceMode,
    pub source_path: String,
    pub inputs: Vec<Variable>,
    pub outputs: Vec<Variable>,
}

impl Project {
    pub fn io_device(&self, id: Id) -> Option<&IoDevice> {
        self.io_devices.iter().find(|device| device.id == id)
    }
    pub fn device_for(&self, algorithm: &Algorithm) -> Option<&IoDevice> {
        algorithm.io_device_id.and_then(|id| self.io_device(id))
    }
    pub fn io_device_choices(&self) -> Vec<(Id, String)> {
        self.io_devices
            .iter()
            .map(|device| (device.id, device.name.clone()))
            .collect()
    }
    pub fn target(&self, id: Id) -> Option<&Target> {
        self.targets.iter().find(|target| target.id == id)
    }
    pub fn algorithm(&self, id: Id) -> Option<&Algorithm> {
        self.algorithms.iter().find(|algorithm| algorithm.id == id)
    }
    pub fn peripheral(&self, target: Id, peripheral: Id) -> Option<&Peripheral> {
        self.target(target)?
            .peripherals
            .iter()
            .find(|item| item.id == peripheral)
    }
}
