//! Project-wide shared peripheral and instance definitions.
use super::*;
use crate::devices::{ResolvedInstance, ResolvedTarget, SciDescriptor};
use std::fmt::Write;
pub(super) fn render(
    project: &Project,
    target: &ResolvedTarget,
    instances: &[&ResolvedInstance],
    root: &Path,
    result: &mut Build,
    w5300: bool,
    sci: bool,
) -> Result<(), String> {
    let c6655 = target.kind == TargetKind::C6655;
    let mut header = format!(
        "#ifndef PIL_PROJECT_H\n#define PIL_PROJECT_H\n#define PIL_PLATFORM_HAS_W5300 {}u\n#define PIL_PLATFORM_HAS_SCI {}u\n#define PIL_PLATFORM_CONFIG_EXTERN\n#define PIL_EXPECTED_CORE_API_VERSION 3u\n#include \"pil.h\"\n",
        u8::from(w5300),
        u8::from(sci)
    );
    if !c6655 {
        let mismatch = if target.abi == "eabi" {
            "!defined(__TI_EABI__)"
        } else {
            "defined(__TI_EABI__)"
        };
        writeln!(header,"#define PIL_PACKAGE_{} 1\n#if defined(__TI_COMPILER_VERSION__) && ({mismatch})\n#error \"Selected target ABI differs from the compiler ABI\"\n#endif",target.package).unwrap();
        let mut options = format!("--abi={}\n--define=CPU1\n", target.abi);
        let mut directories = vec![
            ".".to_owned(),
            "core".to_owned(),
            "platform".into(),
            "project".into(),
            "custom".into(),
        ];
        let t = project.target(target.id).ok_or("目标板不存在")?;
        if t.ccs.flash {
            options.push_str("--define=_FLASH\n");
        }
        if t.ccs.enabled {
            directories.push("board".into());
        }
        if w5300 {
            directories.push("w5300".into());
        }
        if sci {
            directories.push("sci".into());
        }
        for instance in instances {
            let name = &project
                .algorithm(instance.algorithm_id)
                .ok_or("算法不存在。")?
                .generated_name;
            directories.push(format!("instances/{name}"));
        }
        if t.ccs.enabled {
            super::f28377d::generate(project, t, instances, &directories, root, result)?;
        }
        for directory in directories {
            writeln!(options, "--include_path={directory}").unwrap();
        }
        add(
            result,
            root,
            "compiler.opt",
            Category::Generated,
            "F28377D",
            None,
            options,
        );
    }
    let mut source = format!(
        "#define PIL_EXPECTED_CORE_API_VERSION 3u\n#include \"pil_internal.h\"\n#include \"{}\"\n",
        super::dsp::platform_header(c6655)
    );
    if w5300 {
        source.push_str("#include \"f28377d_w5300_device.h\"\n");
        let network = target
            .peripherals
            .iter()
            .find_map(|p| {
                if let PeripheralSettings::W5300(n) = &p.settings {
                    Some(n)
                } else {
                    None
                }
            })
            .ok_or("缺少网络配置。")?;
        let mac = devices::mac_octets(&network.mac)
            .ok_or("MAC 地址无效。")?
            .iter()
            .map(|value| format!("0x{value:02X}u"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(source,"const F28377dW5300ProjectConfig f28377d_w5300_project_config = {{ {{ {mac} }}, (Uint32)0x{:08X}UL, (Uint32)0x{:08X}UL, (Uint32)0x{:08X}UL }};",ipv4(&network.ip)?,ipv4(&network.gateway)?,ipv4(&network.subnet)?).unwrap();
    }
    if !c6655 {
        let mut fields = Vec::new();
        if w5300 {
            fields.push("1u".to_owned());
        }
        if sci {
            let descriptors = target
                .peripherals
                .iter()
                .filter_map(|p| p.sci.as_ref())
                .map(descriptor)
                .collect::<Vec<_>>();
            writeln!(
                source,
                "const F28377dSciDescriptor pil_project_sci_descriptors[] = {{\n{}\n}};",
                descriptors.join(",\n")
            )
            .unwrap();
            fields.push(format!(
                "{{ pil_project_sci_descriptors, {}u }}",
                descriptors.len()
            ));
        }
        writeln!(
            source,
            "const F28377dPlatformConfig f28377d_platform_config = {{ {} }};",
            fields.join(", ")
        )
        .unwrap();
    }
    for i in instances {
        let n = &project
            .algorithm(i.algorithm_id)
            .ok_or("算法不存在。")?
            .generated_name;
        writeln!(header, "extern Pil g_{n};").unwrap();
        writeln!(source,"extern const Pil_Config pil_{n}_config;\nPil g_{n} = PIL_INSTANCE_INITIALIZER(&pil_{n}_config);").unwrap();
    }
    header.push_str("#endif\n");
    add(
        result,
        root,
        "project/pil_project.h",
        Category::Generated,
        "project",
        None,
        header,
    );
    add(
        result,
        root,
        "project/pil_project.c",
        Category::Generated,
        "project",
        None,
        source,
    );
    if c6655 {
        super::c6655::project(project, target, instances, root, result)?;
    }
    Ok(())
}
fn ipv4(text: &str) -> Result<u32, String> {
    devices::ipv4_u32(text).ok_or_else(|| "IPv4 地址无效。".into())
}

pub(super) fn descriptor(s: &SciDescriptor) -> String {
    format!(
        "{{ {}, (Uint16){}u, {{ {{ (Uint16){}u, (Uint16){}u }}, {}, {} }}, {{ {{ (Uint16){}u, (Uint16){}u }}, {} }}, {{ (Uint16){}u, {}, {} }} }}",
        s.module_enum,
        s.brr,
        s.rx_gpio,
        s.rx_mux,
        s.rx_pin_type_enum,
        s.rx_qualification_enum,
        s.tx_gpio,
        s.tx_mux,
        s.tx_pin_type_enum,
        s.ctrl_gpio,
        s.ctrl_pin_type_enum,
        s.ctrl_active_level_enum
    )
}
