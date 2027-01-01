//! Observe requests at local TCP receivers rather than inspecting transport state.
use codex_http_client::{
    ClientRouteClass, HttpClientBuilder, HttpClientFactory, HttpTransport, OutboundProxyPolicy,
    Request, ReqwestTransport, RouteAwareClientPool, SyncCategory, SyncConfig,
    set_device_sync_config,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::Duration;

struct Receiver {
    url: String,
    attempts: mpsc::Receiver<()>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Receiver {
    fn new(redirect: Option<String>) -> Self {
        Self::with_policy_change(redirect, None)
    }

    fn with_policy_change(redirect: Option<String>, policy: Option<SyncConfig>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, attempts) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        tx.send(()).unwrap();
                        if let Some(policy) = &policy {
                            set_device_sync_config(policy.clone()).unwrap();
                        }
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let mut bytes = [0; 4096];
                        let _ = stream.read(&mut bytes);
                        let response = match &redirect {
                            Some(target) => format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                            None => "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".into(),
                        };
                        let _ = stream.write_all(response.as_bytes());
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(error) => panic!("receiver failed: {error}"),
                }
            }
        });
        Self {
            url,
            attempts,
            stop,
            worker: Some(worker),
        }
    }

    fn received(&self) {
        self.attempts
            .recv_timeout(Duration::from_secs(2))
            .expect("expected a connection");
    }

    fn silent(&self) {
        assert!(
            matches!(
                self.attempts.recv_timeout(Duration::from_millis(100)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ),
            "unexpected connection attempt"
        );
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

#[tokio::test]
async fn sync_policy_controls_connections_and_redirects() {
    // A fresh process verifies force-disable against an otherwise allowed
    // exception; production policy reloads intentionally cannot loosen grants.
    if std::env::var_os("CODEX_SYNC_FORCE_CASE").is_some() {
        let target = Receiver::new(None);
        let client = HttpClientBuilder::new().build_direct().unwrap();
        set_device_sync_config(SyncConfig {
            enabled: false,
            telemetry: Some(true),
            ..SyncConfig::default()
        })
        .unwrap();
        assert!(
            client
                .get(&target.url)
                .background(Some(SyncCategory::Telemetry))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        target.received();
        assert!(
            client
                .get(format!("{}/models", target.url))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        target.received();
        set_device_sync_config(SyncConfig {
            enabled: false,
            force_disable: true,
            telemetry: Some(true),
            ..SyncConfig::default()
        })
        .unwrap();
        assert!(
            client
                .get(&target.url)
                .background(Some(SyncCategory::Telemetry))
                .send()
                .await
                .is_err()
        );
        target.silent();
        assert!(
            client
                .get(format!("{}/models", target.url))
                .send()
                .await
                .is_err()
        );
        target.silent();
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "sync_policy_controls_connections_and_redirects"])
        .env("CODEX_SYNC_FORCE_CASE", "1")
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let target = Receiver::new(None);
    let direct = HttpClientBuilder::new().build_direct().unwrap();
    let factory = HttpClientFactory::new(OutboundProxyPolicy::ReqwestDefault);
    let routed = RouteAwareClientPool::new(factory, ClientRouteClass::Other).into_client();
    // Start permissive so live tightening can be tested without resetting global policy.
    set_device_sync_config(SyncConfig::default()).unwrap();
    for client in [&direct, &routed] {
        assert!(
            client
                .get(format!("{}/custom", target.url))
                .background(Some(SyncCategory::Telemetry))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        target.received();
        assert!(
            client
                .get(format!("{}/custom", target.url))
                .background(None)
                .send()
                .await
                .is_err()
        );
        target.silent();
    }

    set_device_sync_config(SyncConfig {
        enabled: false,
        telemetry: Some(true),
        ..SyncConfig::default()
    })
    .unwrap();
    // Category overrides permit a custom telemetry destination independently of its URL.
    assert!(
        direct
            .get(format!("{}/custom", target.url))
            .background(Some(SyncCategory::Telemetry))
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    target.received();
    // Model discovery stays live with only enabled=false, for both transports.
    for client in [&direct, &routed] {
        assert!(
            client
                .get(format!("{}/models", target.url))
                .background(Some(SyncCategory::ModelCatalog))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        target.received();
    }
    // An explicit false still freezes the catalog, including normalized variants.
    set_device_sync_config(SyncConfig {
        enabled: false,
        model_catalog: Some(false),
        telemetry: Some(true),
        ..SyncConfig::default()
    })
    .unwrap();
    for path in [
        "/models/",
        "/plugins/export/curated/",
        "/settings/user/",
        "/%6dodels///",
    ] {
        assert!(
            direct
                .get(format!("{}{path}", target.url))
                .send()
                .await
                .is_err()
        );
        target.silent();
    }
    // Opaque clients cannot silently keep an unchecked automatic redirect policy.
    let opaque = codex_http_client::HttpClient::new(reqwest::Client::new());
    assert!(
        opaque
            .get(format!("{}/custom", target.url))
            .send()
            .await
            .is_err()
    );
    target.silent();

    // A redirect must recheck the original category even when its destination
    // has no recognizable telemetry URL. Tighten policy after the first hop.
    let revoking = Receiver::with_policy_change(
        Some(format!("{}/custom", target.url)),
        Some(SyncConfig {
            enabled: false,
            ..SyncConfig::default()
        }),
    );
    assert!(
        direct
            .get(&revoking.url)
            .background(Some(SyncCategory::Telemetry))
            .send()
            .await
            .is_err()
    );
    revoking.received();
    target.silent();

    set_device_sync_config(SyncConfig {
        enabled: false,
        ..SyncConfig::default()
    })
    .unwrap();
    let paths = [
        "/backend-api/wham/analytics-events/events",
        "/backend-api/codex/analytics-events/events/",
        "/api/codex/analytics-events/%65vents///",
        "/backend-api//wham/analytics-events/events",
        "/v1/logs",
        "/v1/traces/",
        "/v1/metrics",
        "/opentelemetry.proto.collector.metrics.v1.MetricsService/Export",
        "/api/123/envelope/",
    ];
    for client in [&direct, &routed] {
        for path in paths {
            assert!(
                client
                    .post(format!("{}{path}", target.url))
                    .body("synthetic marker")
                    .send()
                    .await
                    .is_err(),
                "allowed {path}"
            );
            target.silent();
        }
        assert!(
            client
                .get(format!("{}/unrecognized-background", target.url))
                .background(Some(SyncCategory::Telemetry))
                .send()
                .await
                .is_err()
        );
        target.silent();
        // Ordinary operational traffic remains available.
        assert!(
            client
                .get(format!("{}/operational", target.url))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        target.received();
        let redirect = Receiver::new(Some(format!(
            "{}/backend-api/wham/analytics-events/events",
            target.url
        )));
        assert!(client.get(&redirect.url).send().await.is_err());
        redirect.received();
        target.silent();
    }
    // The lower-level transport API also enforces categories for custom endpoints.
    let transport = ReqwestTransport::from_http_client(direct.clone())
        .background(Some(SyncCategory::Telemetry));
    assert!(
        transport
            .execute(Request::new(
                http::Method::GET,
                format!("{}/custom", target.url)
            ))
            .await
            .is_err()
    );
    target.silent();

    set_device_sync_config(SyncConfig {
        force_disable: true,
        telemetry: Some(true),
        ..SyncConfig::default()
    })
    .unwrap();
    assert!(
        direct
            .get(format!("{}/custom", target.url))
            .background(Some(SyncCategory::Telemetry))
            .send()
            .await
            .is_err()
    );
    target.silent();
}
