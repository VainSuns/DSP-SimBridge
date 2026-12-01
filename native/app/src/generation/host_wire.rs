//! Host port marshalling with atomic output-port commit.
use super::*;
use crate::interface::InterfaceReport;
use std::fmt::Write;
pub(super) fn render(
    names: &Names,
    algorithm: &Algorithm,
    layout: &InterfaceReport,
    serial: bool,
) -> String {
    let mut helpers = String::new();
    for octets in [2, 4, 8] {
        let bits = octets * 8;
        if octets == 4
            || layout
                .input_fields
                .iter()
                .any(|f| f.element_octets == octets)
        {
            writeln!(
                helpers,
                "static void @NAME@_sfun_write_le{bits}(uint8_t *buffer, uint{bits}_t value)\n{{"
            )
            .unwrap();
            for i in 0..octets {
                writeln!(
                    helpers,
                    "    buffer[{i}] = (uint8_t)((value >> {}) & 0xffu);",
                    8 * i
                )
                .unwrap();
            }
            helpers.push_str("}\n\n");
        }
        if octets == 4
            || layout
                .output_fields
                .iter()
                .any(|f| f.element_octets == octets)
        {
            writeln!(helpers,"static uint{bits}_t @NAME@_sfun_read_le{bits}(const uint8_t *buffer)\n{{\n    return (uint{bits}_t)({});\n}}\n",(0..octets).map(|i|format!("((uint{bits}_t)buffer[{i}] << {})",8*i)).collect::<Vec<_>>().join(" | ")).unwrap();
        }
    }
    let mut input_ports = String::new();
    let mut output_ports = String::new();
    let mut input_signals = String::new();
    let mut output_signals = String::new();
    for (input, variables, ports, signals) in [
        (
            true,
            &algorithm.inputs,
            &mut input_ports,
            &mut input_signals,
        ),
        (
            false,
            &algorithm.outputs,
            &mut output_ports,
            &mut output_signals,
        ),
    ] {
        let direction = if input { "Input" } else { "Output" };
        let upper = direction.to_uppercase();
        for (i, v) in variables.iter().enumerate() {
            writeln!(ports,"    ssSet{direction}PortWidth(S, {i}, @MACRO@_SFUN_{upper}_{i}_WIDTH);\n    ssSet{direction}PortDataType(S, {i}, @MACRO@_SFUN_{upper}_{i}_DATA_TYPE);").unwrap();
            if input {
                writeln!(ports,"    ssSetInputPortDirectFeedThrough(S, {i}, 1);\n    ssSetInputPortRequiredContiguous(S, {i}, 1);").unwrap();
                writeln!(signals,"    const {} *input_{i} = (const {} *)ssGetInputPortSignal(S, {i});\n    if (input_{i} == NULL) {{\n        error->kind = @MACRO@_PC_ERROR_PORT_ACCESS;\n        error->stage = \"pack_input\";\n        return -1;\n    }}",c_type(v.data_type,false,false),c_type(v.data_type,false,false)).unwrap();
            } else {
                writeln!(signals,"    void *output_{i} = ssGetOutputPortSignal(S, {i});\n    if (output_{i} == NULL) {{\n        error->kind = @MACRO@_PC_ERROR_PORT_ACCESS;\n        error->stage = \"commit_output\";\n        error->available = @MACRO@_PC_ERROR_HAS_EXPECTED_TYPE | @MACRO@_PC_ERROR_HAS_ACTUAL_TYPE | @MACRO@_PC_ERROR_HAS_EXPECTED_LENGTH | @MACRO@_PC_ERROR_HAS_ACTUAL_LENGTH;\n        error->expected_type = @MACRO@_TYPE_OUTPUT_DATA;\n        error->actual_type = @MACRO@_TYPE_OUTPUT_DATA;\n        error->expected_length = @MACRO@_SFUN_OUTPUT_PAYLOAD_OCTETS;\n        error->actual_length = @MACRO@_SFUN_OUTPUT_PAYLOAD_OCTETS;\n        return -1;\n    }}").unwrap();
            }
        }
    }
    let mut pack = String::new();
    let mut decode = String::new();
    let mut commit = String::new();
    for (fields, lines, input) in [
        (&layout.input_fields, &mut pack, true),
        (&layout.output_fields, &mut decode, false),
    ] {
        for (i, f) in fields.iter().enumerate() {
            let bits = f.element_octets * 8;
            writeln!(lines, "    {{\n        uint{bits}_t bits;").unwrap();
            for element in 0..f.dimension {
                let offset = 4 + f.offset_octets + element * f.element_octets;
                if input {
                    writeln!(lines,"        memcpy(&bits, &input_{i}[{element}], sizeof(bits));\n        @NAME@_sfun_write_le{bits}(payload + {offset}, bits);").unwrap();
                } else {
                    writeln!(lines,"        bits = @NAME@_sfun_read_le{bits}(payload + {offset});\n        memcpy(&temporary->output_{i}[{element}], &bits, sizeof(bits));").unwrap();
                }
            }
            lines.push_str("    }\n");
        }
    }
    for i in 0..algorithm.outputs.len() {
        writeln!(
            commit,
            "    memcpy(output_{i}, temporary->output_{i}, sizeof(temporary->output_{i}));"
        )
        .unwrap();
    }
    let mut text = super::render(
        include_str!("templates/sfun_io.c.in"),
        &[
            ("INPUT_PORTS", input_ports),
            ("OUTPUT_PORTS", output_ports),
            ("INPUT_SIGNALS", input_signals),
            ("OUTPUT_SIGNALS", output_signals),
            ("PACK", pack),
            ("DECODE", decode),
            ("COMMIT", commit),
            ("ENDIAN_HELPERS", helpers),
        ],
    );
    if serial {
        text = text
            .replace("@TYPED@PcError", "c2837x_pc_error_t")
            .replace("@MACRO@_PC_ERROR_", "C2837X_PC_ERROR_");
    }
    names.render(&text)
}
