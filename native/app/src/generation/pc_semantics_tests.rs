//! Executes generated Host C with in-memory I/O. No socket or device is opened.
use super::*;
use std::process::Command;

fn generated(binding: usize) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let mut project = crate::demo::project();
    project.dsp_output = directory.path().join("dsp").to_string_lossy().into_owned();
    project.sfun_output = directory.path().join("host").to_string_lossy().into_owned();
    let mut algorithm = project.algorithms[binding].clone();
    algorithm.generated_name = "pc_case".into();
    algorithm.inputs = vec![
        Variable {
            name: "narrow".into(),
            data_type: VariableType::Uint16,
            dimension: 1,
        },
        Variable {
            name: "wide".into(),
            data_type: VariableType::Double,
            dimension: 1,
        },
    ];
    algorithm.outputs = algorithm
        .inputs
        .iter()
        .cloned()
        .map(|mut v| {
            v.name = format!("out_{}", v.name);
            v
        })
        .collect();
    project.algorithms = vec![algorithm];
    if let PeripheralSettings::Sci(sci) = &mut project.targets[0].peripherals[1].settings {
        sci.baud = 115200;
    }
    let host = PathBuf::from(&project.sfun_output).join("pc_case");
    for candidate in build(&project).unwrap().candidates {
        if candidate.path.starts_with(&host) {
            std::fs::create_dir_all(candidate.path.parent().unwrap()).unwrap();
            std::fs::write(candidate.path, candidate.bytes).unwrap();
        }
    }
    (directory, host)
}
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/generation/fixtures")
}
fn compiler(host: &Path) -> Command {
    let mut command = Command::new("gcc");
    command
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wno-unused-function",
        ])
        .arg(format!("-I{}", host.display()));
    command
}
fn run(mut command: Command, executable: &Path) {
    let compile = command
        .arg("-o")
        .arg(executable)
        .output()
        .expect("Host C behavior tests require gcc; no compiler is not a passing test");
    assert!(
        compile.status.success(),
        "C compile failed:\n{}\n{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );
    let result = Command::new(executable).output().unwrap();
    assert!(
        result.status.success(),
        "C behavior failed:\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    println!("{}", String::from_utf8_lossy(&result.stdout));
}
fn executable(directory: &tempfile::TempDir) -> PathBuf {
    directory.path().join(if cfg!(windows) {
        "host-test.exe"
    } else {
        "host-test"
    })
}

// Exact namespace-only migration is deliberate: retain the mature transport code.
#[test]
fn pc_runtime_sources_retain_the_mature_implementations() {
    let names = Names::new("pc_case").unwrap();
    for (binding, transport) in [(0, "pc_socket"), (1, "pc_udp")] {
        let (_directory, host) = generated(binding);
        for extension in ["c", "h"] {
            let old = std::fs::read_to_string(
                root().join(format!("app/templates/{transport}.{extension}.in")),
            )
            .unwrap();
            let actual =
                std::fs::read_to_string(host.join(format!("pc_case_{transport}.{extension}")))
                    .unwrap();
            assert_eq!(actual, normalized(&names.render(&old)));
        }
    }
    let (_directory, host) = generated(2);
    let old = std::fs::read_to_string(root().join("simulink/c2837x_block_pc_serial.c")).unwrap();
    assert_eq!(
        std::fs::read_to_string(host.join("pc_case_pc_serial.c")).unwrap(),
        normalized(&old.replace("\"c2837x_block_pc_serial.h\"", "\"pc_case_pc_serial.h\""))
    );
}

#[cfg(windows)]
fn socket_fixture(binding: usize, udp: bool) {
    let (directory, host) = generated(binding);
    let transport = if udp { "pc_udp" } else { "pc_socket" };
    let mut command = compiler(&host);
    command
        .arg("-include")
        .arg(fixtures().join("pc_syscalls.h"));
    if udp {
        command.arg("-DPC_TEST_UDP");
    }
    command
        .arg(host.join(format!("pc_case_{transport}.c")))
        .arg(host.join("pc_case_protocol.c"))
        .arg(fixtures().join("pc_transport_semantics.c"))
        .arg("-lws2_32");
    run(command, &executable(&directory));
}
#[test]
#[cfg(windows)]
fn pc_generated_tcp_preserves_stream_deadlines_and_errors() {
    socket_fixture(0, false);
}
#[test]
#[cfg(windows)]
fn pc_generated_udp_preserves_datagrams_deadlines_and_errors() {
    socket_fixture(1, true);
}

#[test]
fn pc_generated_sci_preserves_mature_transport_and_actual_baud_errors() {
    let (directory, host) = generated(2);
    let mut command = compiler(&host);
    command
        .arg("-DC2837X_PC_SERIAL_TEST_SEAM")
        .arg(format!("-I{}", root().join("simulink").display()))
        .arg(format!("-I{}", root().join("tests/pc").display()))
        .arg(host.join("pc_case_pc_serial.c"))
        .arg(host.join("pc_case_protocol.c"))
        .arg(fixtures().join("pc_serial_binding.c"));
    run(command, &executable(&directory));
}
#[test]
fn pc_generated_codecs_commit_atomically_for_tcp_udp_and_sci() {
    for binding in [0, 1, 2] {
        let (directory, host) = generated(binding);
        let mut command = compiler(&host);
        command
            .arg(format!(
                "-I{}",
                root().join("tests/app/support/sci_host").display()
            ))
            .arg(host.join("pc_case_sfun_io.c"))
            .arg(fixtures().join("pc_codec_atomic.c"));
        run(command, &executable(&directory));
    }
}
