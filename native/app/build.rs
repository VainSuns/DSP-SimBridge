use std::{env, fs, path::PathBuf, process::Command};

const APP_NAME: &str = "PIL Workbench";

fn main() {
    println!("cargo:rustc-env=PIL_WORKBENCH_APP_NAME={APP_NAME}");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let binary_name = env!("CARGO_PKG_NAME");
    let version = env!("CARGO_PKG_VERSION");
    let major = env!("CARGO_PKG_VERSION_MAJOR");
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    let flags = if env!("CARGO_PKG_VERSION_PRE").is_empty() {
        "0x0L"
    } else {
        "0x2L"
    };
    fs::write(
        out_dir.join("app-version.h"),
        format!(
            r#"#define APP_NAME "{APP_NAME}"
#define APP_FILENAME "{binary_name}.exe"
#define APP_VERSION "{version}"
#define APP_VERSION_NUMERIC {major},{minor},{patch},0
#define APP_VERSION_FLAGS {flags}
"#
        ),
    )
    .expect("write application version definitions");

    let compiler = sdk_resource_compiler().unwrap_or_else(|| PathBuf::from("rc.exe"));
    let resource = out_dir.join("app.res");
    let status = Command::new(&compiler)
        .args(["/nologo", "/i"])
        .arg(&out_dir)
        .arg("/fo")
        .arg(&resource)
        .arg("assets/app.rc")
        .status()
        .unwrap_or_else(|error| {
            panic!(
                "Windows SDK resource compiler {}: {error}",
                compiler.display()
            )
        });
    assert!(status.success(), "Application resource compilation failed");
    println!(
        "cargo:rustc-link-arg-bin={binary_name}={}",
        resource.display()
    );
}

fn sdk_resource_compiler() -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("ProgramFiles(x86)")?);
    let versions = fs::read_dir(root.join("Windows Kits/10/bin")).ok()?;
    versions
        .filter_map(Result::ok)
        .map(|version| version.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
}
