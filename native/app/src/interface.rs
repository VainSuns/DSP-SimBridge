//! Wire V1 interface text, CRC and C28x wire layout, migrated from the MATLAB contract.
use crate::model::{Algorithm, Issue, Project, Selection, Severity, Variable, VariableType};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct WireField {
    pub name: String,
    pub data_type: VariableType,
    pub dimension: u32,
    pub element_octets: u32,
    pub offset_octets: u32,
    pub offset_words: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceReport {
    pub canonical_text: String,
    pub hash: u32,
    pub input_fields: Vec<WireField>,
    pub output_fields: Vec<WireField>,
    pub input_data_octets: u32,
    pub output_data_octets: u32,
    pub input_payload_octets: u32,
    pub output_payload_octets: u32,
    pub max_payload_octets: u32,
    pub rx_frame_octets: u32,
    pub tx_frame_octets: u32,
    pub rx_frame_words: u32,
    pub tx_frame_words: u32,
    pub protocol_buffer_words: u32,
}

pub fn element_octets(kind: VariableType) -> u32 {
    match kind {
        VariableType::Int16 | VariableType::Uint16 => 2,
        VariableType::Int32 | VariableType::Uint32 | VariableType::Single => 4,
        VariableType::Double => 8,
    }
}

pub fn validate_name(name: &str) -> Result<(), String> {
    let mut chars = name.bytes();
    if !chars.next().is_some_and(|ch| ch.is_ascii_alphabetic())
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
    {
        return Err("名称须以 ASCII 字母开头，后续只含字母、数字或下划线。".into());
    }
    const KEYWORDS: &[&str] = &[
        "auto",
        "break",
        "case",
        "char",
        "const",
        "continue",
        "default",
        "do",
        "double",
        "else",
        "enum",
        "extern",
        "float",
        "for",
        "goto",
        "if",
        "inline",
        "int",
        "long",
        "register",
        "restrict",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "struct",
        "switch",
        "typedef",
        "union",
        "unsigned",
        "void",
        "volatile",
        "while",
        "_bool",
        "_complex",
        "_imaginary",
    ];
    const RESERVED: &[&str] = &[
        "c2837x_block_input",
        "c2837x_block_output",
        "c2837xblock_inputdata",
        "c2837xblock_outputdata",
        "c2837xblock_onsimstart",
        "c2837xblock_onstep",
        "c2837xblock_onsimstop",
        "c2837x_block_unpack_input_payload",
        "c2837x_block_pack_output_payload",
        "step_index",
        "payload_words",
        "offset",
        "c2837xblock",
        "c2837xblock_error",
        "c2837xblock_platformresult",
        "c2837xblock_platforminit",
        "c2837xblock_init",
        "c2837xblock_run",
        "c2837xblock_getlasterror",
    ];
    let lower = name.to_ascii_lowercase();
    if KEYWORDS.contains(&lower.as_str())
        || RESERVED.contains(&lower.as_str())
        || lower.starts_with("c2837x_")
    {
        return Err("名称与 C 关键字、接口符号或保留前缀冲突。".into());
    }
    Ok(())
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// Total storage in 16-bit protocol words, using the same per-instance wire layout.
pub fn project_buffer_words(project: &Project) -> Result<u64, Vec<Issue>> {
    let mut total = 0u64;
    let mut issues = Vec::new();
    for algorithm in &project.algorithms {
        match report(algorithm) {
            Ok(report) => total += u64::from(report.protocol_buffer_words),
            Err(errors) => issues.extend(errors),
        }
    }
    if issues.is_empty() {
        Ok(total)
    } else {
        Err(issues)
    }
}

pub fn refresh_hashes(project: &mut Project) -> bool {
    let mut changed = false;
    for algorithm in &mut project.algorithms {
        if let Ok(report) = report(algorithm) {
            changed |= algorithm.interface_hash != report.hash;
            algorithm.interface_hash = report.hash;
        }
    }
    changed
}

pub fn validate_variables(algorithm: &Algorithm) -> Result<(), Vec<Issue>> {
    let mut issues = Vec::new();
    let mut names = HashSet::new();
    for (variables, label) in [(&algorithm.inputs, "input"), (&algorithm.outputs, "output")] {
        if variables.is_empty() {
            issues.push(issue(algorithm, label, "输入和输出均须至少有一个变量。"));
        }
        for variable in variables {
            if let Err(message) = validate_name(&variable.name) {
                issues.push(issue(algorithm, label, &message));
            }
            if !names.insert(variable.name.to_ascii_lowercase()) {
                issues.push(issue(
                    algorithm,
                    label,
                    &format!("变量名称 {} 重复（不区分大小写）。", variable.name),
                ));
            }
            if variable.dimension == 0 {
                issues.push(issue(algorithm, label, "变量维度须为正整数。"));
            }
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

pub fn report(algorithm: &Algorithm) -> Result<InterfaceReport, Vec<Issue>> {
    let mut issues = validate_variables(algorithm).err().unwrap_or_default();
    let mut lines: Vec<String> = [
        "protocol_version=1",
        "wire_endianness=little",
        "step_index_type=uint32",
        "step_index_octets=4",
        "step_index_offset_octets=0",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut fields = |variables: &[Variable], label: &'static str| {
        let mut offset = 0u32;
        let mut result = Vec::new();
        lines.push(format!("{label}_count={}", variables.len()));
        for (index, variable) in variables.iter().enumerate() {
            let octets = element_octets(variable.data_type);
            if variable.dimension == 0 || variable.dimension > (65530 - offset) / octets {
                issues.push(issue(
                    algorithm,
                    label,
                    "变量维度须为正整数，且接口数据不能超过65530字节。",
                ));
                continue;
            }
            result.push(WireField {
                name: variable.name.clone(),
                data_type: variable.data_type,
                dimension: variable.dimension,
                element_octets: octets,
                offset_octets: offset,
                offset_words: offset / 2,
            });
            offset += octets * variable.dimension;
            let prefix = format!("{label}[{index}]");
            lines.extend([
                format!("{prefix}.name={}", variable.name),
                format!("{prefix}.type={}", variable.data_type.label()),
                format!("{prefix}.dim={}", variable.dimension),
                format!("{prefix}.element_octets={octets}"),
            ]);
        }
        (result, offset)
    };
    let (input_fields, input_data_octets) = fields(&algorithm.inputs, "input");
    let (output_fields, output_data_octets) = fields(&algorithm.outputs, "output");
    let input_payload_octets = 4 + input_data_octets;
    let output_payload_octets = 4 + output_data_octets;
    let max_payload_octets = algorithm.payload_limit;
    if !(6..=65534).contains(&max_payload_octets) || max_payload_octets % 2 != 0 {
        issues.push(issue(
            algorithm,
            "payload_limit",
            "最大载荷须为6至65534之间的偶数。",
        ));
    } else if max_payload_octets < input_payload_octets.max(output_payload_octets) {
        issues.push(issue(
            algorithm,
            "payload_limit",
            "最大载荷小于接口实际消息大小。",
        ));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    lines.extend([
        format!("input_payload_octets={input_payload_octets}"),
        format!("output_payload_octets={output_payload_octets}"),
        format!("max_payload_octets={max_payload_octets}"),
    ]);
    let canonical_text = lines.join("\n");
    let hash = crc32(canonical_text.as_bytes());
    let rx_frame_octets = 4 + input_payload_octets.max(6);
    let tx_frame_octets = 4 + output_payload_octets.max(2);
    Ok(InterfaceReport {
        canonical_text,
        hash,
        input_fields,
        output_fields,
        input_data_octets,
        output_data_octets,
        input_payload_octets,
        output_payload_octets,
        max_payload_octets,
        rx_frame_octets,
        tx_frame_octets,
        rx_frame_words: rx_frame_octets / 2,
        tx_frame_words: tx_frame_octets / 2,
        protocol_buffer_words: (rx_frame_octets + tx_frame_octets) / 2,
    })
}

fn issue(algorithm: &Algorithm, field: &'static str, message: &str) -> Issue {
    Issue {
        severity: Severity::Error,
        selection: Selection::Algorithm(algorithm.id),
        field,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SourceMode;
    fn algorithm() -> Algorithm {
        Algorithm {
            id: 1,
            name: "算法".into(),
            generated_name: "algorithm".into(),
            io_device_id: None,
            sample_time: 0.0001,
            payload_limit: 1024,
            interface_hash: 0,
            source_mode: SourceMode::GeneratedExample,
            source_path: String::new(),
            inputs: vec![Variable {
                name: "input_value".into(),
                data_type: VariableType::Single,
                dimension: 1,
            }],
            outputs: vec![Variable {
                name: "output_value".into(),
                data_type: VariableType::Single,
                dimension: 1,
            }],
        }
    }
    #[test]
    fn project_buffer_report_sums_instances_and_does_not_hide_invalid_interfaces() {
        let mut project = crate::demo::project();
        // Six instances, each with a 12-octet RX frame and 12-octet TX frame.
        assert_eq!(project_buffer_words(&project).unwrap(), 72);
        project.algorithms[0].inputs[0].dimension = 0;
        assert!(project_buffer_words(&project).is_err());
    }

    #[test]
    fn matlab_golden_text_hash_and_layout() {
        // Independent expected vector from tests/app/test_interface_hash.m.
        let value = report(&algorithm()).unwrap();
        assert_eq!(
            value.canonical_text,
            "protocol_version=1\nwire_endianness=little\nstep_index_type=uint32\nstep_index_octets=4\nstep_index_offset_octets=0\ninput_count=1\ninput[0].name=input_value\ninput[0].type=single\ninput[0].dim=1\ninput[0].element_octets=4\noutput_count=1\noutput[0].name=output_value\noutput[0].type=single\noutput[0].dim=1\noutput[0].element_octets=4\ninput_payload_octets=8\noutput_payload_octets=8\nmax_payload_octets=1024"
        );
        assert_eq!((value.canonical_text.len(), value.hash), (392, 0xe45d900c));
        assert_eq!(
            (
                value.rx_frame_words,
                value.tx_frame_words,
                value.protocol_buffer_words
            ),
            (6, 6, 12)
        );
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        assert_eq!(crc32(b""), 0);
    }
    #[test]
    fn wire_order_boundaries_and_name_conflicts() {
        let mut value = algorithm();
        value.inputs.push(Variable {
            name: "count".into(),
            data_type: VariableType::Uint16,
            dimension: 3,
        });
        let original = report(&value).unwrap();
        assert_eq!(original.input_fields[1].offset_octets, 4);
        assert_eq!(original.input_payload_octets, 14);
        value.name = "改名".into();
        value.sample_time = 0.002;
        assert_eq!(report(&value).unwrap().hash, original.hash);
        value.inputs.swap(0, 1);
        assert_ne!(report(&value).unwrap().hash, original.hash);
        value.outputs[0].name = "COUNT".into();
        assert!(report(&value).is_err());
        value.outputs[0].name = "output_value".into();
        value.inputs[0].dimension = u32::MAX;
        assert!(report(&value).is_err());
        for name in ["_private", "Step_Index", "C2837X_channel", "INT", "中文"] {
            assert!(validate_name(name).is_err());
        }
    }
}
