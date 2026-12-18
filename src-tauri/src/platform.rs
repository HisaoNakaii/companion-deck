use super::*;
use std::{path::Path, process::Stdio};
use tokio::process::{Child, ChildStdout, Command};
// Tauri resource_dir can be a verbatim Windows path. Windows PowerShell
// cannot resolve Join-Path on that provider, including the gamepad worker.
fn helper_path(root: &Path, file: &str) -> Res<PathBuf> {
    let path = root.join(file);
    #[cfg(windows)]
    let path = {
        let normal = dunce::simplified(&path);
        if normal.as_os_str().to_string_lossy().starts_with(r"\\?\") {
            return Err("PowerShell needs a shorter local folder. Extract the Windows ZIP to a short path and restart the host.".into());
        }
        normal.to_path_buf()
    };
    if !path.is_file() {
        return Err(format!(
            "Missing platform/{file}. Extract the entire host ZIP and restart the host."
        ));
    }
    Ok(path)
}

pub struct Bridge {
    diagnostic: Arc<std::sync::Mutex<Vec<u8>>>,
    pub child: Child,
    pub reader: Option<BufReader<ChildStdout>>,
}
impl Bridge {
    pub fn spawn(root: &Path, file: &str) -> Res<Self> {
        let path = helper_path(root, file)?;
        let mut cmd = if file.ends_with(".py") {
            let mut c = Command::new("/usr/bin/python3");
            c.arg("-u");
            c
        } else {
            let shell = PathBuf::from(
                std::env::var_os("SystemRoot").ok_or("Windows system folder unavailable")?,
            )
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let mut c = Command::new(shell);
            #[cfg(windows)]
            c.creation_flags(0x08000000);
            c.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ]);
            c
        };
        let mut child = cmd
            .arg(path)
            .stderr(Stdio::piped())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("Could not start {file}: {e}"))?;
        // Drain the pipe continuously, retaining only a bounded diagnostic.
        let diagnostic = Arc::new(std::sync::Mutex::new(Vec::new()));
        if let Some(mut pipe) = child.stderr.take() {
            let copy = diagnostic.clone();
            tokio::spawn(async move {
                let mut buf = [0; 1024];
                while let Ok(n) = pipe.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    let mut bytes = copy.lock().unwrap();
                    let remaining = 4096 - bytes.len();
                    bytes.extend_from_slice(&buf[..n.min(remaining)]);
                }
            });
        }
        let reader = child.stdout.take().map(BufReader::new);
        Ok(Self {
            child,
            reader,
            diagnostic,
        })
    }
    fn failure(&self, reason: &str) -> String {
        // Never send raw stderr (paths and local user information) to a remote client.
        let bytes = self.diagnostic.lock().unwrap();
        let text = String::from_utf8_lossy(&bytes);
        let hint = if text.contains("Join-Path") {
            "Extract the host to a short local path."
        } else if text.contains("Add-Type") || text.contains("WindowsInput.cs") {
            "Check WindowsInput.cs and Windows PowerShell on the PC."
        } else if text.contains("PSSecurityException") {
            "Windows policy blocked the host helper."
        } else {
            "Check the host platform folder and restart hosting."
        };
        format!("Host helper {reason}. {hint}")
    }
    pub async fn write(&mut self, data: &V) -> Res<()> {
        self.child
            .stdin
            .as_mut()
            .ok_or("Helper closed")?
            .write_all(format!("{data}\n").as_bytes())
            .await
            .map_err(err)
    }
    pub async fn read(&mut self) -> Res<String> {
        let mut line = String::new();
        timeout(
            Duration::from_secs(8),
            self.reader
                .as_mut()
                .ok_or("Helper closed")?
                .read_line(&mut line),
        )
        .await
        .map_err(|_| "Helper timed out")?
        .map_err(err)?;
        if line.is_empty() {
            return Err(self.failure("exited before sending a response"));
        }
        Ok(line)
    }
}
#[derive(Default)]
pub struct Adapter {
    bridge: Option<Bridge>,
    mask: i32,
}
fn shortcut(v: &V) -> bool {
    v.as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.len() <= 64 && !s.contains(['\n', '\r']))
}
// Only accept the public action vocabulary. Rebuild the payload to exclude helper-only fields.
pub fn validate(data: &V) -> Res<V> {
    let app = data
        .get("app")
        .map_or(Some(""), V::as_str)
        .filter(|s| s.len() <= 40)
        .ok_or("Invalid alias")?
        .trim();
    let ty = data["type"].as_str().unwrap_or("");
    Ok(match ty {
        "key" if shortcut(&data["keys"]) => json!({"type":ty,"app":app,"keys":data["keys"]}),
        "macro"
            if data["steps"]
                .as_array()
                .is_some_and(|v| (1..=12).contains(&v.len()) && v.iter().all(shortcut)) =>
        {
            json!({"type":ty,"app":app,"steps":data["steps"]})
        }
        "launch" if !app.is_empty() => json!({"type":ty,"app":app}),
        "volume" | "brightness" if data["value"].as_u64().is_some_and(|v| v <= 100) => {
            json!({"type":ty,"value":data["value"]})
        }
        "mute" => json!({"type":ty}),
        "media"
            if matches!(
                data["command"].as_str(),
                Some("Previous track" | "Play / pause" | "Next track")
            ) =>
        {
            json!({"type":ty,"command":data["command"]})
        }
        _ => return Err("Invalid or unsupported command".into()),
    })
}
impl Adapter {
    pub async fn execute(&mut self, app: &App, mut data: V) -> Res<V> {
        let alias = data["app"].as_str().unwrap_or("").to_lowercase();
        if !alias.is_empty() {
            let path = app
                .cfg
                .lock()
                .await
                .aliases
                .get(&alias)
                .cloned()
                .or_else(|| {
                    if cfg!(windows) {
                        let exe = match alias.as_str() {
                            "calculator" => "calc.exe",
                            "text editor" | "notepad" => "notepad.exe",
                            _ => return None,
                        };
                        Some(format!(
                            r"{}\System32\{exe}",
                            std::env::var("SystemRoot").ok()?
                        ))
                    } else {
                        None
                    }
                });
            if data["type"] == "launch" {
                if let Some(exe) = path {
                    Command::new(exe).spawn().map_err(err)?;
                } else if !cfg!(windows) && alias == "text editor" {
                    let old = app.path.with_file_name("Legion Touch Notes.txt");
                    let f = if old.is_file() {
                        old
                    } else {
                        app.path.with_file_name("Companion Deck Notes.txt")
                    };
                    std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&f)
                        .map_err(err)?;
                    Command::new("xdg-open").arg(f).spawn().map_err(err)?;
                } else {
                    return Err("Unknown application alias".into());
                }
                return Ok(V::Null);
            }
            if !cfg!(windows) {
                return Err("App targeting requires Windows".into());
            }
            data["context"] = json!(path.ok_or("Unknown application alias")?);
        }
        if !cfg!(windows) {
            return self.linux(&data).await;
        }
        if self.bridge.is_none() {
            self.bridge = Some(Bridge::spawn(&app.resources, "windows/windows-worker.ps1")?)
        }
        let mut b = self.bridge.take().unwrap();
        b.write(&json!({"id":1,"action":data})).await?;
        let line = b.read().await?;
        let result: V = serde_json::from_str(line.trim_start_matches('\u{feff}'))
            .map_err(|_| b.failure("returned invalid output"))?;
        if result["id"] != 1 || !result["ok"].is_boolean() {
            return Err(b.failure("returned an unexpected reply"));
        }
        self.bridge = Some(b);
        if result["ok"] == true {
            Ok(result["result"].clone())
        } else {
            Err(result["error"]
                .as_str()
                .unwrap_or("Windows action failed")
                .into())
        }
    }
    async fn linux(&mut self, d: &V) -> Res<V> {
        let sink = "@DEFAULT_AUDIO_SINK@";
        let ty = d["type"].as_str().unwrap_or("");
        if matches!(ty, "state" | "volume" | "mute") {
            if ty != "state" {
                let args = if ty == "mute" {
                    ["set-mute", sink, "toggle"].map(str::to_owned)
                } else {
                    ["set-volume".into(), sink.into(), format!("{}%", d["value"])]
                };
                if !Command::new("wpctl")
                    .args(args)
                    .status()
                    .await
                    .map_err(err)?
                    .success()
                {
                    return Err("PipeWire control failed".into());
                }
            }
            let audio=Command::new("wpctl").args(["get-volume",sink]).output().await.ok().and_then(|r|{
let text=String::from_utf8_lossy(&r.stdout);
Some(json!({"volume":(text.split_whitespace().nth(1)?.parse::<f32>().ok()?*100.).round(),"muted":text.contains("MUTED")}))}).unwrap_or_default();
            return Ok(if ty == "state" {
                json!({"audio":audio,"brightness":null})
            } else {
                audio
            });
        }
        if !x11() {
            return Err("Input requires X11 and xdotool".into());
        }
        let mut cmd = Command::new("xdotool");
        match ty {
            "mouse" => {
                let p = &d["events"][0];
                let n = |i: usize| p[i].as_i64().unwrap_or_default() as i32;
                for (i, b) in [1, 2, 3, 8, 9].iter().enumerate() {
                    let bit = 1 << i;
                    if (self.mask ^ n(3)) & bit != 0 {
                        cmd.arg(if n(3) & bit == 0 {
                            "mouseup"
                        } else {
                            "mousedown"
                        })
                        .arg(b.to_string());
                    }
                }
                if n(0) != 0 || n(1) != 0 {
                    cmd.args(["mousemove_relative", "--"])
                        .arg(n(0).to_string())
                        .arg(n(1).to_string());
                }
                if n(2) != 0 {
                    cmd.args(["click", "--repeat"])
                        .arg(n(2).abs().to_string())
                        .arg(if n(2) > 0 { "5" } else { "4" });
                }
                if self.mask == n(3) && n(0) == 0 && n(1) == 0 && n(2) == 0 {
                    return Ok(V::Null);
                }
                self.mask = n(3);
            }
            "key" | "macro" => {
                cmd.args(["key", "--clearmodifiers", "--delay", "110"]);
                for step in d["steps"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| std::slice::from_ref(&d["keys"]))
                {
                    let keys = step
                        .as_str()
                        .unwrap_or("")
                        .split('+')
                        .map(|k| match k.trim() {
                            "Ctrl" => "ctrl",
                            "Alt" => "alt",
                            "Shift" => "shift",
                            "Win" | "Meta" => "super",
                            "Space" => "space",
                            "Enter" => "Return",
                            "Esc" => "Escape",
                            "Backspace" => "BackSpace",
                            "Caps Lock" => "Caps_Lock",
                            "-" => "minus",
                            "=" => "equal",
                            "[" => "bracketleft",
                            "]" => "bracketright",
                            "\\" => "backslash",
                            ";" => "semicolon",
                            "'" => "apostrophe",
                            "," => "comma",
                            "." => "period",
                            "/" => "slash",
                            "`" => "grave",
                            k => k,
                        })
                        .collect::<Vec<_>>()
                        .join("+");
                    if !keys
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+_".contains(&b))
                    {
                        return Err("Invalid key".into());
                    }
                    cmd.arg(keys);
                }
            }
            _ => return Err("Unsupported on Linux".into()),
        }
        if cmd.status().await.map_err(err)?.success() {
            Ok(V::Null)
        } else {
            Err("xdotool failed".into())
        }
    }
}
pub fn x11() -> bool {
    match std::env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("x11") => true,
        Err(_) | Ok("") => {
            std::env::var_os("DISPLAY").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_none()
        }
        _ => false,
    }
}

#[cfg(all(test, windows))]
#[test]
fn both_helpers_use_powershell_compatible_paths() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("platform")
        .canonicalize()
        .unwrap();
    assert!(root.to_string_lossy().starts_with(r"\\?\"));
    for file in [
        "windows/windows-worker.ps1",
        "windows/gamepad/gamepad-worker.ps1",
    ] {
        let path = helper_path(&root, file).unwrap();
        assert!(!path.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(path.canonicalize().unwrap(), root.join(file));
    }
}
