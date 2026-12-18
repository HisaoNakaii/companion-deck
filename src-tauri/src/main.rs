#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};
use tauri::{Manager, State};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpStream, UdpSocket},
    sync::Mutex,
    time::{timeout, Instant},
};
#[cfg(windows)]
mod firewall;
mod host;
#[cfg(target_os = "linux")]
mod native_pads;
#[cfg(target_os = "linux")]
static CLIENT_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
mod platform;
#[cfg(windows)]
mod windows_pointer;

type Res<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
#[derive(Serialize, Deserialize)]
struct Config {
    code: String,
    id: String,
    aliases: HashMap<String, String>,
    keys: Vec<String>,
    profiles: HashMap<String, String>,
    last: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            code: token()[..8].into(),
            id: token()[..24].into(),
            aliases: HashMap::new(),
            keys: vec![],
            profiles: HashMap::new(),
            last: String::new(),
        }
    }
}
#[derive(Clone, Default)]
struct Session {
    address: String,
    key: String,
}
struct Core {
    path: PathBuf,
    resources: PathBuf,
    cfg: Mutex<Config>,
    session: Mutex<Session>,
    server: Mutex<Option<tokio::task::JoinHandle<()>>>,
    pad: Mutex<Option<TcpStream>>,
    mouse: Mutex<Option<TcpStream>>,
    bt: Mutex<Option<platform::Bridge>>,
    bt_info: Arc<Mutex<V>>,
}
type App = Arc<Core>;
impl Core {
    fn save(&self, c: &Config) -> Res<()> {
        let tmp = self.path.with_extension("tmp");
        let mut opts = std::fs::OpenOptions::new();
        opts.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp).map_err(err)?;
        serde_json::to_writer(&mut file, c).map_err(err)?;
        file.sync_all().map_err(err)?;
        drop(file);
        std::fs::rename(tmp, &self.path).map_err(err)
    }
    async fn clear(&self) {
        *self.mouse.lock().await = None;
        *self.pad.lock().await = None;
        *self.session.lock().await = Session::default()
    }
}
#[tauri::command]
async fn config(app: State<'_, App>, client: bool) -> Res<V> {
    let c = app.cfg.lock().await;
    #[cfg(target_os = "linux")]
    CLIENT_ACTIVE.store(client, std::sync::atomic::Ordering::Relaxed);
    if client {
        if let Some(key) = c.profiles.get(&c.last) {
            *app.session.lock().await = Session {
                address: c.last.clone(),
                key: key.clone(),
            };
        }
    }
    Ok(json!({"code":c.code,"aliases":c.aliases,"last":c.last,"linux":cfg!(target_os="linux"),"windows":cfg!(windows)}))
}
#[tauri::command]
async fn forget(app: State<'_, App>) -> Res<()> {
    let guard = app.server.lock().await;
    if guard.is_some() {
        return Err("Stop hosting first".into());
    }
    let mut c = app.cfg.lock().await;
    c.keys.clear();
    app.save(&c)
}
async fn stop_inputs(app: &App) {
    app.clear().await;
    if let Some(mut b) = app.bt.lock().await.take() {
        let _ = b.write(&json!({"type":"stop"})).await;
        let _ = timeout(Duration::from_secs(3), b.child.wait()).await;
    }
}
#[tauri::command]
async fn prepare_exit(app: State<'_, App>) -> Res<()> {
    #[cfg(target_os = "linux")]
    CLIENT_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
    // Keep the remembered connection for the next launch.
    if let Some(task) = app.server.lock().await.take() {
        task.abort();
        let _ = task.await;
    }
    stop_inputs(&app).await;
    Ok(())
}
#[tauri::command]
async fn disconnect(app: State<'_, App>) -> Res<()> {
    stop_inputs(&app).await;
    let mut c = app.cfg.lock().await;
    c.last.clear();
    app.save(&c)
}
fn normalize(raw: &str) -> Res<String> {
    let s = raw
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/');
    let (host, port) = s.split_once(':').unwrap_or((s, "7943"));
    if host.is_empty()
        || host.len() > 253
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        || port.parse::<u16>().unwrap_or(0) < 1024
    {
        return Err("Enter a host name or IPv4 address and LAN port".into());
    }
    Ok(format!("{host}:{port}"))
}
impl Session {
    async fn request(&self, path: &str, body: Option<V>) -> Res<V> {
        if self.address.is_empty() {
            return Err("Please pair again".into());
        }
        timeout(Duration::from_secs(7),async{
let mut s=TcpStream::connect(&self.address).await.map_err(err)?;
let method=if body.is_some(){"POST"}else{"GET"};
let body=body.map(|v|v.to_string()).unwrap_or_default();
let auth=if self.key.is_empty(){String::new()}else{format!("Authorization: Bearer {}\r\n",self.key)};
let wire=format!("{method} /api/{path} HTTP/1.1\r\nHost: {}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",self.address,body.len());
s.write_all(wire.as_bytes()).await.map_err(err)?;
let mut data=Vec::new();s.take(16384).read_to_end(&mut data).await.map_err(err)?;
let mut headers=[httparse::EMPTY_HEADER;32];let mut r=httparse::Response::new(&mut headers);
let httparse::Status::Complete(i)=r.parse(&data).map_err(err)? else{return Err("Incomplete host response".into())};
let reply:V=serde_json::from_slice(&data[i..]).map_err(err)?;
if r.code==Some(401)&&path!="pair"{return Err("Access expired. Please pair again".into())}
if r.code!=Some(200){return Err(reply["error"].as_str().unwrap_or("Host refused the command").into())}
Ok(reply["result"].clone())
}).await.map_err(|_|"Host timed out")?
    }
    async fn stream(&self, kind: &str) -> Res<TcpStream> {
        timeout(Duration::from_secs(10), async {
            let mut s = TcpStream::connect(&self.address).await.map_err(err)?;
            s.set_nodelay(true).map_err(err)?;
            s.write_all(format!("{kind} {}\n", self.key).as_bytes())
                .await
                .map_err(err)?;
            let mut line = String::new();
            BufReader::new((&mut s).take(512))
                .read_line(&mut line)
                .await
                .map_err(err)?;
            if line.trim() != "OK" {
                return Err(if line.is_empty() {
                    "Host closed the input stream".into()
                } else {
                    line.trim().into()
                });
            }
            Ok(s)
        })
        .await
        .map_err(|_| "Input connection timed out")?
    }
}
#[tauri::command]
async fn connect(app: State<'_, App>, address: String, code: String, remember: bool) -> Res<V> {
    let mut s = Session {
        address: normalize(&address)?,
        key: String::new(),
    };
    let save = if code.is_empty() {
        s.key = app
            .cfg
            .lock()
            .await
            .profiles
            .get(&s.address)
            .cloned()
            .ok_or("Enter the pairing code")?;
        true
    } else {
        let result = s
            .request("pair", Some(json!({"code":code,"remember":remember})))
            .await?;
        s.key = result["token"]
            .as_str()
            .filter(|s| s.len() == 48 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("Invalid session")?
            .into();
        result["remembered"] == true
    };
    let data = s.request("state", None).await?;
    app.clear().await;
    let mut c = app.cfg.lock().await;
    c.profiles.remove(&s.address);
    c.last.clear();
    if save {
        c.last = s.address.clone();
        c.profiles.insert(s.address.clone(), s.key.clone());
    }
    app.save(&c)?;
    *app.session.lock().await = s;
    Ok(data)
}
#[tauri::command]
async fn status(app: State<'_, App>) -> Res<V> {
    let s = app.session.lock().await.clone();
    let result = s.request("state", None).await;
    if result.as_ref().is_err_and(|e| e.contains("pair again")) {
        let mut c = app.cfg.lock().await;
        c.profiles.remove(&s.address);
        c.last.clear();
        app.save(&c)?;
    }
    result
}
#[tauri::command]
async fn action(app: State<'_, App>, data: V) -> Res<V> {
    if let Some(bt) = app.bt.lock().await.as_mut() {
        if data["type"] == "launch" || !data["app"].as_str().unwrap_or("").is_empty() {
            return Err("Application targeting requires LAN mode".into());
        }
        bt.write(&data).await?;
        return Ok(V::Null);
    }
    let s = app.session.lock().await.clone();
    s.request("action", Some(data)).await
}
async fn stream_write(
    app: &App,
    slot: &Mutex<Option<TcpStream>>,
    kind: &str,
    data: &[u8],
) -> Res<()> {
    let mut guard = slot.lock().await;
    if data.is_empty() {
        *guard = None;
        return Ok(());
    }
    if let Some(s) = guard.as_ref() {
        let mut b = [0];
        if !matches!(s.try_read(&mut b), Err(e) if e.kind()==std::io::ErrorKind::WouldBlock) {
            *guard = None
        }
    }
    if guard.is_none() {
        let session = app.session.lock().await.clone();
        *guard = Some(session.stream(kind).await?)
    }
    if !matches!(
        timeout(
            Duration::from_millis(500),
            guard.as_mut().unwrap().write_all(data)
        )
        .await,
        Ok(Ok(()))
    ) {
        *guard = None;
        return Err("Input connection lost".into());
    }
    Ok(())
}
#[tauri::command]
async fn pointer(app: State<'_, App>, frames: Vec<[i32; 4]>) -> Res<()> {
    let mut wire = String::new();
    let mut bt = app.bt.lock().await;
    for [x, y, w, m] in frames {
        if let Some(b) = bt.as_mut() {
            b.write(&json!({"type":"pointer","dx":x,"dy":y,"wheel":w,"mask":m}))
                .await?
        } else {
            // Preserve long, high-gain swipes within the legacy frame limits.
            let (x, y, w) = (
                x.clamp(-32000, 32000),
                y.clamp(-32000, 32000),
                w.clamp(-120, 120),
            );
            let count = ((x.abs().max(y.abs()) + 999) / 1000)
                .max((w.abs() + 11) / 12)
                .max(1);
            for step in 1..=count {
                let delta = |n: i32| n * step / count - n * (step - 1) / count;
                wire += &format!("[{},{},{},{m}]\n", delta(x), delta(y), delta(w));
            }
        }
    }
    drop(bt);
    if wire.is_empty() {
        return Ok(());
    }
    stream_write(&app, &app.mouse, "LTP", wire.as_bytes()).await
}
#[tauri::command]
async fn report(app: State<'_, App>, report: Vec<u8>) -> Res<()> {
    if !matches!(report.len(), 0 | 12) {
        return Err("Invalid report".into());
    }
    stream_write(&app, &app.pad, "LTG", &report).await
}
#[tauri::command]
async fn bluetooth(app: State<'_, App>, peer: Option<String>) -> Res<V> {
    if !cfg!(target_os = "linux") {
        return Err("Linux required".into());
    }
    let mut bt = app.bt.lock().await;
    if let Some(peer) = peer {
        if peer.is_empty() && bt.is_none() {
            let mut pipe = platform::Bridge::spawn(&app.resources, "linux/bluetooth_hid.py")?;
            let mut lines = pipe.reader.take().unwrap().lines();
            let info = app.bt_info.clone();
            *info.lock().await = json!({"state":"starting","text":"Starting Bluetooth…"});
            tokio::spawn(async move {
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Ok(v) = serde_json::from_str(&line) {
                        *info.lock().await = v
                    }
                }
                let mut lock = info.lock().await;
                if lock["state"] != "error" {
                    *lock = json!({"state":"idle","text":"Bluetooth stopped"})
                }
            });
            *bt = Some(pipe)
        } else if let Some(b) = bt.as_mut() {
            b.write(&json!({"type":"confirm","peer":peer})).await?
        }
    }
    Ok(app.bt_info.lock().await.clone())
}
#[cfg(target_os = "linux")]
fn monitor_pads(app: tauri::AppHandle, library: PathBuf) {
    use native_pads::{Reader, Snapshot};
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::Emitter;
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let focus = Arc::new(AtomicBool::new(window.is_focused().unwrap_or(true)));
    let flag = focus.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(value) = event {
            flag.store(*value, Ordering::Relaxed)
        }
    });
    std::thread::spawn(move || {
        let mut reader = None;
        let mut last = Snapshot::default();
        let mut sent = Instant::now();
        loop {
            let Some(window) = app.get_webview_window("main") else {
                break;
            };
            if !CLIENT_ACTIVE.load(Ordering::Relaxed) {
                reader = None;
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let focused = focus.load(Ordering::Relaxed);
            let snapshot = match reader.get_or_insert_with(|| Reader::new(&library)) {
                Ok(r) => r.read(),
                Err(message) => Snapshot {
                    message: message.clone(),
                    pads: vec![],
                },
            };
            let idle = snapshot.pads.is_empty() || !focused;
            if (focused && last != snapshot) || sent.elapsed() >= Duration::from_millis(400) {
                let _ = window.emit("native-pads", &snapshot);
                sent = Instant::now();
                last = snapshot;
            }
            std::thread::sleep(Duration::from_millis(if idle { 80 } else { 8 }));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .setup(|a| {
            let dir = a.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("devices.json");
            let cfg = if path.exists() {
                serde_json::from_slice(&std::fs::read(&path)?)?
            } else {
                Config::default()
            };
            let resources = a.path().resource_dir()?.join("platform");
            // Portable Linux archives keep the helpers next to the ELF.
            #[cfg(target_os = "linux")]
            let resources = if resources.join("linux/gamepad/gamepad-worker.py").is_file() {
                resources
            } else {
                std::env::current_exe()?.with_file_name("platform")
            };
            #[cfg(target_os = "linux")]
            monitor_pads(a.handle().clone(), resources.join("linux/libSDL3.so.0"));
            a.manage(Arc::new(Core {
                path,
                resources,
                cfg: Mutex::new(cfg),
                session: Default::default(),
                server: Default::default(),
                pad: Default::default(),
                mouse: Default::default(),
                bt: Default::default(),
                bt_info: Default::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config,
            connect,
            disconnect,
            prepare_exit,
            status,
            action,
            pointer,
            report,
            host::host,
            host::remove_firewall,
            host::discover,
            forget,
            bluetooth
        ])
        .run(tauri::generate_context!())
        .expect("Unable to open Companion Deck")
}
