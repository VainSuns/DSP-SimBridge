//! The original synchronous S-Function and PC runtime, with instance-specific bindings.
use super::*;
use crate::devices::{HostBinding, ResolvedInstance};

macro_rules! source {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../", $path))
    };
}

pub(super) fn instance(
    algorithm: &Algorithm,
    instance: &ResolvedInstance,
    root: &Path,
    result: &mut Build,
) -> Result<(), String> {
    let names = Names::new(&algorithm.generated_name)?;
    let serial = matches!(instance.host, HostBinding::Serial { .. });
    let udp = matches!(instance.host, HostBinding::Udp { .. });
    let mut sfun = normalized(include_str!("templates/sfun_tcp.c.in"));
    if serial {
        sfun = super::host_sfun::serial_sfun(sfun);
    } else if udp {
        sfun = sfun
            .replace("@NAME@_pc_socket_", "@NAME@_pc_udp_")
            .replace("@MACRO@_SFUN_TCP_PORT", "@MACRO@_SFUN_UDP_PORT")
            .replace("TCP connect failed.", "UDP connect failed.");
    }
    add(
        result,
        root,
        &format!("{}_sfun.c", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        names.render(&sfun),
    );
    let temporary = algorithm
        .outputs
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "    {} output_{i}[@MACRO@_SFUN_OUTPUT_{i}_WIDTH];\n",
                c_type(v.data_type, false, false)
            )
        })
        .collect::<String>();
    let mut header = render(
        include_str!("templates/sfun.h.in"),
        &[
            ("GUARD", format!("{}_SFUN_H", names.upper)),
            ("OUTPUT_TEMP", temporary),
        ],
    );
    if serial {
        header=header.replace("@TYPED@PcSocket socket;","pil_pc_serial_t serial;\n    pil_pc_serial_error_t serial_error;\n    uint32_t logical_com_number;").replace("@TYPED@PcError","pil_pc_error_t");
    } else if udp {
        header = header.replace("@TYPED@PcSocket", "@TYPED@PcUdpSocket");
    }
    add(
        result,
        root,
        &format!("{}_sfun.h", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        names.render(&header),
    );
    add(
        result,
        root,
        &format!("{}_sfun_config.h", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        super::host_sfun::config(&names, algorithm, instance),
    );
    add(
        result,
        root,
        &format!("{}_sfun_io.c", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        super::host_wire::render(&names, algorithm, &instance.interface, serial),
    );
    add(
        result,
        root,
        &format!("{}_sfun_user_config.h", names.name),
        Category::User,
        &names.name,
        Some(algorithm.id),
        names.render(&format!(
            "#ifndef @MACRO@_SFUN_USER_CONFIG_H\n#define @MACRO@_SFUN_USER_CONFIG_H\n/* USER-EDITABLE FILE */\n#define CONNECT_TIMEOUT_MS 5000u\n#define STEP_TIMEOUT_MS {}u\n#define TERMINATE_TIMEOUT_MS 200u\n#endif\n",
            devices::DEFAULT_TRANSFER_TIMEOUT_MS
        )),
    );
    add(
        result,
        root,
        &format!("{}_pc_error.h", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        source!("simulink/pil_pc_error.h").into(),
    );

    let mut protocol_source = normalized(source!("simulink/templates/protocol.c.in"));
    let mut protocol_header = normalized(source!("simulink/templates/protocol.h.in"));
    let transport;
    if serial {
        transport = "pc_serial";
        protocol_header = protocol_header.replace("@NAME@_pc_socket.h", "@NAME@_pc_serial.h");
        for text in [&mut protocol_source, &mut protocol_header] {
            *text = text
                .replace("@TYPED@PcErrorKind", "pil_pc_error_kind_t")
                .replace("@TYPED@PcError", "pil_pc_error_t")
                .replace("@TYPED@PcSocket", "pil_pc_serial_t")
                .replace("@TYPED@PcDeadline", "pil_pc_serial_deadline_t")
                .replace("@MACRO@_PC_ERROR_", "PIL_PC_ERROR_");
        }
        protocol_source = protocol_source
            .replace(
                "@NAME@_pc_error_reset(error, ",
                "@NAME@_protocol_error_reset(error, ",
            )
            .replace("@NAME@_pc_socket_close", "pil_pc_serial_close")
            .replace(
                "@NAME@_pc_socket_send_all_until",
                "@NAME@_pc_serial_send_all_until",
            )
            .replace(
                "@NAME@_pc_socket_recv_exact_until",
                "@NAME@_pc_serial_recv_exact_until",
            )
            .replace(
                "@NAME@_pc_deadline_start",
                "@NAME@_pc_serial_deadline_start",
            );
        let HostBinding::Serial { baud } = instance.host else {
            unreachable!()
        };
        let actual = super::host_sfun::actual_baud(baud);
        let wrapper = render(
            include_str!("templates/serial_protocol_wrappers.c.in"),
            &[
                ("BAUD", baud.to_string()),
                ("ACTUAL_BAUD", format!("{actual:.17}")),
            ],
        );
        let include = "#include \"@NAME@_protocol.h\"\n\n";
        protocol_source = protocol_source.replace(include, &format!("{include}{wrapper}"));
        add(
            result,
            root,
            &format!("{}_pc_serial.c", names.name),
            Category::Generated,
            &names.name,
            Some(algorithm.id),
            source!("simulink/pil_pc_serial.c").replace(
                "\"pil_pc_serial.h\"",
                &format!("\"{}_pc_serial.h\"", names.name),
            ),
        );
        add(
            result,
            root,
            &format!("{}_pc_serial.h", names.name),
            Category::Generated,
            &names.name,
            Some(algorithm.id),
            source!("simulink/pil_pc_serial.h").replace(
                "\"pil_pc_error.h\"",
                &format!("\"{}_pc_error.h\"", names.name),
            ),
        );
    } else {
        transport = if udp { "pc_udp" } else { "pc_socket" };
        if udp {
            protocol_header = protocol_header.replace("@NAME@_pc_socket.h", "@NAME@_pc_udp.h");
            for text in [&mut protocol_source, &mut protocol_header] {
                *text = text
                    .replace("@TYPED@PcSocket", "@TYPED@PcUdpSocket")
                    .replace("@TYPED@PcDeadline", "@TYPED@PcUdpDeadline")
                    .replace("@NAME@_pc_socket_", "@NAME@_pc_udp_")
                    .replace("@NAME@_pc_deadline_start", "@NAME@_pc_udp_deadline_start");
            }
        }
        for (extension, template) in if udp {
            [
                ("c", source!("simulink/templates/pc_udp.c.in")),
                ("h", source!("simulink/templates/pc_udp.h.in")),
            ]
        } else {
            [
                ("c", source!("simulink/templates/pc_socket.c.in")),
                ("h", source!("simulink/templates/pc_socket.h.in")),
            ]
        } {
            add(
                result,
                root,
                &format!("{}_{transport}.{extension}", names.name),
                Category::Generated,
                &names.name,
                Some(algorithm.id),
                names.render(template),
            );
        }
    }
    for (extension, text) in [("c", protocol_source), ("h", protocol_header)] {
        add(
            result,
            root,
            &format!("{}_protocol.{extension}", names.name),
            Category::Generated,
            &names.name,
            Some(algorithm.id),
            names.render(&text),
        );
    }
    let platform = if serial {
        "if ~ispc\n    error('PIL:MexBuild:UnsupportedPlatform', 'SCI serial MEX builds are supported on Windows only.');\nend"
    } else {
        include_str!("templates/socket_platform.m.in")
    };
    let script = render(
        include_str!("templates/build_sfun.m.in"),
        &[
            ("TRANSPORT", transport.into()),
            ("PLATFORM", platform.into()),
            ("HASH", format!("{:08X}", instance.interface.hash)),
        ],
    );
    add(
        result,
        root,
        &format!("build_{}_sfun.m", names.name),
        Category::Generated,
        &names.name,
        Some(algorithm.id),
        names.render(&script),
    );
    Ok(())
}
