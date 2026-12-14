//! Typed C values and the unchanged 16-bit-word wire mapping.
use super::*;
use crate::devices::ResolvedInstance;
use std::fmt::Write;
pub(super) fn render(
    a: &Algorithm,
    i: &ResolvedInstance,
    c6655: bool,
    include: &str,
    definitions: &str,
) -> String {
    let mut helpers = String::new();
    let mut seen = HashSet::new();
    let mut decode = String::new();
    let mut encode = String::new();
    for (input, fields, layout) in [
        (true, &a.inputs, &i.interface.input_fields),
        (false, &a.outputs, &i.interface.output_fields),
    ] {
        let body = if input { &mut decode } else { &mut encode };
        for (field, wire) in fields.iter().zip(layout) {
            let bits_type = format!("uint{}_t", wire.element_octets * 8);
            let ctype = c_type(field.data_type, true, c6655);
            let suffix = match field.data_type {
                VariableType::Int16 => "int16",
                VariableType::Uint16 => "uint16",
                VariableType::Int32 => "int32",
                VariableType::Uint32 => "uint32",
                VariableType::Single => "single",
                VariableType::Double => "double",
            };
            let convert = !matches!(field.data_type, VariableType::Uint16 | VariableType::Uint32);
            let direction = if input { "decode" } else { "encode" };
            let helper = format!("pil_{direction}_{suffix}");
            if convert && seen.insert(helper.clone()) {
                let (ret, arg, from, to) = if input {
                    (ctype, bits_type.as_str(), "bits", "value")
                } else {
                    (bits_type.as_str(), ctype, "value", "bits")
                };
                writeln!(helpers,"static {ret} {helper}({arg} x)\n{{\n    union {{ {bits_type} bits; {ctype} value; }} converted;\n    converted.{from} = x;\n    return converted.{to};\n}}\n").unwrap();
            }
            for element in 0..field.dimension {
                let member = format!(
                    "{}->{}{}",
                    if input { "input" } else { "output" },
                    field.name,
                    if field.dimension > 1 {
                        format!("[{element}]")
                    } else {
                        String::new()
                    }
                );
                let offset = wire.offset_words + element * (wire.element_octets / 2);
                let words = wire.element_octets / 2;
                if input {
                    let bits = (0..words)
                        .map(|w| {
                            format!(
                                "(({bits_type})user_data_words[{}] << {}u)",
                                offset + w,
                                w * 16
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    writeln!(
                        body,
                        "    {member} = {};",
                        if convert {
                            format!("{helper}({bits})")
                        } else {
                            bits
                        }
                    )
                    .unwrap();
                } else {
                    let bits = if convert {
                        format!("{helper}({member})")
                    } else {
                        member
                    };
                    writeln!(body, "    {{\n        {bits_type} bits = {bits};").unwrap();
                    for w in 0..words {
                        writeln!(
                            body,
                            "        user_data_words[{}] = (Uint16)(bits >> {}u);",
                            offset + w,
                            w * 16
                        )
                        .unwrap();
                    }
                    body.push_str("    }\n");
                }
            }
        }
        if fields.is_empty() {
            body.push_str(if input {
                "    (void)input;\n    (void)user_data_words;\n"
            } else {
                "    (void)output;\n    (void)user_data_words;\n"
            });
        }
    }
    let mut assertions = include_str!("templates/dsp_assertions.in").to_owned();
    if c6655 {
        assertions = assertions
            .replace("long double", "double")
            .replace("LDBL_", "DBL_");
    }
    super::render(
        include_str!("templates/dsp_io.c.in"),
        &[
            (
                "INCLUDES",
                format!(
                    "#include \"{}\"\n{include}",
                    super::dsp::platform_header(c6655)
                ),
            ),
            ("ASSERTIONS", assertions),
            ("HELPERS", helpers),
            ("DEFINITIONS", definitions.into()),
            ("DECODE", decode),
            ("ENCODE", encode),
        ],
    )
}
