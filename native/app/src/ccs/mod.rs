use crate::model::{Project, Target, TargetKind};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub mod runner;
pub mod ui;
pub const PROFILE: &str =
    "C6655 / CCS 9.3 / CGT 8.3.5 / XDC 3.60.02.34 / BIOS 6.76.03.01 / NDK 3.61.01.01 / PDK 2.0.16";
pub fn data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("C2837xBlock")
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flash: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_cmd: Option<String>,
    pub name: String,
    pub environment: String,
    // Old project files explicitly stored the C6655 default even though the
    // active toolchain is determined by TargetKind.
    #[serde(skip_serializing_if = "default_profile")]
    pub profile: String,
}
fn default_profile(profile: &str) -> bool {
    profile == PROFILE
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            flash: false,
            custom_cmd: None,
            name: String::new(),
            environment: String::new(),
            profile: PROFILE.into(),
        }
    }
}

impl Settings {
    pub fn implicit(&self) -> bool {
        self.enabled
            && !self.flash
            && self.custom_cmd.is_none()
            && self.name.is_empty()
            && self.environment.is_empty()
            && self.profile == PROFILE
    }
}

pub const CPU1_CMD: &str = "linker/F28377D_cpu1.cmd";

pub fn name(project: &Project, t: &Target) -> Result<String, String> {
    let name = if t.ccs.name.trim().is_empty() {
        let stem = project
            .name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("_");
        format!("{}_{}", if stem.is_empty() { "PIL" } else { &stem }, t.id)
    } else {
        t.ccs.name.trim().to_owned()
    };
    if !crate::sources::valid_component(&name)
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        || name.starts_with('-')
    {
        return Err("CCS 工程名请使用字母、数字、下划线或连字符，不能以连字符开头。".into());
    }
    Ok(name)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Environment {
    #[serde(default = "legacy_kind")]
    pub kind: TargetKind,
    pub id: String,
    pub label: String,
    pub ccs: PathBuf,
    pub sdk: PathBuf,
}
fn legacy_kind() -> TargetKind {
    TargetKind::C6655
}
impl Environment {
    pub fn detect(kind: TargetKind) -> Self {
        let roots = [
            "C:/ti",
            "E:/CodeComposerStudio",
            "D:/CodeComposerStudio",
            "C:/CodeComposerStudio",
            "D:/ti",
            "E:/ti",
        ];
        let find = |parts: &[&str]| {
            roots
                .iter()
                .flat_map(|r| parts.iter().map(move |s| Path::new(r).join(s)))
                .find(|p| p.is_dir())
                .unwrap_or_default()
        };
        if kind == TargetKind::F28377D {
            return Self {
                kind,
                id: "auto-f28377d".into(),
                label: "F28377D_C2000Ware".into(),
                ccs: find(&["CCS12.7", "ccs1270"]),
                sdk: find(&["C2000Ware/C2000Ware_5_04_00_00", "C2000Ware_5_04_00_00"]),
            };
        }
        Self {
            kind,
            id: "auto".into(),
            label: "C6655_PSDK".into(),
            ccs: find(&["CCS9.3", "ccs930"]),
            sdk: find(&["ti_processor_sdk_rtos_c665x_evm"]),
        }
    }
    pub fn check(&self) -> Result<(), String> {
        if self.label.trim().is_empty()
            || !self.ccs.is_absolute()
            || !self.sdk.is_absolute()
            || self.sdk.to_string_lossy().contains(';')
        {
            return Err("请设置环境名称、CCS 与 SDK 的绝对路径。".into());
        }
        if self.kind == TargetKind::F28377D {
            let device = self.sdk.join("device_support/f2837xd");
            for path in [
                self.ccs.join("ccs/eclipse/eclipsec.exe"),
                self.ccs
                    .join("ccs/tools/compiler/ti-cgt-c2000_22.6.1.LTS/bin/cl2000.exe"),
                device.join("common/include/F28x_Project.h"),
                device.join("common/source/F2837xD_SysCtrl.c"),
                device.join("headers/cmd/F2837xD_Headers_nonBIOS_cpu1.cmd"),
            ] {
                if !path.is_file() {
                    return Err(format!("未找到 {}", path.display()));
                }
            }
            return Ok(());
        }
        for path in [
            "ccs/eclipse/eclipsec.exe",
            "ccs/eclipse/jre/bin/server/jvm.dll",
            "ccs/tools/compiler/ti-cgt-c6000_8.3.5/bin/cl6x.exe",
            "xdctools_3_60_02_34_core/xs.exe",
        ]
        .map(|s| self.ccs.join(s))
        .into_iter()
        .chain(
            [
                "bios_6_76_03_01/packages/ti/posix/ccs/sys/time.h",
                "bios_6_76_03_01/packages/ti/platforms/evm6657/Platform.xdc",
                "ndk_3_61_01_01/packages/ti/ndk/inc/socketndk.h",
                "ndk_3_61_01_01/packages/ti/ndk/hal/eth_stub/lib/hal_eth_stub.ae66",
                "pdk_c665x_2_0_16/packages/ti/transport/ndk/nimu/src/v0/nimu_eth.h",
                "pdk_c665x_2_0_16/packages/ti/csl/lib/c6657/c66/release/ti.csl.ae66",
                "pdk_c665x_2_0_16/packages/ti/drv/emac/lib/c66/release/ti.drv.emac.ae66",
            ]
            .map(|s| self.sdk.join(s)),
        ) {
            if !path.is_file() {
                return Err(format!("未找到 {}", path.display()));
            }
        }
        Ok(())
    }
}
pub fn load() -> Result<Vec<Environment>, String> {
    let mut list: Vec<Environment> = match fs::read(data().join("environments.json")) {
        Ok(bytes) => {
            let values: Vec<serde_json::Value> =
                serde_json::from_slice(&bytes).map_err(|e| format!("环境配置损坏 {e}"))?;
            let legacy = !values.is_empty() && values.iter().all(|v| v.get("kind").is_none());
            let list = values
                .into_iter()
                .map(serde_json::from_value)
                .collect::<Result<Vec<Environment>, _>>()
                .map_err(|e| format!("环境配置损坏 {e}"))?;
            // Only auto-add the second platform when upgrading a legacy file.
            if !legacy {
                return Ok(list);
            }
            list
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    let c2000 = Environment::detect(TargetKind::F28377D);
    let available = c2000.check().is_ok();
    if list.is_empty() {
        let c6655 = Environment::detect(TargetKind::C6655);
        if !available || c6655.check().is_ok() {
            list.push(c6655);
        }
    }
    if available {
        list.push(c2000);
    }
    Ok(list)
}
pub fn save(list: &[Environment]) -> Result<(), String> {
    let root = data();
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(&root).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut tmp, list).map_err(|e| e.to_string())?;
    tmp.persist(root.join("environments.json"))
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn resolve(t: &Target) -> Result<Environment, String> {
    let s = &t.ccs;
    if s.profile != PROFILE {
        return Err(format!("暂不支持开发环境 {}", s.profile));
    }
    let list: Vec<_> = load()?.into_iter().filter(|e| e.kind == t.kind).collect();
    if let Some(e) = list.iter().find(|e| e.id == s.environment) {
        e.check()?;
        return Ok(e.clone());
    }
    if !s.environment.is_empty() && t.kind == TargetKind::F28377D {
        return Err("请重新关联 F28377D 开发环境。".into());
    }
    let mut valid = list.iter().filter(|e| e.check().is_ok());
    match (valid.next(), valid.next()) {
        (Some(e), None) => Ok(e.clone()),
        (None, _) if t.kind == TargetKind::F28377D => {
            Err("请先设置 F28377D 的 CCS 和 C2000Ware 路径。".into())
        }
        (None, _) => Err("没有可用的 C6655 开发环境，请先设置 CCS 和 Processor SDK 路径。".into()),
        _ => Err("存在多个可用环境，请为目标选择开发环境。".into()),
    }
}
// Ignore indentation and attribute order. Keep element order (include/link search priority).
pub fn xml_digest(bytes: &[u8]) -> Option<String> {
    use quick_xml::{Reader, events::Event};
    use sha2::{Digest, Sha256};
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().expand_empty_elements = true;
    let mut hash = Sha256::new();
    let mut push = |data: &[u8]| {
        hash.update((data.len() as u64).to_le_bytes());
        hash.update(data);
    };
    loop {
        match reader.read_event().ok()? {
            Event::Eof => break,
            Event::Start(e) => {
                push(b"start");
                push(e.name().as_ref());
                let mut attrs = Vec::new();
                for a in e.attributes() {
                    let a = a.ok()?;
                    attrs.push((a.key.as_ref().to_vec(), a.value.into_owned()));
                }
                attrs.sort();
                for (k, v) in attrs {
                    push(b"attr");
                    push(&k);
                    push(&v);
                }
            }
            Event::End(e) => {
                push(b"end");
                push(e.name().as_ref());
            }
            Event::Text(t) if t.iter().all(u8::is_ascii_whitespace) => (),
            Event::Decl(_) => (),
            e => {
                push(b"data");
                push(e.as_ref());
            }
        }
    }
    Some(format!("{:x}", hash.finalize()))
}
