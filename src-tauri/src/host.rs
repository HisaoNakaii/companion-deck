use super::*;
use platform::{Adapter, Bridge};
use std::net::SocketAddr;
use tokio::{net::TcpListener, task::JoinSet};
const PROBE: &[u8] = b"LegionTouch discovery v1";
const TAG: &str = "LegionTouch host v1";
#[tauri::command]
pub async fn discover() -> Res<Vec<V>> {
    let s = UdpSocket::bind("0.0.0.0:0").await.map_err(err)?;
    s.set_broadcast(true).map_err(err)?;
    for target in ["255.255.255.255:7942", "127.0.0.1:7942"] {
        let _ = s.send_to(PROBE, target).await;
    }
    let mut result = vec![];
    let mut buf = [0; 512];
    let end = Instant::now() + Duration::from_millis(1200);
    while let Ok(Ok((n, peer))) = tokio::time::timeout_at(end, s.recv_from(&mut buf)).await {
        let Ok(v) = serde_json::from_slice::<V>(&buf[..n]) else {
            continue;
        };
        if v["tag"] != TAG
            || !v["name"].is_string()
            || !v["port"]
                .as_u64()
                .is_some_and(|v| (1024..=65535).contains(&v))
        {
            continue;
        }
        let entry =
            json!({"name":v["name"],"id":v["id"],"address":format!("{}:{}",peer.ip(),v["port"])});
        if !result.contains(&entry) {
            result.push(entry)
        }
        if result.len() >= 32 {
            break;
        }
    }
    Ok(result)
}
struct Auth {
    since: Instant,
    failed: HashMap<std::net::IpAddr, u32>,
    sessions: HashMap<String, Instant>,
    pending: HashMap<String, Instant>,
}
struct Host {
    app: App,
    info: V,
    auth: Mutex<Auth>,
    worker: Mutex<Adapter>,
    pointer: Mutex<()>,
    pad: Mutex<()>,
}
#[tauri::command]
pub async fn remove_firewall(app: State<'_, App>) -> Res<()> {
    let server = app.server.lock().await;
    if server.is_some() {
        return Err("Stop hosting first".into());
    }
    #[cfg(windows)]
    return firewall::configure(7449, true).await;
    #[cfg(not(windows))]
    Err("Firewall setup is only available on Windows".into())
}

