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
    matlab_client(&out_dir);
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

// Build the embedded engine client against the oldest installed SDK unless explicitly pinned.
fn matlab_client(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=src/matlab/client.cpp");
    println!("cargo:rerun-if-env-changed=PIL_MATLAB_SDK");
    let root = env::var_os("PIL_MATLAB_SDK")
        .map(PathBuf::from)
        .or_else(|| {
            let installations = Command::new("reg.exe")
                .args([
                    "query",
                    r"HKLM\SOFTWARE\MathWorks\MATLAB",
                    "/s",
                    "/v",
                    "MATLABROOT",
                ])
                .output()
                .ok()?;
            let mut paths = String::from_utf8_lossy(&installations.stdout)
                .lines()
                .filter_map(|line| {
                    line.split_once("REG_SZ")
                        .map(|(_, p)| PathBuf::from(p.trim()))
                })
                .filter(|p| p.join("extern/include/MatlabEngine.hpp").is_file())
                .collect::<Vec<_>>();
            paths.sort();
            paths.into_iter().next()
        })
        .expect("Set PIL_MATLAB_SDK to the MATLAB installation root containing extern/include");
    let lib = root.join("extern/lib/win64/microsoft");
    let compiler = cc::Build::new().cpp(true).get_compiler();
    assert!(
        compiler.is_like_msvc(),
        "Build the MATLAB client with x64 MSVC"
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("extern/include/MatlabEngine.hpp").display()
    );
    let status = compiler
        .to_command()
        .args([
            "/nologo",
            "/EHsc",
            "/std:c++17",
            "/MD",
            "/O2",
            "/utf-8",
            "/I",
        ])
        .arg(root.join("extern/include"))
        .arg("src/matlab/client.cpp")
        .arg(format!("/Fo{}", out.join("client.obj").display()))
        .arg(format!("/Fe{}", out.join("pil-engine.exe").display()))
        .arg(lib.join("libMatlabEngine.lib"))
        .arg(lib.join("libMatlabDataArray.lib"))
        .status()
        .expect("MSVC compiler");
    assert!(status.success(), "MATLAB C++ Engine client build failed");
}
