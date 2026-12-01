//! S-Function lifecycle specializations and port configuration.
use super::*;
use crate::devices::{HostBinding, ResolvedInstance};
use std::fmt::Write;
pub(super) fn actual_baud(baud: u32) -> f64 {
    devices::baud(baud).expect("resolved SCI baud").actual_baud
}
pub(super) fn serial_sfun(mut text: String) -> String {
    text = text
        .replace(
            "#include <string.h>\n\n",
            "#include <string.h>\n#include <math.h>\n\n",
        )
        .replace("@NAME@_pc_error_format", "c2837x_pc_error_format")
        .replace("@NAME@_pc_socket_is_valid", "c2837x_pc_serial_is_valid")
        .replace("@NAME@_pc_socket_close", "c2837x_pc_serial_close")
        .replace("@TYPED@PcError", "c2837x_pc_error_t")
        .replace("@MACRO@_PC_ERROR_", "C2837X_PC_ERROR_")
        .replace("context->socket", "context->serial")
        .replace("@NAME@_pc_socket_cleanup(&context->serial);\n", "")
        .replace(
            "@NAME@_sfun_error_text(S, &context->error,",
            "@NAME@_sfun_error_text_with_context(S, context,",
        )
        .replace(
            "@NAME@_pc_error_reset(&context->error, \"",
            "c2837x_pc_error_reset(&context->error, \"@NAME@\", \"",
        );
    let marker = "static const char *@NAME@_sfun_copy_error";
    text = text.replace(
        marker,
        &format!(
            "{}{marker}",
            include_str!("templates/sci_error_context.c.in")
        ),
    );
    let reset = "    c2837x_pc_error_reset(&context->error, \"@NAME@\", \"step\");\n";
    text=text.replace(reset,&format!("{reset}    c2837x_pc_error_set_com_and_actual_baud(&context->error,\n        context->logical_com_number, @MACRO@_SFUN_REQUESTED_BAUD, @MACRO@_SFUN_ACTUAL_BAUD);\n"));
    text=text.replace("                context->error.actual_length !=\n","                context->error.kind == C2837X_PC_ERROR_TRUNCATED &&\n                context->error.actual_length !=\n");
    let marker = "static void mdlInitializeSizes";
    text=text.replace(marker,&format!("{}{marker}",include_str!("templates/sci_parameters.c.in")))
        .replace("ssSetNumSFcnParams(S, 0);","ssSetNumSFcnParams(S, 1);")
        .replace("    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) {\n        return;\n    }\n",
            "    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) {\n        return;\n    }\n    ssSetSFcnParamTunable(S, 0, 0);\n");
    let start = text.find("static void mdlStart(").unwrap();
    let end = text.find("static void mdlOutputs(").unwrap();
    text.replace_range(
        start..end,
        &format!(
            "{}{}",
            include_str!("templates/sci_error.c.in"),
            include_str!("templates/sci_start.c.in").replace(
                "@NAME@_sfun_error_text(S, &context->error,",
                "@NAME@_sfun_error_text_with_context(S, context,"
            )
        ),
    );
    let start = text.find("static void mdlTerminate(").unwrap();
    let end = text.find("#ifndef MATLAB_MEX_FILE").unwrap();
    text.replace_range(start..end, include_str!("templates/sci_stop.c.in"));
    text
}
pub(super) fn config(names: &Names, algorithm: &Algorithm, instance: &ResolvedInstance) -> String {
    let layout = &instance.interface;
    let m = &names.upper;
    let mut text = format!(
        "#ifndef {m}_SFUN_CONFIG_H\n#define {m}_SFUN_CONFIG_H\n#include <stdint.h>\n#include <limits.h>\n#include <float.h>\n#define {m}_SFUN_FUNCTION_NAME {}_sfun\n#define {m}_SFUN_MEX_BASENAME \"{}_sfun\"\n#define {m}_SFUN_SAMPLE_TIME_SEC ({:.17e})\n",
        names.name, names.name, algorithm.sample_time
    );
    match &instance.host {
        HostBinding::Tcp{ip,port}=>writeln!(text,"#define {m}_SFUN_DSP_IP_ADDRESS \"{ip}\"\n#define {m}_SFUN_TCP_PORT {port}u"),
        HostBinding::Udp{ip,port}=>writeln!(text,"#define {m}_SFUN_DSP_IP_ADDRESS \"{ip}\"\n#define {m}_SFUN_UDP_PORT {port}u"),
        HostBinding::Serial{baud}=>writeln!(text,"#define {m}_SFUN_IODEVICE_SCI 1u\n#define {m}_SFUN_REQUESTED_BAUD {baud}u\n#define {m}_SFUN_NOMINAL_BAUD {baud}u\n#define {m}_SFUN_ACTUAL_BAUD ({:.17})",actual_baud(*baud)),
    }.unwrap();
    writeln!(
        text,
        "#define {m}_SFUN_PROTOCOL_VERSION 1u\n#define {m}_SFUN_INTERFACE_HASH 0x{:08X}u",
        layout.hash
    )
    .unwrap();
    for (label, value) in [
        ("ERROR_TEXT_CAPACITY", 512),
        ("INPUT_PORT_COUNT", algorithm.inputs.len() as u32),
        ("OUTPUT_PORT_COUNT", algorithm.outputs.len() as u32),
        ("STEP_INDEX_OCTETS", 4),
        ("INPUT_DATA_OCTETS", layout.input_data_octets),
        ("OUTPUT_DATA_OCTETS", layout.output_data_octets),
        ("INPUT_PAYLOAD_OCTETS", layout.input_payload_octets),
        ("OUTPUT_PAYLOAD_OCTETS", layout.output_payload_octets),
        ("MAX_PAYLOAD_OCTETS", layout.max_payload_octets),
    ] {
        writeln!(text, "#define {m}_SFUN_{label} {value}u").unwrap();
    }
    for (direction, variables, fields) in [
        ("INPUT", &algorithm.inputs, &layout.input_fields),
        ("OUTPUT", &algorithm.outputs, &layout.output_fields),
    ] {
        for (i, (v, f)) in variables.iter().zip(fields).enumerate() {
            writeln!(text,"#define {m}_SFUN_{direction}_{i}_WIDTH {}u\n#define {m}_SFUN_{direction}_{i}_DATA_TYPE SS_{}\n#define {m}_SFUN_{direction}_{i}_WIRE_OFFSET {}u\n#define {m}_SFUN_{direction}_{i}_WIRE_OCTETS {}u",v.dimension,v.data_type.label().to_ascii_uppercase(),4+f.offset_octets,f.element_octets*v.dimension).unwrap();
        }
    }
    writeln!(text,"#if defined(__STDC_VERSION__) && (__STDC_VERSION__ >= 201112L)\n#define {m}_SFUN_STATIC_ASSERT(c_, n_) _Static_assert((c_), #n_)\n#else\n#define {m}_SFUN_STATIC_ASSERT(c_, n_) typedef char {}_sfun_static_assert_##n_[(c_) ? 1 : -1]\n#endif",m.to_ascii_lowercase()).unwrap();
    for (condition, label) in [
        ("CHAR_BIT == 8", "char_is_8_bits"),
        ("sizeof(int16_t)*CHAR_BIT == 16", "int16_width"),
        ("sizeof(uint16_t)*CHAR_BIT == 16", "uint16_width"),
        ("sizeof(int32_t)*CHAR_BIT == 32", "int32_width"),
        ("sizeof(uint32_t)*CHAR_BIT == 32", "uint32_width"),
        ("sizeof(uint64_t)*CHAR_BIT == 64", "uint64_width"),
        ("sizeof(float)*CHAR_BIT == 32", "float_width"),
        ("sizeof(double)*CHAR_BIT == 64", "double_width"),
        (
            "FLT_RADIX == 2 && FLT_MANT_DIG == 24 && FLT_MAX_EXP == 128",
            "float_binary32",
        ),
        (
            "DBL_MANT_DIG == 53 && DBL_MAX_EXP == 1024",
            "double_binary64",
        ),
    ] {
        writeln!(text, "{m}_SFUN_STATIC_ASSERT({condition}, {label});").unwrap();
    }
    for direction in ["INPUT", "OUTPUT"] {
        for (condition, label) in [
            (format!("{m}_SFUN_{direction}_PORT_COUNT > 0u"), "ports"),
            (
                format!("({m}_SFUN_{direction}_PAYLOAD_OCTETS & 1u) == 0u"),
                "even",
            ),
            (
                format!("{m}_SFUN_{direction}_PAYLOAD_OCTETS <= {m}_SFUN_MAX_PAYLOAD_OCTETS"),
                "capacity",
            ),
            (
                format!("{m}_SFUN_{direction}_PAYLOAD_OCTETS <= UINT16_MAX"),
                "u16",
            ),
        ] {
            writeln!(
                text,
                "{m}_SFUN_STATIC_ASSERT({condition}, {direction}_{label});"
            )
            .unwrap();
        }
    }
    for (direction, variables) in [("INPUT", &algorithm.inputs), ("OUTPUT", &algorithm.outputs)] {
        for index in 0..variables.len() {
            writeln!(text,"{m}_SFUN_STATIC_ASSERT({m}_SFUN_{direction}_{index}_WIDTH > 0u, {}_{index}_width_positive);",direction.to_ascii_lowercase()).unwrap();
        }
    }
    text.push_str("#endif\n");
    text
}
