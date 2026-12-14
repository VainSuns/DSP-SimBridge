//! Instance configuration, source ownership and typed callback declarations.
use super::*;
use crate::devices::{ResolvedInstance, ResolvedTarget};
use std::fmt::Write;
pub(super) fn render(
    a: &Algorithm,
    target: &ResolvedTarget,
    i: &ResolvedInstance,
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    let n = Names::new(&a.generated_name)?;
    let m = &n.upper;
    let l = &i.interface;
    let c6655 = target.kind == TargetKind::C6655;
    let mut defines = String::new();
    let mut checks = String::new();
    let (include, decl, definitions, ops) = match i.channel {
        Channel::W5300Tcp { socket, port } | Channel::W5300Udp { socket, port } => {
            let udp = matches!(i.channel, Channel::W5300Udp { .. });
            let protocol = if udp { "UDP" } else { "TCP" };
            let (header, kind, initializer, ops) = if udp {
                (
                    "f28377d_w5300_udp_channel.h",
                    "F28377dW5300UdpChannel",
                    "F28377D_W5300_UDP_CHANNEL_INITIALIZER",
                    "f28377d_w5300_udp_iodevice_ops",
                )
            } else {
                (
                    "f28377d_w5300_channel.h",
                    "F28377dW5300Channel",
                    "F28377D_W5300_CHANNEL_INITIALIZER",
                    "f28377d_w5300_iodevice_ops",
                )
            };
            defines = format!(
                "#define {m}_W5300_SOCKET_NUMBER {socket}u\n#define {m}_{protocol}_PORT {port}u\n"
            );
            checks = format!(
                "{m}_STATIC_ASSERT({m}_W5300_SOCKET_NUMBER <= 7u, socket_range);\n{m}_STATIC_ASSERT({m}_{protocol}_PORT > 0u && {m}_{protocol}_PORT <= 65535u, port_range);\n"
            );
            (
                format!("#include \"{header}\"\n"),
                format!("extern {kind} pil_@NAME@_iodevice_channel;"),
                format!(
                    "{kind} pil_@NAME@_iodevice_channel = {initializer}({m}_W5300_SOCKET_NUMBER, 8192u, 8192u, {m}_{protocol}_PORT, pil_time_us, {m}_TRANSFER_TIMEOUT_US);"
                ),
                ops,
            )
        }
        Channel::Serial => {
            let descriptor = target
                .peripherals
                .iter()
                .find(|p| p.id == i.peripheral_id)
                .and_then(|p| p.sci.as_ref())
                .ok_or("缺少 SCI 配置。")?;
            ("#include \"f28377d_sci.h\"\n".into(),format!("const F28377dSciDescriptor pil_@NAME@_sci_descriptor = {};\nextern F28377dSciChannel pil_@NAME@_iodevice_channel;",super::dsp_project::descriptor(descriptor)),"extern const F28377dSciDescriptor pil_@NAME@_sci_descriptor;\nF28377dSciChannel pil_@NAME@_iodevice_channel = F28377D_SCI_CHANNEL_INITIALIZER(&pil_@NAME@_sci_descriptor);".into(),"f28377d_sci_iodevice_ops")
        }
        Channel::NdkUdp { port } => {
            defines = format!("#define {m}_UDP_PORT {port}u\n");
            (
                "#include \"ndk/c6655_ndk_udp.h\"\n".into(),
                "extern C6655NdkUdpChannel pil_@NAME@_iodevice_channel;".into(),
                format!(
                    "C6655NdkUdpChannel pil_@NAME@_iodevice_channel = C6655_NDK_UDP_CHANNEL_INITIALIZER({m}_UDP_PORT);"
                ),
                "c6655_ndk_udp_ops",
            )
        }
        Channel::Unassigned => return Err("未分配 IoDevice。".into()),
    };
    let config = super::render(
        include_str!("templates/dsp_config.h.in"),
        &[
            ("GUARD", format!("PIL_{m}_CONFIG_H")),
            ("PROTOCOL", "0001".into()),
            ("HASH", format!("{:08X}", l.hash)),
            ("INPUT_DATA", l.input_data_octets.to_string()),
            ("OUTPUT_DATA", l.output_data_octets.to_string()),
            ("INPUT_PAYLOAD", l.input_payload_octets.to_string()),
            ("OUTPUT_PAYLOAD", l.output_payload_octets.to_string()),
            ("MAX_PAYLOAD", l.max_payload_octets.to_string()),
            ("RX_OCTETS", l.rx_frame_octets.to_string()),
            ("TX_OCTETS", l.tx_frame_octets.to_string()),
            ("RX_WORDS", l.rx_frame_words.to_string()),
            ("TX_WORDS", l.tx_frame_words.to_string()),
            ("LOWER_MACRO", n.name.clone()),
            ("SUPPORT_DEFINES", defines),
            ("SUPPORT_CHECKS", checks),
        ],
    )
    .replace("F28x_Project.h", "pil_types.h");
    let config_c = super::render(
        include_str!("templates/dsp_config.c.in"),
        &[
            ("INCLUDES", include.clone()),
            ("PLATFORM_HEADER", super::dsp::platform_header(c6655).into()),
            ("DECLARATIONS", decl),
            ("OPS", format!("&{ops}")),
            ("CHANNEL", "&pil_@NAME@_iodevice_channel".into()),
        ],
    );
    let algorithm_h = super::render(
        include_str!("templates/dsp_algorithm.h.in"),
        &[
            ("GUARD", format!("PIL_{m}_ALGORITHM_H")),
            ("INPUT_STRUCT", structure(&a.inputs, "InputData", c6655)),
            ("OUTPUT_STRUCT", structure(&a.outputs, "OutputData", c6655)),
        ],
    )
    .replace("F28x_Project.h", "pil_types.h");
    for (relative, text, category) in [
        (
            format!("instances/{0}/{0}_config.h", n.name),
            config,
            Category::Generated,
        ),
        (
            format!("instances/{0}/{0}_user_config.h", n.name),
            super::render(
                include_str!("templates/dsp_user_config.h.in"),
                &[
                    ("GUARD", format!("PIL_{m}_USER_CONFIG_H")),
                    (
                        "TRANSFER_TIMEOUT",
                        devices::DEFAULT_TRANSFER_TIMEOUT_MS.to_string(),
                    ),
                ],
            ),
            Category::User,
        ),
        (
            format!("instances/{0}/{0}_algorithm.h", n.name),
            algorithm_h,
            Category::Generated,
        ),
        (
            format!("instances/{0}/{0}_config.c", n.name),
            config_c,
            Category::Generated,
        ),
        (
            format!("instances/{0}/{0}_io.c", n.name),
            super::dsp_wire::render(a, i, c6655, &include, &definitions),
            Category::Generated,
        ),
    ] {
        add(
            result,
            root,
            &relative,
            category,
            &n.name,
            Some(a.id),
            n.render(&text),
        );
    }
    if c6655 && a.source.mode == SourceMode::Manual {
        // A user implementation can live outside its instance directory.
        add(
            result,
            root,
            &format!("instances/{}_algorithm.h", n.name),
            Category::Generated,
            &n.name,
            Some(a.id),
            format!("#include \"{0}/{0}_algorithm.h\"\n", n.name),
        );
    }
    super::source::entry(
        result,
        &a.source,
        root.join(format!("instances/{0}/{0}_algorithm.c", n.name)),
        &n.name,
        Some(a.id),
        || {
            crate::sources::builtins::ALGORITHM
                .template(a.source.builtin.as_deref())
                .map(|text| n.render(text))
        },
    )?;
    Ok(())
}
fn structure(fields: &[Variable], suffix: &str, c6655: bool) -> String {
    let mut s = String::from("typedef struct\n{\n");
    for f in fields {
        let array = if f.dimension == 1 {
            String::new()
        } else {
            format!("[{}]", f.dimension)
        };
        writeln!(
            s,
            "    {} {}{};",
            c_type(f.data_type, true, c6655),
            f.name,
            array
        )
        .unwrap();
    }
    if fields.is_empty() {
        s.push_str("    uint16_t unused;\n");
    }
    writeln!(s, "}} @TYPED@_{suffix};").unwrap();
    s
}