#[tauri::command]
pub async fn host(
    app: State<'_, App>,
    start: bool,
    name: String,
    code: String,
    port: u16,
    manage_firewall: Option<bool>,
    aliases: HashMap<String, String>,
) -> Res<String> {
    let mut server = app.server.lock().await;
    if !start {
        if let Some(task) = server.take() {
            task.abort();
            let _ = task.await;
        }
        return Ok(String::new());
    }
    if server.is_some() {
        return Err("Host already running".into());
    }
    if port < 1024
        || name.trim().is_empty()
        || name.len() > 96
        || !(6..=24).contains(&code.len())
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(
            "Use a name, LAN port 1024–65535 and a 6–24 character code (letters, digits, - or _)"
                .into(),
        );
    }
    for path in aliases.values() {
        let p = std::path::Path::new(path);
        if !p.is_absolute()
            || !p.is_file()
            || cfg!(windows) && !path.to_lowercase().ends_with(".exe")
        {
            return Err("Use absolute paths to installed applications".into());
        }
    }
    // Configure access before listening so Windows does not prompt for unrestricted ports.
    #[cfg(windows)]
    if manage_firewall.unwrap_or(true) {
        firewall::configure(port, false).await?;
    }
    #[cfg(not(windows))]
    let _ = manage_firewall;
    let listener = TcpListener::bind(("0.0.0.0", port)).await
        .map_err(|e| format!("Cannot listen on TCP port {port}. {e}"))?;
    let udp = UdpSocket::bind("0.0.0.0:7942").await.ok();
    let mut c = app.cfg.lock().await;
    c.code = code;
    c.aliases = aliases
        .into_iter()
        .map(|(k, v)| (k.trim().to_lowercase(), v))
        .collect();
    app.save(&c)?;
    let reply = json!({"tag":TAG,"name":name,"id":c.id,"port":port}).to_string();
    let info = json!({"platform":if cfg!(windows){"Windows"}else{"Linux"},"host_id":c.id,"name":name,"pointer":cfg!(windows)||platform::x11(),"gamepad":true});
    let shared = Arc::new(Host {
        app: app.inner().clone(),
        info,
        auth: Mutex::new(Auth {
            since: Instant::now(),
            failed: HashMap::new(),
            sessions: HashMap::new(),
            pending: HashMap::new(),
        }),
        worker: Default::default(),
        pointer: Default::default(),
        pad: Default::default(),
    });
    let mut addr = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| matches!(i.ip(), std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()))
        .map(|i| format!("{}:{port}", i.ip()))
        .collect::<Vec<_>>()
        .join(" · ");
    if addr.is_empty() {
        addr = format!("127.0.0.1:{port}")
    }
    if udp.is_none() {
        addr += " · Discovery unavailable"
    }
    *server = Some(tokio::spawn(async move {
        let mut jobs = JoinSet::new();
        if let Some(s) = udp {
            jobs.spawn(async move {
                let mut buf = [0; 128];
                while let Ok((n, peer)) = s.recv_from(&mut buf).await {
                    if &buf[..n] == PROBE {
                        let _ = s.send_to(reply.as_bytes(), peer).await;
                    }
                }
            });
        }
        loop {
            tokio::select! {
            Some(_)=jobs.join_next(),if !jobs.is_empty()=>{},
            Ok((s,peer))=listener.accept()=>{if jobs.len()<15{let h=shared.clone();jobs.spawn(async move{let _=serve(h,s,peer).await;});}}
            }
        }
    }));
    Ok(addr)
}
impl Host {
    async fn authorized(&self, key: &str) -> bool {
        if key.len() != 48 {
            return false;
        }
        let hash = digest(key);
        if self.app.cfg.lock().await.keys.contains(&hash) {
            return true;
        }
        self.auth
            .lock()
            .await
            .sessions
            .get(&hash)
            .is_some_and(|t| *t > Instant::now())
    }
    async fn issue(&self, peer: SocketAddr, data: V) -> Result<V, (u16, String)> {
        let mut a = self.auth.lock().await;
        if a.since.elapsed().as_secs() >= 30 {
            a.failed.clear();
            a.since = Instant::now()
        }
        if a.failed.get(&peer.ip()).copied().unwrap_or(0) >= 5
            || a.failed.values().sum::<u32>() >= 32
        {
            return Err((429, "Too many attempts. Try again in 30 seconds".into()));
        }
        let c = self.app.cfg.lock().await;
        if data["code"].as_str() != Some(&c.code) {
            *a.failed.entry(peer.ip()).or_default() += 1;
            return Err((401, "Incorrect pairing code".into()));
        }
        a.failed.remove(&peer.ip());
        let key = token();
        let hash = digest(&key);
        let keep = data["remember"] == true;
        if keep {
            // Only the first successful state read commits a remembered credential.
            // A failed helper startup must not evict a working device.
            a.pending.retain(|_, t| *t > Instant::now());
            if a.pending.len() >= 32 {
                return Err((503, "Too many pending pairings. Wait two minutes.".into()));
            }
            a.pending
                .insert(hash, Instant::now() + Duration::from_secs(120));
        } else {
            a.sessions.retain(|_, t| *t > Instant::now());
            if a.sessions.len() >= 32 {
                return Err((503, "Too many sessions".into()));
            }
            a.sessions
                .insert(hash, Instant::now() + Duration::from_secs(86400));
        }
        let mut info = self.info.clone();
        info["token"] = json!(key);
        info["remembered"] = json!(keep);
        Ok(info)
    }
    async fn confirm(&self, hash: String) -> Result<(), (u16, String)> {
        let mut a = self.auth.lock().await;
        let mut c = self.app.cfg.lock().await;
        if c.keys.contains(&hash) {
            return Ok(());
        }
        if !a.pending.remove(&hash).is_some_and(|t| t > Instant::now()) {
            return Err((401, "Pairing expired. Please pair again".into()));
        }
        let old = c.keys.clone();
        c.keys.push(hash);
        if c.keys.len() > 32 {
            c.keys.remove(0);
        }
        if self.app.save(&c).is_err() {
            c.keys = old;
            return Err((
                500,
                "Windows host could not save the paired device. Check app data permissions.".into(),
            ));
        }
        Ok(())
    }
    async fn http(&self, peer: SocketAddr, r: Request) -> Result<V, (u16, String)> {
        if r.method == "POST" && r.path == "/api/pair" {
            return self.issue(peer, r.data).await;
        }
        let pending = if r.method == "GET" && r.path == "/api/state" && r.key.len() == 48 {
            let hash = digest(&r.key);
            self.auth
                .lock()
                .await
                .pending
                .get(&hash)
                .is_some_and(|t| *t > Instant::now())
                .then_some(hash)
        } else {
            None
        };
        if pending.is_none() && !self.authorized(&r.key).await {
            return Err((401, "Please pair again".into()));
        }
        let action = match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/api/state") => json!({"type":"state"}),
            ("POST", "/api/action") => platform::validate(&r.data).map_err(|e| (400, e))?,
            _ => return Err((404, "Unknown request".into())),
        };
        let mut worker = timeout(Duration::from_secs(2), self.worker.lock())
            .await
            .map_err(|_| (503, "Host busy".to_owned()))?;
        let mut result = match worker.execute(&self.app, action).await {
            Ok(v) => v,
            Err(e) if r.path == "/api/state" => {
                if let Some(hash) = pending {
                    self.auth.lock().await.pending.remove(&hash);
                }
                return Err((503, format!("Authenticated, but host status failed. {e}")));
            }
            Err(e) => return Err((400, e)),
        };
        if let Some(hash) = pending {
            self.confirm(hash).await?;
        }
        if r.path == "/api/state" {
            if let Some(obj) = result.as_object_mut() {
                obj.extend(self.info.as_object().unwrap().clone())
            }
        }
        Ok(result)
    }
}
struct Request {
    method: String,
    path: String,
    key: String,
    data: V,
}
async fn request(s: &mut BufReader<TcpStream>, prefix: [u8; 4]) -> Res<Request> {
    let mut buf = prefix.to_vec();
    while !buf.ends_with(b"\r\n\r\n") {
        if buf.len() >= 8192 {
            return Err("Header too large".into());
        }
        buf.push(s.read_u8().await.map_err(err)?)
    }
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    if !req.parse(&buf).map_err(err)?.is_complete() || req.version != Some(1) {
        return Err("Invalid HTTP request".into());
    }
    let mut map = HashMap::new();
    for h in req.headers.iter() {
        if map
            .insert(
                h.name.to_lowercase(),
                std::str::from_utf8(h.value).map_err(err)?,
            )
            .is_some()
        {
            return Err("Duplicate header".into());
        }
    }
    let len = map
        .get("content-length")
        .unwrap_or(&"0")
        .parse::<usize>()
        .map_err(err)?;
    if len > 2048
        || map.contains_key("transfer-encoding")
        || req.method == Some("POST")
            && map.get("content-type").and_then(|s| s.split(';').next()) != Some("application/json")
    {
        return Err("Invalid request body".into());
    }
    let mut body = vec![0; len];
    s.read_exact(&mut body).await.map_err(err)?;
    Ok(Request {
        method: req.method.unwrap_or_default().into(),
        path: req.path.unwrap_or_default().into(),
        key: map
            .get("authorization")
            .and_then(|s| s.strip_prefix("Bearer "))
            .unwrap_or_default()
            .into(),
        data: if len > 0 {
            serde_json::from_slice(&body).map_err(err)?
        } else {
            V::Null
        },
    })
}
async fn serve(h: Arc<Host>, s: TcpStream, peer: SocketAddr) -> Res<()> {
    s.set_nodelay(true).map_err(err)?;
    let mut s = BufReader::new(s);
    let end = Instant::now() + Duration::from_secs(5);
    let mut prefix = [0; 4];
    tokio::time::timeout_at(end, s.read_exact(&mut prefix))
        .await
        .map_err(err)?
        .map_err(err)?;
    if &prefix == b"LTP " || &prefix == b"LTG " {
        let mut line = [0; 49];
        tokio::time::timeout_at(end, s.read_exact(&mut line))
            .await
            .map_err(err)?
            .map_err(err)?;
        if line[48] != 10
            || !h
                .authorized(std::str::from_utf8(&line[..48]).map_err(err)?)
                .await
        {
            return Err("Unauthorized".into());
        }
        if &prefix == b"LTP " {
            return pointer(&h, s).await;
        }
        return gamepad(&h, s).await;
    }
    let result = match tokio::time::timeout_at(end, request(&mut s, prefix))
        .await
        .map_err(err)?
    {
        Ok(r) => h.http(peer, r).await,
        Err(e) => Err((400, e)),
    };
    let (code, v) = match result {
        Ok(v) => (200, json!({"result":v})),
        Err((n, e)) => (n, json!({"error":e})),
    };
    let body = v.to_string();
    let phrase = if code == 200 { "OK" } else { "Error" };
    s.get_mut().write_all(format!("HTTP/1.1 {code} {phrase}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.map_err(err)
}
#[cfg(not(windows))]
struct Mouse {
    app: App,
    adapter: Adapter,
    held: bool,
}
#[cfg(not(windows))]
impl Drop for Mouse {
    fn drop(&mut self) {
        if self.held {
            let mut adapter = std::mem::take(&mut self.adapter);
            let app = self.app.clone();
            tokio::spawn(async move {
                let _ = adapter
                    .execute(&app, json!({"type":"mouse","events":[[0,0,0,0]]}))
                    .await;
            });
        }
    }
}
async fn pointer(h: &Host, mut s: BufReader<TcpStream>) -> Res<()> {
    let _guard = h.pointer.try_lock().map_err(err)?;
    s.get_mut().write_all(b"OK\n").await.map_err(err)?;
    #[cfg(windows)]
    let mut mouse = crate::windows_pointer::Pointer::default();
    #[cfg(not(windows))]
    let mut mouse = Mouse {
        app: h.app.clone(),
        adapter: Adapter::default(),
        held: false,
    };
    loop {
        let mut line = String::new();
        timeout(
            Duration::from_secs(3),
            (&mut s).take(101).read_line(&mut line),
        )
        .await
        .map_err(err)?
        .map_err(err)?;
        if !line.ends_with('\n') {
            return Err("Pointer closed".into());
        }
        let [x, y, w, m]: [i32; 4] = serde_json::from_str(&line).map_err(err)?;
        if !(0..=31).contains(&m) {
            return Err("Invalid button mask".into());
        }
        let (x, y, w) = (x.clamp(-1000, 1000), y.clamp(-1000, 1000), w.clamp(-12, 12));
        #[cfg(windows)]
        mouse.send(x, y, w, m)?;
        #[cfg(not(windows))]
        {
            mouse.held |= m != 0;
            mouse
                .adapter
                .execute(&h.app, json!({"type":"mouse","events":[[x,y,w,m]]}))
                .await?;
            mouse.held = m != 0;
        }
    }
}
async fn gamepad(h: &Host, mut s: BufReader<TcpStream>) -> Res<()> {
    let Ok(_guard) = h.pad.try_lock() else {
        return s
            .get_mut()
            .write_all(b"ERR Controller in use\n")
            .await
            .map_err(err);
    };
    let script = if cfg!(windows) {
        "windows/gamepad/gamepad-worker.ps1"
    } else {
        "linux/gamepad/gamepad-worker.py"
    };
    let (mut b, ready) = match async {
        let mut b = Bridge::spawn(&h.app.resources, script)?;
        let ready = b.read().await?;
        Ok::<_, String>((b, ready))
    }
    .await
    {
        Ok(pair) => pair,
        Err(e) => {
            return s
                .get_mut()
                .write_all(format!("ERR {e}\n").as_bytes())
                .await
                .map_err(err)
        }
    };
    s.get_mut().write_all(ready.as_bytes()).await.map_err(err)?;
    if ready.trim() != "OK" {
        return Ok(());
    }
    let mut report = [0; 12];
    while let Ok(Ok(_)) = timeout(Duration::from_millis(950), s.read_exact(&mut report)).await {
        b.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&report)
            .await
            .map_err(err)?;
    }
    drop(b.child.stdin.take());
    let _ = timeout(Duration::from_secs(1), b.child.wait()).await;
    Ok(())
}

#[cfg(test)]
mod tests;
