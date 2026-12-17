use super::*;
#[test]
fn public_actions() {
    assert!(platform::validate(&json!({"type":"mouse"})).is_err());
    assert!(platform::validate(&json!({"type":"volume","value":101})).is_err());
    assert!(platform::validate(&json!({"type":"launch","app":"","executable":"file"})).is_err());
    assert!(
        platform::validate(&json!({"type":"key","keys":"a","context":"ignored"}))
            .unwrap()
            .get("context")
            .is_none()
    );
    assert!(platform::validate(&json!({"type":"macro","steps":vec!["Ctrl+C";13]})).is_err());
    assert!(platform::validate(&json!({"type":"macro","steps":["Ctrl+C","Ctrl+V"]})).is_ok());
}
#[test]
fn address() {
    assert_eq!(normalize("http://test:7943/").unwrap(), "test:7943");
    assert_eq!(normalize("127.0.0.1").unwrap(), "127.0.0.1:7943");
    for bad in [
        "localhost:0",
        "https://test",
        "a:1",
        "foo\r\nHost: xyz",
        "x/y",
    ] {
        assert!(normalize(bad).is_err())
    }
}
fn test_host() -> Arc<Host> {
    let app = Arc::new(Core {
        path: std::env::temp_dir().join(format!("lt-test-{}.json", token())),
        resources: std::env::var_os("LT_TEST_PLATFORM")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("platform"))
            .canonicalize()
            .unwrap(),
        cfg: Default::default(),
        session: Default::default(),
        server: Default::default(),
        pad: Default::default(),
        mouse: Default::default(),
        bt: Default::default(),
        bt_info: Default::default(),
    });
    Arc::new(Host {
        app,
        info: json!({"name":"Test PC","platform":"Test"}),
        auth: Mutex::new(Auth {
            since: Instant::now(),
            failed: HashMap::new(),
            sessions: HashMap::new(),
            pending: HashMap::new(),
        }),
        worker: Default::default(),
        pointer: Default::default(),
        pad: Default::default(),
    })
}
#[tokio::test]
async fn throttle() {
    let h = test_host();
    let addr = "127.0.0.1:4422".parse().unwrap();
    for _ in 0..5 {
        assert_eq!(h.issue(addr, json!({})).await.unwrap_err().0, 401)
    }
    assert_eq!(h.issue(addr, json!({})).await.unwrap_err().0, 429);
}
#[tokio::test]
async fn wire_roundtrip() {
    let h = test_host();
    let copy = h.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut remote = Session {
        address: listener.local_addr().unwrap().to_string(),
        key: String::new(),
    };
    let job = tokio::spawn(async move {
        while let Ok((stream, addr)) = listener.accept().await {
            let c = copy.clone();
            tokio::spawn(async move {
                let _ = serve(c, stream, addr).await;
            });
        }
    });
    assert!(remote.request("state", None).await.is_err());
    let code = h.app.cfg.lock().await.code.clone();
    let pair = remote
        .request("pair", Some(json!({"code":code,"remember":true})))
        .await
        .unwrap();
    remote.key = pair["token"].as_str().unwrap().into();
    assert_eq!(remote.key.len(), 48);
    assert!(!h.app.path.exists());
    assert!(!h.authorized(&remote.key).await);
    assert_eq!(
        remote.request("state", None).await.unwrap()["name"],
        "Test PC"
    );
    assert!(!std::fs::read_to_string(&h.app.path)
        .unwrap()
        .contains(&remote.key));
    assert!(h.authorized(&remote.key).await);
    assert_eq!(
        remote.request("state", None).await.unwrap()["name"],
        "Test PC"
    );
    assert_eq!(h.app.cfg.lock().await.keys.len(), 1);
    assert!(remote
        .request("action", Some(json!({"type":"raw"})))
        .await
        .is_err());
    let mut s = remote.stream("LTP").await.unwrap();
    #[cfg(windows)]
    {
        // Neutral keepalives must keep the same stream alive beyond its idle timeout.
        for _ in 0..5 {
            s.write_all(b"[0,0,0,0]\n").await.unwrap();
            tokio::time::sleep(Duration::from_millis(750)).await;
        }
        assert_eq!(
            s.try_read(&mut [0; 1]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
    s.write_all(b"[0,0,").await.unwrap();
    s.write_all(b"0,99]\n").await.unwrap();
    assert_eq!(s.read(&mut [0; 1]).await.unwrap(), 0);
    h.app.cfg.lock().await.keys.clear();
    assert!(remote.stream("LTG").await.is_err());
    assert!(remote.request("state", None).await.is_err());
    std::fs::remove_file(&h.app.path).unwrap();
    job.abort();
}

#[cfg(windows)]
#[tokio::test]
async fn failed_status_never_replaces_remembered_devices() {
    let mut h = test_host();
    Arc::get_mut(&mut Arc::get_mut(&mut h).unwrap().app)
        .unwrap()
        .resources = PathBuf::from("absent-platform-directory");
    let addr = "127.0.0.1:4456".parse().unwrap();
    let code = h.app.cfg.lock().await.code.clone();
    let saved = vec![digest("existing"); 32];
    h.app.cfg.lock().await.keys = saved.clone();
    for _ in 0..3 {
        let pair = h
            .issue(addr, json!({"code":code,"remember":true}))
            .await
            .unwrap();
        let r = Request {
            method: "GET".into(),
            path: "/api/state".into(),
            key: pair["token"].as_str().unwrap().into(),
            data: V::Null,
        };
        let (status, msg) = h.http(addr, r).await.unwrap_err();
        assert_eq!(status, 503);
        assert!(msg.contains("Authenticated") && msg.contains("windows-worker.ps1"));
        assert_eq!(h.app.cfg.lock().await.keys, saved);
        assert!(h.auth.lock().await.pending.is_empty());
        assert!(!h.app.path.exists());
    }
}
#[tokio::test]
async fn temporary_sessions_work_without_saving() {
    let h = test_host();
    let code = h.app.cfg.lock().await.code.clone();
    let pair = h
        .issue(
            "127.0.0.1:4444".parse().unwrap(),
            json!({"code":code,"remember":false}),
        )
        .await
        .unwrap();
    assert!(h.authorized(pair["token"].as_str().unwrap()).await);
    assert!(!h.app.path.exists());
}
