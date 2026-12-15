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
    BoardSources,
    CustomFiles,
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
            (Selection::Target(_), "source_mode" | "source_path" | "source_builtin") => {
                Selection::BoardSources
            }
            (Selection::Target(_), "custom_files") => Selection::CustomFiles,
            (Selection::Algorithm(_), "source_mode" | "source_path" | "source_builtin") => {
                Selection::Sources
            }
            _ => self.selection,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub counters: IdCounters,
    pub name: String,
    pub dsp_output: String,
    pub sfun_output: String,
    #[serde(default, skip_serializing_if = "crate::matlab::Options::implicit")]
    pub build: crate::matlab::Options,
    pub targets: Vec<Target>,
    pub algorithms: Vec<Algorithm>,
    pub io_devices: Vec<IoDevice>,
}

/// Last assigned numbers, including objects no longer in the project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdCounters {
    pub target: Id,
    pub peripheral: Id,
    pub io_device: Id,
    pub algorithm: Id,
}

impl IdCounters {
    pub fn from_project(project: &Project) -> Self {
        Self {
            target: project
                .targets
                .iter()
                .map(|t| t.id)
                .max()
                .unwrap_or_default(),
            peripheral: project
                .targets
                .iter()
                .flat_map(|t| &t.peripherals)
                .map(|p| p.id)
                .max()
                .unwrap_or_default(),
            io_device: project
                .io_devices
                .iter()
                .map(|d| d.id)
                .max()
                .unwrap_or_default(),
            algorithm: project
                .algorithms
                .iter()
                .map(|a| a.id)
                .max()
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct C6655Config {
    pub cpu_mhz: u32,
    pub ddr3_base: u32,
    pub ddr3_size_mib: u32,
}

impl Default for C6655Config {
    fn default() -> Self {
        Self {
            cpu_mhz: 1000,
            ddr3_base: 0x8000_0000,
            ddr3_size_mib: 512,
        }
    }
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
    #[serde(default, skip_serializing_if = "crate::ccs::Settings::implicit")]
    pub ccs: crate::ccs::Settings,
    #[serde(default, skip_serializing_if = "SourceConfig::is_default")]
    pub board_source: SourceConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_files: Vec<CustomFile>,
    pub id: Id,
    pub name: String,
    pub kind: TargetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c6655: Option<C6655Config>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacSource {
    #[default]
    Efuse,
    Project,
    Board,
}

impl MacSource {
    fn is_default(&self) -> bool {
        *self == Self::Efuse
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Efuse => "芯片 eFuse",
            Self::Project => "工程指定",
            Self::Board => "板级提供",
        }
    }
}

pub const fn default_phy_address() -> u8 {
    1
}
fn is_default_phy_address(value: &u8) -> bool {
    *value == default_phy_address()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    #[serde(
        default = "default_phy_address",
        skip_serializing_if = "is_default_phy_address"
    )]
    pub phy_addr: u8,
    #[serde(default, skip_serializing_if = "MacSource::is_default")]
    pub mac_source: MacSource,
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
    Manual,
    /// Old V5 projects must explicitly choose a new mode.
    ExternalReference,
}

impl SourceMode {
    pub const ALL: [Self; 3] = [Self::GeneratedExample, Self::ExternalCopy, Self::Manual];
    pub fn label(self) -> &'static str {
        match self {
            Self::GeneratedExample => "内置源码",
            Self::ExternalCopy => "外部源码",
            Self::Manual => "手动导入",
            Self::ExternalReference => "请重新选择",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceConfig {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "source_builtin"
    )]
    pub builtin: Option<String>,
    #[serde(rename = "source_mode")]
    pub mode: SourceMode,
    #[serde(rename = "source_path")]
    pub path: String,
}
impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            builtin: None,
            mode: SourceMode::GeneratedExample,
            path: String::new(),
        }
    }
}
impl SourceConfig {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn select(&mut self, mode: SourceMode) {
        if matches!(mode, SourceMode::Manual | SourceMode::GeneratedExample) {
            self.path.clear();
        }
        self.mode = mode;
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomFile {
    pub source_path: String,
    pub directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init: Option<InitFunction>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InitFunction {
    pub name: String,
    pub return_type: InitReturn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InitReturn {
    Void,
    Int,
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
    #[serde(flatten)]
    pub source: SourceConfig,
    pub inputs: Vec<Variable>,
    pub outputs: Vec<Variable>,
}

impl Project {
    pub fn new() -> Self {
        Self {
            project_id: uuid::Uuid::new_v4().to_string(),
            counters: IdCounters::default(),
            name: "未命名项目".into(),
            dsp_output: String::new(),
            build: Default::default(),
            sfun_output: String::new(),
            targets: Vec::new(),
            algorithms: Vec::new(),
            io_devices: Vec::new(),
        }
    }

    pub fn detach_outputs(&mut self) {
        self.project_id = uuid::Uuid::new_v4().to_string();
        self.dsp_output.clear();
        self.sfun_output.clear();
    }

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
