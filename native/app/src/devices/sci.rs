use super::DEFAULT_TRANSFER_TIMEOUT_MS;
use crate::{interface::InterfaceReport, model::Serial};
use serde::Deserialize;
use std::sync::OnceLock;

pub const SCI_MODULES: &[&str] = &["SCI-A", "SCI-B", "SCI-C", "SCI-D"];
pub const SCI_BAUDS: &[u32] = &[9600, 19200, 38400, 57600, 115200];
pub const LSPCLK_HZ: f64 = 50_000_000.;

#[derive(Clone, Debug)]
pub struct BaudReport {
    pub brr: u16,
    pub actual_baud: f64,
    pub signed_error_baud: f64,
    pub signed_relative_error_ratio: f64,
}

pub fn baud(requested: u32) -> Result<BaudReport, String> {
    if requested == 0 {
        return Err("波特率须大于零。".into());
    }
    let requested = f64::from(requested);
    let ideal = LSPCLK_HZ / (8. * requested) - 1.;
    let a = ideal.floor().clamp(1., 65535.) as u16;
    let b = ideal.ceil().clamp(1., 65535.) as u16;
    let actual = |brr| LSPCLK_HZ / (8. * (f64::from(brr) + 1.));
    let brr = if (actual(a) - requested).abs() <= (actual(b) - requested).abs() {
        a
    } else {
        b
    };
    let actual_baud = actual(brr);
    Ok(BaudReport {
        brr,
        actual_baud,
        signed_error_baud: actual_baud - requested,
        signed_relative_error_ratio: (actual_baud - requested) / requested,
    })
}

pub(super) fn timeout_warning(requested: u32, layout: &InterfaceReport) -> Option<String> {
    if !SCI_BAUDS.contains(&requested) {
        return None;
    }
    // 8N1 uses ten bits per octet. Each direction has its own transmitter and deadline.
    let wire_ms = |octets: u32, rate: f64| f64::from(octets) * 10.0 * 1000.0 / rate;
    let input_ms = wire_ms(layout.rx_frame_octets, f64::from(requested));
    let output_ms = wire_ms(layout.tx_frame_octets, baud(requested).ok()?.actual_baud);
    (input_ms.max(output_ms) > f64::from(DEFAULT_TRANSFER_TIMEOUT_MS)).then(|| {
        format!(
            "SCI 输入帧约 {input_ms:.1} ms，输出帧约 {output_ms:.1} ms，默认超时 {DEFAULT_TRANSFER_TIMEOUT_MS} ms。请提高波特率或延长超时。"
        )
    })
}

#[derive(Deserialize)]
struct Capability {
    sci_modules: Vec<Module>,
    gpio_capabilities: Vec<Gpio>,
}
#[derive(Deserialize)]
struct Module {
    id: String,
    rx_endpoints: Vec<Endpoint>,
    tx_endpoints: Vec<Endpoint>,
}
#[derive(Clone, Deserialize)]
struct Endpoint {
    gpio: u16,
    mux_selection: u16,
}
#[derive(Deserialize)]
struct Gpio {
    gpio: u16,
}

