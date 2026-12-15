//! Per-project MEX builds. MATLAB only sees private snapshots, never the live binary.
mod engine;
use crate::{
    ccs::{
        data,
        runner::{Event, Mode},
    },
    model::{Id, Project},
    output::validate_path,
};
pub use engine::Service;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::Instant,
};
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub root: PathBuf,
    pub mingw: PathBuf,
    pub desktop: bool,
    pub add_path: bool,
    pub timeout: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            root: Default::default(),
            mingw: Default::default(),
            desktop: false,
            add_path: true,
            timeout: 300,
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if !self.root.is_absolute() || !self.root.join("bin/matlab.exe").is_file() {
            return Err("请在构建设置指定 MATLAB 安装根目录".into());
        }
        for lib in [
            "extern/bin/win64/libMatlabEngine.dll",
            "bin/win64/libMatlabDataArray.dll",
        ] {
            if !self.root.join(lib).is_file() {
                return Err(format!(
                    "指定 MATLAB 安装缺少 {}",
                    self.root.join(lib).display()
                ));
            }
        }
        if !self.mingw.as_os_str().is_empty()
            && (!self.mingw.is_absolute() || !self.mingw.join("bin/gcc.exe").is_file())
        {
            return Err("MinGW 根目录中找不到 bin/gcc.exe".into());
        }
        if !(1..=86400).contains(&self.timeout) {
            return Err("超时范围为 1 至 86400 秒".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub matlab: Option<Config>,
    pub auto_dsp: bool,
    pub auto_mex: bool,
}
impl Options {
    pub fn implicit(&self) -> bool {
        self == &Self::default()
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Choice {
    #[default]
    All,
    Dsp,
    Mex,
}
impl Choice {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部构建",
            Self::Dsp => "编译 DSP",
            Self::Mex => "编译 S-Function",
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Defaults {
    pub config: Config,
    pub choice: Choice,
}
impl Defaults {
    pub fn load() -> Result<Self, String> {
        let path = data().join("build.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)
    }
    pub fn save(&self) -> Result<(), String> {
        let root = data();
        fs::create_dir_all(&root).map_err(err)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&root).map_err(err)?;
        serde_json::to_writer_pretty(&mut tmp, self).map_err(err)?;
        tmp.persist(root.join("build.json")).map_err(err)?;
        Ok(())
    }
}
pub fn directory(project_file: Option<&Path>, p: &Project) -> PathBuf {
    project_file
        .and_then(Path::parent)
        .or_else(|| Path::new(&p.sfun_output).parent())
        .unwrap_or(Path::new(""))
        .join("mex")
}
#[derive(Serialize, Deserialize)]
struct Record {
    project: String,
    input: String,
    binary: String,
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    validate_path(path)?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(err)?;
    temp.write_all(bytes).map_err(err)?;
    temp.persist(path).map_err(err)?;
    Ok(())
}
fn snapshot(src: &Path, stage: &Path, script: &str, env: &Value) -> Result<String, String> {
    validate_path(src)?;
    let mut hash = Sha256::new();
    hash.update(env.to_string());
    let mut files = fs::read_dir(src)
        .map_err(|e| format!("请先生成 S-Function · {} · {e}", src.display()))?
        .map(|f| f.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    files.sort();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy();
        if name != script
            && !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("c" | "h" | "inc")
            )
        {
            continue;
        }
        validate_path(&path)?;
        let bytes = fs::read(&path).map_err(err)?;
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(&bytes));
        fs::write(stage.join(name.as_ref()), bytes).map_err(err)?;
    }
    if !stage.join(script).is_file() {
        return Err(format!("请先生成 {script}"));
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub struct Batch {
    pub tx: Sender<Event>,
    pub stop: Arc<AtomicBool>,
    pub service: Service,
    pub config: Config,
    pub out: PathBuf,
}
impl Batch {
    fn log(&self, src: &Path, msg: String) {
        for line in msg.lines() {
            let _ = self.tx.send(Event::MatlabLine(src.into(), line.into()));
        }
    }
    fn request(&self, req: Value, src: &Path) -> Result<Value, String> {
        self.service
            .request(&self.config, req, &self.stop, &|s| self.log(src, s))
    }
    fn connect(&self) -> Result<Value, String> {
        let mut v = self.request(json!({"op":"connect"}), &self.out)?;
        let _ = self.tx.send(Event::Session(v.clone()));
        self.log(
            &self.out,
            format!("{} · {} · {}", v["name"], v["version"], v["compiler"]),
        );
        if v["compiler"].as_str().unwrap_or_default().is_empty() {
            return Err("未选择 C 编译器，请在 MATLAB 运行 mex -setup C 或配置 MinGW 路径".into());
        }
        if v["ext"] != "mexw64" {
            return Err("需要 Windows 64 位 MATLAB".into());
        }
        v["root"] = json!(self.config.root);
        v["mingw"] = json!(self.config.mingw);
        if let Some((_, file)) = v["compiler"].as_str().and_then(|s| s.rsplit_once(" | "))
            && let Ok(bytes) = fs::read(file)
        {
            v["options"] = json!(digest(&bytes));
        }
        v["name"] = Value::Null;
        v["owned"] = Value::Null;
        Ok(v)
    }
    pub fn run(&self, p: &Project, ids: &[Id], one: Option<Id>, mode: Mode) {
        let mut env = None;
        let mut any = false;
        for a in &p.algorithms {
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            if one.is_some_and(|id| id != a.id)
                || !p
                    .device_for(a)
                    .and_then(|d| d.target_id)
                    .is_some_and(|id| ids.contains(&id))
            {
                continue;
            }
            any = true;
            let started = Instant::now();
            let name = &a.generated_name;
            self.log(&self.out, format!("──── {name} · {mode:?} ────"));
            let result = self.build(p, name, mode, &mut env);
            let timed_out = result.as_ref().is_err_and(|s| s.contains("MATLAB 超时"));
            let _ = self.tx.send(Event::MatlabResult(
                name.clone(),
                result,
                started.elapsed(),
                self.out.clone(),
            ));
            if timed_out {
                self.log(&self.out, "超时，已停止后续 MATLAB 任务".into());
                break;
            }
        }
        if !any {
            let _ = self.tx.send(Event::MatlabResult(
                "S-Function".into(),
                Err("没有匹配的已绑定算法".into()),
                Default::default(),
                self.out.clone(),
            ));
        }
    }
    fn build(
        &self,
        p: &Project,
        name: &str,
        mode: Mode,
        env: &mut Option<Result<Value, String>>,
    ) -> Result<String, String> {
        crate::interface::validate_name(name)?;
        if !self.out.is_absolute() || p.project_id.is_empty() {
            return Err("请先保存工程或选择 S-Function 输出目录".into());
        }
        if mode != Mode::Clean && !Path::new(&p.sfun_output).is_absolute() {
            return Err("请设置 S-Function 输出目录".into());
        }
        validate_path(&self.out)?;
        let target = self.out.join(format!("{name}_sfun.mexw64"));
        let record = target.with_extension("pil.json");
        validate_path(&target)?;
        validate_path(&record)?;
        if mode == Mode::Clean && !self.out.exists() {
            return Ok("无需清理".into());
        }
        fs::create_dir_all(&self.out).map_err(err)?;
        validate_path(&self.out.join(".pil.lock"))?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.out.join(".pil.lock"))
            .map_err(err)?;
        lock.try_lock().map_err(|_| "MEX 目录正在构建")?;
        let old = if record.exists() {
            Some(serde_json::from_slice::<Record>(&fs::read(&record).map_err(err)?).map_err(err)?)
        } else {
            None
        };
        if old.as_ref().is_some_and(|r| r.project != p.project_id)
            || old.is_none() && target.exists()
        {
            return Err(format!("拒绝覆盖未受本工程管理的文件 {}", target.display()));
        }
        if mode == Mode::Clean {
            if target.exists() {
                fs::remove_file(&target).map_err(err)?;
            }
            if record.exists() {
                fs::remove_file(&record).map_err(err)?;
            }
            return Ok("已清理".into());
        }
        let mut state = old.unwrap_or(Record {
            project: p.project_id.clone(),
            input: String::new(),
            binary: String::new(),
        });
        let previous = std::mem::take(&mut state.input);
        // Invalidate before any fallible operation so interrupted builds cannot appear current.
        replace(&record, &serde_json::to_vec(&state).map_err(err)?)?;
        let src = Path::new(&p.sfun_output).join(name);
        let result = (|| -> Result<String, String> {
            let environment = env
                .get_or_insert_with(|| self.connect())
                .as_ref()
                .map_err(Clone::clone)?;
            let stage = tempfile::tempdir_in(&self.out).map_err(err)?;
            let script = format!("build_{name}_sfun.m");
            let input = snapshot(&src, stage.path(), &script, environment)?;
            let cached = mode != Mode::Rebuild
                && previous == input
                && fs::read(&target).is_ok_and(|b| digest(&b) == state.binary);
            if !cached {
                let entry = stage.path().join("pil_engine_entry.m");
                fs::write(
                    &entry,
                    include_str!("pil_engine_entry.m").replace("@NAME@", name),
                )
                .map_err(err)?;
                self.request(json!({"op":"build","script":entry}), &src)?;
                let bytes =
                    fs::read(stage.path().join(target.file_name().unwrap())).map_err(err)?;
                if bytes.is_empty() || self.stop.load(Ordering::Relaxed) {
                    return Err("构建已取消或产物为空".into());
                }
                state.binary = digest(&bytes);
                replace(&target, &bytes)?;
            }
            state.input = input;
            replace(&record, &serde_json::to_vec(&state).map_err(err)?)?;
            Ok(format!(
                "{}{}",
                if cached { "已是最新 · " } else { "" },
                target.display()
            ))
        })();
        if result.is_ok()
            && self.config.add_path
            && let Err(e) = self.request(json!({"op":"path","path":self.out}), &src)
        {
            self.log(&src, format!("warning: 添加 MATLAB 路径失败 · {e}"))
        }
        result.map_err(|e| {
            if target.exists() {
                format!("旧产物已过期 · {e}")
            } else {
                e
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_inputs_and_ownership() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("host");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("build.m"), "a").unwrap();
        let key = |env: &str| {
            snapshot(
                &src,
                tempfile::tempdir().unwrap().path(),
                "build.m",
                &json!(env),
            )
            .unwrap()
        };
        let first = key("A");
        assert_ne!(first, key("B"));
        fs::write(src.join("config.h"), "define").unwrap();
        assert_ne!(first, key("A"));
        let mut p = crate::demo::project();
        p.sfun_output = src.display().to_string();
        assert_eq!(directory(None, &p), dir.path().join("mex"));
        let (tx, _rx) = std::sync::mpsc::channel();
        let job = Batch {
            tx,
            stop: Default::default(),
            service: Default::default(),
            config: Default::default(),
            out: directory(None, &p),
        };
        fs::create_dir(&job.out).unwrap();
        let target = job.out.join("test_sfun.mexw64");
        fs::write(&target, "foreign").unwrap();
        assert!(job.build(&p, "test", Mode::Clean, &mut None).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"foreign");
    }
    #[test]
    fn old_projects_inherit_and_overrides_roundtrip() {
        let mut p = crate::demo::project();
        let v = serde_json::to_value(&p).unwrap();
        assert!(v.get("build").is_none());
        assert_eq!(serde_json::from_value::<Project>(v).unwrap(), p);
        p.build.auto_mex = true;
        p.build.matlab = Some(Config {
            desktop: true,
            ..Default::default()
        });
        assert_eq!(
            serde_json::from_slice::<Project>(&serde_json::to_vec(&p).unwrap()).unwrap(),
            p
        );
    }
    #[test]
    #[ignore = "Requires MATLAB and a configured C MEX compiler"]
    fn mex_smoke() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = crate::demo::project();
        p.dsp_output = dir.path().join("dsp").display().to_string();
        p.sfun_output = dir.path().join("sfun").display().to_string();
        let preview = crate::generation::preview(&p).unwrap();
        assert!(crate::generation::commit(&preview, &p).unwrap().success);
        let (tx, rx) = std::sync::mpsc::channel();
        let job = Batch {
            tx,
            stop: Default::default(),
            service: Default::default(),
            config: Config {
                root: std::env::var("PIL_MATLAB_ROOT").unwrap().into(),
                mingw: std::env::var("MW_MINGW64_LOC").unwrap_or_default().into(),
                ..Default::default()
            },
            out: dir.path().join("mex"),
        };
        let name = &p.algorithms[0].generated_name;
        let build = || {
            let r = job.build(&p, name, Mode::Build, &mut None);
            for e in rx.try_iter() {
                if let Event::MatlabLine(_, s) = e {
                    println!("{s}")
                }
            }
            println!("{r:?}");
            r
        };
        assert!(build().is_ok());
        assert!(build().unwrap().contains("已是最新"));
        let target = job.out.join(format!("{name}_sfun.mexw64"));
        let original = fs::read(&target).unwrap();
        fs::write(
            Path::new(&p.sfun_output)
                .join(name)
                .join(format!("{name}_sfun.c")),
            "#error PIL_intentional_failure",
        )
        .unwrap();
        assert!(build().unwrap_err().contains("过期"));
        assert_eq!(fs::read(&target).unwrap(), original);
        job.run(&p, &[1, 2, 3], None, Mode::Build);
        let results = rx
            .try_iter()
            .filter_map(|e| {
                if let Event::MatlabResult(n, r, ..) = e {
                    Some((n, r))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(results.len(), p.algorithms.len());
        assert!(
            results[0].1.is_err() && results[1..].iter().all(|(_, r)| r.is_ok()),
            "{results:?}"
        );
        job.build(&p, name, Mode::Clean, &mut None).unwrap();
        assert!(!target.exists());
    }
}
