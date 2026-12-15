use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Service(Arc<Mutex<Option<Bridge>>>);
struct Bridge {
    config: Config,
    child: Child,
    rx: mpsc::Receiver<String>,
    dir: tempfile::TempDir,
    preferred: String,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.child.stdin.take();
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) {
            if start.elapsed() > Duration::from_secs(8) {
                // Only the private Engine client. No process lookup by name or shared MATLAB PID.
                let _ = self.child.kill();
                let _ = self.child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}
impl Bridge {
    #[cfg(not(windows))]
    fn start(_: &Config) -> Result<Self, String> {
        Err("MATLAB Engine 仅支持 Windows x64".into())
    }
    #[cfg(windows)]
    fn start(c: &Config) -> Result<Self, String> {
        c.validate()?;
        let dir = tempfile::tempdir().map_err(err)?;
        let binary = include_bytes!(concat!(env!("OUT_DIR"), "/pil-engine.exe"));
        let exe = dir.path().join("pil-engine.exe");
        fs::write(&exe, binary).map_err(err)?;
        let mut paths = vec![
            c.root.join("extern/bin/win64"),
            c.root.join("bin/win64"),
            c.root.join("bin"),
        ];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let mut cmd = Command::new(&exe);
        cmd.arg(&c.root)
            .env("PATH", std::env::join_paths(paths).map_err(err)?)
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if !c.mingw.as_os_str().is_empty() {
            cmd.env("MW_MINGW64_LOC", &c.mingw);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("无法启动 MATLAB C++ Engine 客户端 · {e}"))?;
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            config: c.clone(),
            child,
            rx,
            dir,
            preferred: String::new(),
        })
    }
    fn call(
        &mut self,
        req: Value,
        stop: &AtomicBool,
        log: &impl Fn(String),
    ) -> Result<Value, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        let field = |key: &str| req[key].as_str().unwrap_or("");
        let fields = match field("op") {
            "connect" => vec![
                "connect",
                field("name"),
                if req["explicit"] == true { "1" } else { "0" },
                if req["desktop"] == true { "1" } else { "0" },
            ],
            "list" => vec!["list"],
            "build" => vec!["build", field("script")],
            "path" => vec!["path", field("path")],
            _ => return Err("未知的 Engine 命令".into()),
        };
        if fields.iter().any(|v| v.chars().any(char::is_control)) {
            return Err("Engine 参数包含控制字符".into());
        }
        writeln!(self.child.stdin.as_mut().unwrap(), "{}", fields.join("\t")).map_err(err)?;
        let began = Instant::now();
        let mut interrupted = None;
        loop {
            let stopped = stop.load(Ordering::Relaxed);
            if stopped || began.elapsed() >= Duration::from_secs(self.config.timeout.max(1)) {
                if interrupted.is_none() {
                    let _ = fs::write(self.dir.path().join("cancel"), "");
                    interrupted = Some(Instant::now());
                }
                if interrupted.unwrap().elapsed() > Duration::from_secs(4) {
                    return Err(if stopped {
                        "已取消"
                    } else {
                        "MATLAB 超时"
                    }
                    .into());
                }
            }
            let line = match self.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(s) => s,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => {
                    return Err("MATLAB Engine 连接中断，请检查 MATLAB 安装路径和 Engine 库".into());
                }
            };
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                log(line);
                continue;
            };
            if let Some(s) = v["log"].as_str() {
                log(s.to_string());
                continue;
            }
            if interrupted.is_some() {
                return Err(if stopped {
                    "已取消"
                } else {
                    "MATLAB 超时"
                }
                .into());
            }
            if let Some(e) = v["error"].as_str() {
                return Err(e.to_owned());
            }
            return v.get("ok").cloned().ok_or("Engine 返回值无效".into());
        }
    }
}
impl Service {
    pub fn request(
        &self,
        c: &Config,
        mut req: Value,
        stop: &AtomicBool,
        log: &impl Fn(String),
    ) -> Result<Value, String> {
        let mut slot = self.0.lock().map_err(err)?;
        if req["op"] == "disconnect" {
            *slot = None;
            return Ok(json!({}));
        }
        if slot.as_mut().is_some_and(|b| {
            b.config.root != c.root
                || b.config.desktop != c.desktop
                || b.config.mingw != c.mingw
                || !matches!(b.child.try_wait(), Ok(None))
        }) {
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(Bridge::start(c)?)
        }
        let b = slot.as_mut().unwrap();
        b.config = c.clone();
        if req["op"] == "connect" {
            req["desktop"] = json!(c.desktop);
            if req["name"].is_null() {
                req["name"] = json!(b.preferred)
            }
        }
        let result = b.call(req, stop, log);
        if let Ok(v) = &result
            && let Some(n) = v["name"].as_str()
        {
            b.preferred = n.into();
        }
        if b.dir.path().join("cancel").exists() || !matches!(b.child.try_wait(), Ok(None)) {
            *slot = None;
        }
        result
    }
}
