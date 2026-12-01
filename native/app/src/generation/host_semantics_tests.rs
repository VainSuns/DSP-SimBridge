//! Generated callback tests use the existing SimStruct stub plus an in-memory protocol boundary.
use super::*;
use std::{fs, process::Command};

fn callback_case(algorithm_index: usize, define: Option<&str>) {
    let directory = tempfile::tempdir().unwrap();
    let mut project = crate::demo::project();
    project.dsp_output = directory.path().join("dsp").to_string_lossy().into_owned();
    project.sfun_output = directory.path().join("sfun").to_string_lossy().into_owned();
    let mut algorithm = project.algorithms[algorithm_index].clone();
    algorithm.generated_name = "axis_alpha".into();
    algorithm.sample_time = 0.000125;
    algorithm.inputs = vec![
        Variable {
            name: "input_u".into(),
            data_type: VariableType::Uint16,
            dimension: 2,
        },
        Variable {
            name: "input_f".into(),
            data_type: VariableType::Single,
            dimension: 1,
        },
    ];
    algorithm.outputs = vec![
        Variable {
            name: "output_s".into(),
            data_type: VariableType::Int16,
            dimension: 2,
        },
        Variable {
            name: "output_d".into(),
            data_type: VariableType::Double,
            dimension: 1,
        },
    ];
    project.algorithms = vec![algorithm];
    for target in &mut project.targets {
        for peripheral in &mut target.peripherals {
            match &mut peripheral.settings {
                PeripheralSettings::Sci(serial) => serial.baud = 115200,
                PeripheralSettings::Ndk(network) => network.ip = "192.168.1.100".into(),
                _ => {}
            }
        }
    }
    for device in &mut project.io_devices {
        match &mut device.channel {
            Channel::W5300Tcp { port, .. }
            | Channel::W5300Udp { port, .. }
            | Channel::NdkUdp { port } => *port = 5000,
            _ => {}
        }
    }
    let generated = PathBuf::from(&project.sfun_output).join("axis_alpha");
    fs::create_dir_all(&generated).unwrap();
    for file in build(&project).unwrap().candidates {
        if file.path.starts_with(&generated) {
            fs::write(file.path, file.bytes).unwrap();
        }
    }
    fs::write(generated.join("axis_alpha_sfun_user_config.h"),"#define CONNECT_TIMEOUT_MS 123u\n#define STEP_TIMEOUT_MS 456u\n#define TERMINATE_TIMEOUT_MS 78u\n").unwrap();
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let existing = repository.join("tests/app/support/sci_host");
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/generation/fixtures/host_callbacks");
    fs::copy(
        existing.join("simstruc.h"),
        generated.join("legacy_simstruc.h"),
    )
    .unwrap();
    fs::copy(fixture.join("simstruc.h"), generated.join("simstruc.h")).unwrap();
    fs::copy(existing.join("simulink.c"), generated.join("simulink.c")).unwrap();
    let executable = directory.path().join(if cfg!(windows) {
        "callbacks.exe"
    } else {
        "callbacks"
    });
    let mut compiler = Command::new("gcc");
    compiler.args([
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wno-unused-function",
        "-Wno-misleading-indentation",
        "-DMATLAB_MEX_FILE",
    ]);
    if let Some(define) = define {
        compiler.arg(format!("-D{define}"));
    }
    let result = compiler
        .arg(format!("-I{}", generated.display()))
        .arg(fixture.join("callbacks.c"))
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("gcc is required for generated callback behavior tests");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = Command::new(executable).output().unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("HOST_CALLBACK_BEHAVIOR_PASS"));
}
#[test]
fn tcp_callbacks_retain_matlab_lifecycle() {
    callback_case(0, None);
}
#[test]
fn w5300_udp_callbacks_retain_matlab_lifecycle() {
    callback_case(1, Some("HOST_UDP"));
}
#[test]
fn sci_callbacks_retain_matlab_parameters_errors_and_lifecycle() {
    callback_case(2, Some("HOST_SCI"));
}
#[test]
fn c6655_udp_uses_the_same_host_callback_contract() {
    callback_case(3, Some("HOST_UDP"));
}
