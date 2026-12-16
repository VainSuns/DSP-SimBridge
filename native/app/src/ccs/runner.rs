use super::*;
use crate::matlab::{Batch, Choice};
use crate::{
    generation,
    model::{Id, TargetKind},
    output::{Action, Preview},
};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Generate,
    Build,
    Rebuild,
    Clean,
    Both,
    Reset,
}
pub enum Event {
    MatlabLine(PathBuf, String),
    MatlabResult(String, Result<String, String>, Duration, PathBuf),
    Session(serde_json::Value),
    Started(PathBuf),
    Line(String),
    Review(Box<Preview>, Sender<Option<Box<Preview>>>),
    Result(Id, Result<String, String>, Duration, PathBuf),
}
pub struct Job {
    pub tx: Sender<Event>,
    pub stop: Arc<AtomicBool>,
    pub release: bool,
    pub mode: Mode,
    pub home: PathBuf,
}
fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))[..16].into()
}
impl Job {
    pub fn automatic(p: &Project) -> Option<Choice> {
        match (p.build.auto_dsp, p.build.auto_mex) {
            (true, true) => Some(Choice::All),
            (true, false) => Some(Choice::Dsp),
            (false, true) => Some(Choice::Mex),
            _ => None,
        }
    }

    pub fn schedule(
        self,
        project: Project,
        mut ids: Vec<Id>,
        batch: Batch,
        mut choice: Choice,
        one: Option<Id>,
    ) {
        let mut job = self;
        let mode = job.mode;

        if matches!(mode, Mode::Generate | Mode::Both) {
            job.mode = Mode::Generate;
            ids = job.run(&project, &ids);
            if ids.is_empty() {
                return;
            }
            if mode == Mode::Generate {
                let Some(automatic) = Self::automatic(&project) else {
                    return;
                };
                choice = automatic;
            }
            job.mode = Mode::Build;
        }
        std::thread::scope(|scope| {
            if choice != Choice::Dsp {
                scope.spawn(|| batch.run(&project, &ids, one, job.mode));
            }
            if choice != Choice::Mex {
                job.run(&project, &ids);
            }
        });
    }