fn capability() -> Result<&'static Capability, String> {
    static CAPABILITY: OnceLock<Result<Capability, String>> = OnceLock::new();
    CAPABILITY
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../../dsp/targets/f28377d/TMS320F28377D_PTP.json"
            ))
            .map_err(|error| format!("无法读取 F28377D 引脚能力：{error}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub fn sci_pins(module: &str, transmit: bool) -> Vec<String> {
    capability()
        .ok()
        .and_then(|cap| cap.sci_modules.iter().find(|item| item.id == module))
        .map(|item| {
            if transmit {
                &item.tx_endpoints
            } else {
                &item.rx_endpoints
            }
        })
        .into_iter()
        .flatten()
        .map(|endpoint| format!("GPIO{}", endpoint.gpio))
        .collect()
}

pub fn control_pins() -> Vec<String> {
    std::iter::once("None".into())
        .chain(capability().ok().into_iter().flat_map(|cap| {
            cap.gpio_capabilities
                .iter()
                .map(|pin| format!("GPIO{}", pin.gpio))
        }))
        .collect()
}

pub fn default_serial(module: &str) -> Serial {
    Serial {
        module: module.into(),
        baud: 57600,
        rx_gpio: String::new(),
        tx_gpio: String::new(),
        rx_pin_type: "Pull-up".into(),
        rx_qualification: "Async".into(),
        tx_pin_type: "Pull-up".into(),
        ctrl_gpio: "None".into(),
        ctrl_pin_type: "Standard".into(),
        ctrl_tx_active_level: "High".into(),
    }
}

#[derive(Clone, Debug)]
pub struct SciDescriptor {
    pub module_enum: &'static str,
    pub brr: u16,
    pub rx_gpio: u16,
    pub rx_mux: u16,
    pub rx_pin_type_enum: &'static str,
    pub rx_qualification_enum: &'static str,
    pub tx_gpio: u16,
    pub tx_mux: u16,
    pub tx_pin_type_enum: &'static str,
    pub ctrl_gpio: u16,
    pub ctrl_pin_type_enum: &'static str,
    pub ctrl_active_level_enum: &'static str,
}

pub fn describe(serial: &Serial) -> Result<SciDescriptor, Vec<(&'static str, String)>> {
    let mut errors = Vec::new();
    let cap = match capability() {
        Ok(cap) => cap,
        Err(message) => return Err(vec![("module", message)]),
    };
    let module = cap.sci_modules.iter().find(|item| item.id == serial.module);
    if module.is_none() {
        errors.push(("module", "请选择 SCI-A 至 SCI-D。".into()));
    }
    if !SCI_BAUDS.contains(&serial.baud) {
        errors.push(("baud", "请选择支持的波特率。".into()));
    }
    let endpoint = |value: &str, entries: &[Endpoint]| {
        entries
            .iter()
            .find(|pin| format!("GPIO{}", pin.gpio) == value)
            .cloned()
    };
    let rx = module.and_then(|item| endpoint(&serial.rx_gpio, &item.rx_endpoints));
    let tx = module.and_then(|item| endpoint(&serial.tx_gpio, &item.tx_endpoints));
    if rx.is_none() {
        errors.push(("rx_gpio", "请选择此 SCI 外设支持的 RX 引脚。".into()));
    }
    if tx.is_none() {
        errors.push(("tx_gpio", "请选择此 SCI 外设支持的 TX 引脚。".into()));
    }
    let ctrl = if serial.ctrl_gpio == "None" {
        Some(u16::MAX)
    } else {
        cap.gpio_capabilities
            .iter()
            .find(|pin| format!("GPIO{}", pin.gpio) == serial.ctrl_gpio)
            .map(|pin| pin.gpio)
    };
    if ctrl.is_none() {
        errors.push(("ctrl_gpio", "请选择可用控制引脚或无。".into()));
    }
    let pin_type = |value: &str| match value {
        "Standard" => Some("F28377D_SCI_PIN_STANDARD"),
        "Pull-up" => Some("F28377D_SCI_PIN_PULLUP"),
        _ => None,
    };
    for (key, value) in [
        ("rx_pin_type", &serial.rx_pin_type),
        ("tx_pin_type", &serial.tx_pin_type),
        ("ctrl_pin_type", &serial.ctrl_pin_type),
    ] {
        if pin_type(value).is_none() {
            errors.push((key, "引脚类型须为 Standard 或 Pull-up。".into()));
        }
    }
    let qualification = match serial.rx_qualification.as_str() {
        "Sync" => Some("F28377D_SCI_QUALIFICATION_SYNC"),
        "Async" => Some("F28377D_SCI_QUALIFICATION_ASYNC"),
        _ => {
            errors.push(("rx_qualification", "RX 采样方式须为 Sync 或 Async。".into()));
            None
        }
    };
    let polarity = match serial.ctrl_tx_active_level.as_str() {
        "Low" => Some("F28377D_SCI_CTRL_TX_ACTIVE_LOW"),
        "High" => Some("F28377D_SCI_CTRL_TX_ACTIVE_HIGH"),
        _ => {
            errors.push(("ctrl_level", "发送有效电平须为 Low 或 High。".into()));
            None
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }
    let rx = rx.unwrap();
    let tx = tx.unwrap();
    let module_enum = match serial.module.as_str() {
        "SCI-A" => "F28377D_SCI_MODULE_A",
        "SCI-B" => "F28377D_SCI_MODULE_B",
        "SCI-C" => "F28377D_SCI_MODULE_C",
        _ => "F28377D_SCI_MODULE_D",
    };
    Ok(SciDescriptor {
        module_enum,
        brr: baud(serial.baud).unwrap().brr,
        rx_gpio: rx.gpio,
        rx_mux: rx.mux_selection,
        rx_pin_type_enum: pin_type(&serial.rx_pin_type).unwrap(),
        rx_qualification_enum: qualification.unwrap(),
        tx_gpio: tx.gpio,
        tx_mux: tx.mux_selection,
        tx_pin_type_enum: pin_type(&serial.tx_pin_type).unwrap(),
        ctrl_gpio: ctrl.unwrap(),
        ctrl_pin_type_enum: pin_type(&serial.ctrl_pin_type).unwrap(),
        ctrl_active_level_enum: polarity.unwrap(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn baud_and_capability_preserve_existing_device_facts() {
        let calculated = baud(57600).unwrap();
        assert_eq!(calculated.brr, 108);
        assert!((calculated.actual_baud - 57339.4495412844).abs() < 1e-6);
        assert_eq!(baud(115200).unwrap().brr, 53);
        assert!(baud(0).is_err());
        assert!(sci_pins("SCI-A", false).contains(&"GPIO9".into()));
        assert!(!sci_pins("SCI-D", true).contains(&"GPIO8".into()));
        let mut serial = default_serial("SCI-A");
        serial.rx_gpio = "GPIO9".into();
        serial.tx_gpio = "GPIO8".into();
        let descriptor = describe(&serial).unwrap();
        assert_eq!(
            (descriptor.rx_mux, descriptor.tx_mux, descriptor.ctrl_gpio),
            (6, 6, 65535)
        );
        serial.rx_gpio = "GPIO09".into();
        assert!(describe(&serial).is_err());
    }
}