    fn line(&self, s: impl Into<String>) {
        let _ = self.tx.send(Event::Line(s.into()));
    }
    fn check(&self) -> Result<(), String> {
        if self.stop.load(Ordering::Relaxed) {
            Err("已停止".into())
        } else {
            Ok(())
        }
    }
    fn generate(&self, p: &Project, id: Id) -> Result<(), String> {
        let mut review = Box::new(generation::combined_preview(p, id)?);
        if !review.adoption().is_empty()
            || !review.unknown().is_empty()
            || review.files.iter().any(|f| f.action == Action::Decide)
        {
            let (tx, rx) = mpsc::channel();
            self.tx
                .send(Event::Review(review, tx))
                .map_err(|_| "界面已关闭")?;
            loop {
                self.check()?;
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Some(answer)) => {
                        review = answer;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    _ => return Err("已取消本目标生成".into()),
                }
            }
        }
        self.check()?;
        let report = generation::combined_commit(p, id, &review)?;
        if !report.success {
            return Err(report
                .files
                .iter()
                .filter(|f| !f.message.is_empty())
                .map(|f| f.message.as_str())
                .collect::<Vec<_>>()
                .join("\n"));
        }
        self.line(format!("目标 {id} 已核对 {} 个文件", report.files.len()));
        Ok(())
    }
    fn ccs(&self, e: &Environment, ws: &Path, app: &str, args: &[&str]) -> Result<(), String> {
        self.check()?;
        let eclipse = e.ccs.join("ccs/eclipse");
        let mut cmd = Command::new(eclipse.join("eclipsec.exe"));
        cmd.current_dir(&eclipse)
            .env("XDCTOOLS_JAVA_HOME", eclipse.join("jre"))
            .args(["-noSplash", "-data"])
            .arg(ws)
            .arg("-application")
            .arg(format!("com.ti.ccstudio.apps.{app}"))
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().map_err(io)?;
        let streams: [Box<dyn std::io::Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        let readers = streams.map(|stream| {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                for b in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&b).trim_end().to_string();
                    if tx.send(Event::Line(line)).is_err() {
                        break;
                    }
                }
            })
        });
        let status = loop {
            if let Some(exit) = child.try_wait().map_err(io)? {
                break exit;
            }
            if self.stop.load(Ordering::Relaxed) {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = Command::new("taskkill.exe")
                        .args(["/PID", &child.id().to_string(), "/T", "/F"])
                        .creation_flags(0x08000000)
                        .status();
                }
                let _ = child.kill();
                break child.wait().map_err(io)?;
            }
            std::thread::sleep(Duration::from_millis(120));
        };
        for t in readers {
            let _ = t.join();
        }
        self.check()?;
        if !status.success() {
            return Err(format!("CCS {app} 失败 ({status})"));
        }
        Ok(())
    }
    fn target(&self, p: &Project, id: Id, root: &Path) -> Result<String, String> {
        let t = p.target(id).ok_or("找不到目标")?;
        let gen_files = matches!(self.mode, Mode::Generate | Mode::Both);
        let supported = t.ccs.enabled;
        if !supported && !gen_files {
            return Ok("跳过 · 未启用 CCS".into());
        }
        if !root.is_absolute() {
            return Err("请先设置 DSP 输出目录。".into());
        }
        crate::output::validate_path(root)?;
        let locks = self.home.join("locks");
        fs::create_dir_all(&locks).map_err(io)?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(locks.join(hash(&crate::output::path_key(root))))
            .map_err(io)?;
        lock.try_lock().map_err(|_| "此目标正在构建")?;
        if gen_files {
            self.generate(p, id)?;
            if !supported {
                return Ok("已生成源码 · 跳过 CCS".into());
            }
            if self.mode == Mode::Generate {
                return Ok("已生成工程".into());
            }
        }
        let e = resolve(t)?;
        let name = name(p, t)?;
        for f in [".project", ".ccsproject", ".cproject", "Debug", "Release"] {
            crate::output::validate_path(&root.join(f))?;
        }
        let project = fs::read_to_string(root.join(".project")).map_err(io)?;
        if !project.contains(&format!("<name>{name}</name>")) {
            return Err("当前工程名称与 .project 不一致，请先生成工程。".into());
        }
        let xml = fs::read_to_string(root.join(".cproject")).map_err(io)?;
        let sdk = e
            .sdk
            .to_string_lossy()
            .replace('\\', "/")
            .replace('&', "&amp;");
        let suffix = match t.kind {
            TargetKind::C6655 => "pdk_c665x_2_0_16/packages",
            TargetKind::F28377D => "device_support/f2837xd",
        };
        if t.kind == TargetKind::F28377D && !xml.contains(&format!("compilerID.ABI.{}\"", t.abi)) {
            return Err("工程 ABI 已变更，请重新生成工程。".into());
        }
        if t.kind == TargetKind::F28377D && self.mode != Mode::Clean {
            let macros = xml.matches("value=\"_FLASH\"").count();
            let expected = if t.ccs.flash { 2 } else { 0 };
            if macros != expected {
                return Err(
                    "RAM / Flash 编译宏与板卡设置不一致，请重新生成工程并更新 .cproject。".into(),
                );
            }
            let cmd = root.join(CPU1_CMD);
            crate::output::validate_path(&cmd)?;
            if !cmd.is_file() || root.join("linker/ram.cmd").exists() {
                return Err(format!(
                    "请重新生成工程并确认仅使用 {CPU1_CMD}，旧 linker/ram.cmd 需归档。"
                ));
            }
        }
        // CCS 12 resolves registered SDK paths to product macros on import.
        // The linked device sources in .project still pin the actual SDK root.
        let device = format!("{}/{suffix}", sdk.trim_end_matches('/'));
        let compatible = match t.kind {
            TargetKind::C6655 => xml.contains(&device),
            TargetKind::F28377D => {
                project.contains(&format!(
                    "<location>{device}/common/source/F2837xD_SysCtrl.c</location>"
                )) && (xml.contains(&device)
                    || xml.contains("${COM_TI_C2000WARE_INSTALL_DIR}/device_support/f2837xd"))
            }
        };
        if !compatible {
            return Err("工程与 SDK 路径不匹配，请先更新工程配置。".into());
        }
        let base = self
            .home
            .join("workspaces")
            .join(hash(&p.project_id))
            .join(id.to_string())
            .join(hash(&e.id));
        fs::create_dir_all(&base).map_err(io)?;
        let marker = base.join("generation");
        if self.mode == Mode::Reset {
            fs::write(&marker, uuid::Uuid::new_v4().to_string()).map_err(io)?;
        }
        let key = format!(
            "{}|{}|{}|{}|{}",
            root.display(),
            name,
            e.ccs.display(),
            sdk,
            fs::read_to_string(marker).unwrap_or_default()
        );
        let key = if t.kind == TargetKind::F28377D {
            format!("{key}|{}|{}|{}", t.abi, t.ccs.flash, hash(&project))
        } else {
            key
        };
        let ws = base.join(hash(&key));
        fs::create_dir_all(&ws).map_err(io)?;
        if !ws
            .join(".metadata/.plugins/org.eclipse.core.resources/.projects")
            .join(&name)
            .is_dir()
        {
            self.line(format!("导入 {name}"));
            self.ccs(
                &e,
                &ws,
                "importProject",
                &["-ccs.location", root.to_str().ok_or("路径无效")?],
            )?;
        }
        if self.mode == Mode::Reset {
            return Ok("工作空间已重建".into());
        }
        let config = if self.release { "Release" } else { "Debug" };
        // CCS reuses Debug/Release object directories across workspaces.
        // Recompile SDK sources (notably InitSysCtrl) when _FLASH changes.
        let location_changed = t.kind == TargetKind::F28377D
            && fs::read_to_string(root.join(config).join("makefile"))
                .is_ok_and(|make| make.contains("--define=_FLASH") != t.ccs.flash);
        let kind = match self.mode {
            Mode::Clean => "clean",
            Mode::Rebuild => "full",
            _ if location_changed => "full",
            _ => "incremental",
        };
        self.line(format!("{name} · {config} · {kind}"));
        self.ccs(
            &e,
            &ws,
            "buildProject",
            &[
                "-ccs.projects",
                &name,
                "-ccs.configuration",
                config,
                "-ccs.buildType",
                kind,
            ],
        )?;
        let out = root.join(config).join(format!("{name}.out"));
        if self.mode == Mode::Clean {
            return if out.exists() {
                Err("清理后仍存在输出文件".into())
            } else {
                Ok("已清理".into())
            };
        }
        if !out.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
            return Err("CCS 未生成有效的 .out 文件".into());
        }
        Ok(out.display().to_string())
    }
    pub fn run(&self, p: &Project, ids: &[Id]) -> Vec<Id> {
        let mut completed = Vec::new();
        for &id in ids {
            if self.check().is_err() {
                break;
            }
            let start = Instant::now();
            let root = Path::new(&p.dsp_output).join(format!("target_{id}"));
            let _ = self.tx.send(Event::Started(root.join(if self.release {
                "Release"
            } else {
                "Debug"
            })));
            self.line(format!("──── Target {id} · {:?} ────", self.mode));
            let result = self.target(p, id, &root);
            if result.is_ok() {
                completed.push(id);
            }
            let _ = self
                .tx
                .send(Event::Result(id, result, start.elapsed(), root));
        }
        completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires CCS 12.7 and C2000Ware 5.04"]
    fn f28377d_ccs_smoke() {
        for (flash, abi, external) in [
            (true, "eabi", false),
            (true, "coffabi", false),
            (false, "eabi", false),
            (false, "coffabi", false),
            (true, "eabi", true),
        ] {
            println!("Checking flash={flash} abi={abi} external={external}");
            let dir = tempfile::Builder::new()
                .prefix("pil_f28377d_")
                .tempdir()
                .unwrap();
            let tmp = dir.path();
            println!("Root {}", tmp.display());
            let mut p = crate::demo::project();
            p.targets[0].abi = abi.into();
            p.targets[0].ccs.flash = flash;
            if external {
                let cmd = tmp.join("user layout.cmd");
                fs::write(
                    &cmd,
                    include_bytes!("../generation/templates/f28377d_ccs/flash.cmd"),
                )
                .unwrap();
                p.targets[0].ccs.custom_cmd = Some(cmd.display().to_string());
            }
            let custom = tmp.join("user_init.c");
            fs::write(&custom, "int User_Init(void) { return 0; }\n").unwrap();
            p.targets[0].custom_files.push(crate::model::CustomFile {
                source_path: custom.display().to_string(),
                directory: "custom".into(),
                init: Some(crate::model::InitFunction {
                    name: "User_Init".into(),
                    return_type: crate::model::InitReturn::Int,
                }),
            });
            p.dsp_output = tmp.join("dsp").display().to_string();
            let (tx, rx) = mpsc::channel();
            let mut job = Job {
                tx,
                stop: Default::default(),
                release: false,
                mode: Mode::Both,
                home: tmp.join("home"),
            };
            for release in [false, true] {
                job.release = release;
                let res = job.target(&p, 1, &tmp.join("dsp/target_1"));
                for e in rx.try_iter() {
                    if let Event::Line(s) = e {
                        println!("{s}")
                    }
                }
                println!("{res:?}");
                let out = res.unwrap();
                let map = fs::read_to_string(Path::new(&out).with_extension("map")).unwrap();
                for symbol in [
                    if flash { "FLASH" } else { "GS_CODE" },
                    "GS_DATA",
                    if external {
                        "code_start"
                    } else {
                        "pil_ram_start"
                    },
                    "User_Init",
                    "_system_pre_init",
                ] {
                    assert!(map.contains(symbol), "{symbol} absent from {out}");
                }
                let entry = if flash { "00080000" } else { "00000000" };
                assert!(
                    map.lines()
                        .any(|line| line.contains("ENTRY POINT SYMBOL") && line.contains(entry)),
                    "wrong boot address: {}",
                    map.lines().take(8).collect::<Vec<_>>().join(" ")
                );
                for name in ["RamfuncsLoadStart", "RamfuncsRunStart", "RamfuncsLoadSize"] {
                    assert_eq!(map.contains(name), flash, "{name} in {out}");
                }
                let bytes = fs::read(&out).unwrap();
                assert_eq!(bytes.starts_with(b"\x7fELF"), abi == "eabi");
                let review = generation::combined_preview(&p, 1).unwrap();
                assert!(review.unknown().is_empty(), "{:?}", review.unknown());
                assert!(!review.files.iter().any(|f| f.action == Action::Decide));
                job.mode = Mode::Rebuild;
            }
        }
    }
    #[test]
    fn continues_after_failure_and_honors_stop() {
        let home = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let job = Job {
            tx,
            stop: Default::default(),
            release: false,
            mode: Mode::Build,
            home: home.path().to_owned(),
        };
        let mut p = crate::demo::project();
        p.targets[0].ccs.enabled = false;
        job.run(&p, &[2, 1]);
        let results = rx
            .try_iter()
            .filter_map(|e| {
                if let Event::Result(id, r, ..) = e {
                    Some((id, r.is_ok()))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(results, [(2, false), (1, true)]);
        job.stop.store(true, Ordering::Relaxed);
        job.run(&p, &[1]);
        assert!(rx.try_recv().is_err());
    }
    #[test]
    #[ignore = "requires CCS 9.3 and Processor SDK C665x"]
    fn ccs_smoke() {
        let tmp = tempfile::Builder::new()
            .prefix("pil_ccs_")
            .tempdir()
            .unwrap()
            .keep();
        println!("Root {}", tmp.display());
        let mut p = crate::demo::project();
        p.dsp_output = tmp.join("dsp").display().to_string();
        p.sfun_output = String::new();
        let (tx, rx) = mpsc::channel();
        let mut job = Job {
            tx,
            stop: Default::default(),
            release: false,
            mode: Mode::Both,
            home: tmp.join("data"),
        };
        for (release, mode) in [
            (false, Mode::Both),
            (false, Mode::Build),
            (false, Mode::Clean),
            (false, Mode::Rebuild),
            (true, Mode::Rebuild),
        ] {
            job.release = release;
            job.mode = mode;
            let result = job.target(&p, 2, &tmp.join("dsp/target_2"));
            if mode == Mode::Both {
                let review = generation::combined_preview(&p, 2).unwrap();
                assert!(review.unknown().is_empty(), "{:?}", review.unknown());
                assert!(!review.files.iter().any(|f| f.action == Action::Decide));
                assert!(generation::combined_commit(&p, 2, &review).unwrap().success);
            }
            if mode == Mode::Rebuild && result.is_ok() {
                let dir = tmp
                    .join("dsp/target_2")
                    .join(if release { "Release" } else { "Debug" });
                let command = fs::read_to_string(dir.join("configPkg/linker.cmd")).unwrap();
                let options = fs::read_to_string(dir.join("configPkg/compiler.opt")).unwrap();
                for version in ["bios_6_76_03_01", "ndk_3_61_01_01", "pdk_c665x_2_0_16"] {
                    assert!(options.contains(version))
                }
                assert!(!command.contains("bios_mcsdk") && !options.contains("bios_mcsdk"));
                assert!(command.contains("ndk_3_61_01_01") && command.contains("pdk_c665x_2_0_16"));
            }
            for e in rx.try_iter() {
                if let Event::Line(s) = e {
                    println!("{s}")
                }
            }
            println!("{result:?}");
            assert!(result.is_ok())
        }
    }

    #[test]
    #[ignore = "Requires CCS 9.3, Processor SDK C665x and MATLAB"]
    fn joint_build_smoke() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = crate::demo::project();
        p.dsp_output = dir.path().join("dsp").display().to_string();
        p.sfun_output = dir.path().join("sfun").display().to_string();
        p.build.auto_dsp = true;
        p.build.auto_mex = true;
        let (tx, rx) = mpsc::channel();
        let job = Job {
            tx: tx.clone(),
            stop: Default::default(),
            mode: Mode::Generate,
            release: false,
            home: dir.path().join("work"),
        };
        let batch = Batch {
            tx,
            stop: job.stop.clone(),
            service: Default::default(),
            config: crate::matlab::Config {
                root: std::env::var("PIL_MATLAB_ROOT").unwrap().into(),
                mingw: std::env::var("MW_MINGW64_LOC").unwrap_or_default().into(),
                ..Default::default()
            },
            out: dir.path().join("mex"),
        };
        let name = name(&p, p.target(2).unwrap()).unwrap();
        let mex = p
            .algorithms
            .iter()
            .filter(|a| p.device_for(a).unwrap().target_id == Some(2))
            .map(|a| batch.out.join(format!("{}_sfun.mexw64", a.generated_name)))
            .collect::<Vec<_>>();
        job.schedule(p, vec![2], batch, Choice::Dsp, None);
        for e in rx.try_iter() {
            match e {
                Event::Result(_, r, ..) | Event::MatlabResult(_, r, ..) => {
                    println!("{}", r.unwrap())
                }
                Event::Line(s) => println!("{s}"),
                _ => (),
            }
        }
        assert!(
            dir.path()
                .join(format!("dsp/target_2/Debug/{name}.out"))
                .is_file()
        );
        assert!(!mex.is_empty() && mex.iter().all(|f| f.is_file()));
    }
}
