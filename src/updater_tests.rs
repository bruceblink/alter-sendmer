use super::*;
use cargo_packager_updater::Error as UpdateError;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

// Public prehashed b"test" vector from minisign-verify 0.2.5's verify_prehashed test.
// This key is confined to tests; no signing key or production source override is included.
const FIXTURE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXkgRTc2MjBGMTg0MkI0RTgxRgpSV1FmNkxSQ0dBOWk1M21sWWVjTzRJelQ1MVRHUHB2V3VjTlNDaDFDQk0wUVRhTG43M1k3R0ZPMwo=";
const FIXTURE_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIG1pbmlzaWduIHNlY3JldCBrZXkKUlVRZjZMUkNHQTlpNTU5cjNnN1YxcU55SkRBcEdpcDhNZnFjYWRJZ1Q5Q3VoVjNFTWhIb04xbUdUa1VpZEYvejdTcmxRZ1hkeThvZmpiN2JOSkp5bERPb2NyQ284S0x6WndvPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNTU2MTkzMzM1CWZpbGU6dGVzdAp5L3JVdzJ5OC9oT1VZalpVNzFlSHAvV28xS1o0MGZHeTJWSkVEbDM0WE1KTStUWDQ4U3MvMTd1M0l2SWZiVlIxRmtaWlNOQ2lzUWJ1UVkrYkh3aEVCZz09Cg==";
const TAMPERED_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIG1pbmlzaWduIHNlY3JldCBrZXkKUlVRZjZMUkNHQTlpNTU5cjNnN1YxcU55SkRBcEdpcDhNZnFjYWRJZ1Q5Q3VoVjNFTWhIb04xbUdUa1VpZEYvejdTcmxRZ1hkeThvZmpiN2JOSkp5bERPb2NyQ284S0x6WndvPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNTU2MTkzMzM2CWZpbGU6dGVzdAp5L3JVdzJ5OC9oT1VZalpVNzFlSHAvV28xS1o0MGZHeTJWSkVEbDM0WE1KTStUWDQ4U3MvMTd1M0l2SWZiVlIxRmtaWlNOQ2lzUWJ1UVkrYkh3aEVCZz09Cg==";
const ORIGINAL_APPLICATION: &[u8] = b"original application sentinel";
const TEST_TIMEOUT: Duration = Duration::from_secs(2);

// The upstream checker initializes Linux SSL environment defaults on first use.
// Serialize these checks without changing process environment variables ourselves.
static UPDATE_TEST_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct Response {
    status: u16,
    body: Vec<u8>,
    delay: Duration,
}

struct HttpFixture {
    base: Url,
    responses: Arc<Mutex<HashMap<String, Response>>>,
    stopping: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    executable: PathBuf,
    _directory: tempfile::TempDir,
    _guard: MutexGuard<'static, ()>,
}

impl HttpFixture {
    fn new() -> Self {
        let guard = UPDATE_TEST_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("fixture-application");
        fs::write(&executable, ORIGINAL_APPLICATION).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let responses = Arc::new(Mutex::new(HashMap::new()));
        let stopping = Arc::new(AtomicBool::new(false));
        let worker_responses = Arc::clone(&responses);
        let worker_stopping = Arc::clone(&stopping);
        let worker = thread::spawn(move || {
            while !worker_stopping.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => serve_request(stream, &worker_responses),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("loopback fixture failed: {error}"),
                }
            }
        });
        Self {
            base,
            responses,
            stopping,
            worker: Some(worker),
            executable,
            _directory: directory,
            _guard: guard,
        }
    }

    fn respond(&self, path: &str, status: u16, body: impl Into<Vec<u8>>, delay: Duration) {
        self.responses.lock().unwrap().insert(
            path.to_owned(),
            Response {
                status,
                body: body.into(),
                delay,
            },
        );
    }

    fn release(&self, path: &str, version: &str, signature: &str) {
        let target = cargo_packager_updater::target().expect("supported desktop platform");
        let manifest = json!({
            "version": version,
            "notes": "loopback fixture",
            "platforms": {
                target: {
                    "url": self.base.join("payload").unwrap(),
                    "signature": signature,
                    "format": platform_format(),
                },
                "unrelated-platform": {
                    "url": self.base.join("must-not-download").unwrap(),
                    "signature": "unrelated-signature",
                    "format": platform_format(),
                },
            },
        });
        self.respond(path, 200, manifest.to_string(), Duration::ZERO);
    }

    fn check(&self, path: &str, timeout: Duration) -> anyhow::Result<Option<AvailableUpdate>> {
        let config = Config {
            endpoints: vec![self.base.join(path).unwrap()],
            pubkey: FIXTURE_PUBLIC_KEY.to_owned(),
            windows: None,
        };
        check_with_builder(
            UpdaterBuilder::new(Version::new(1, 0, 0), config)
                .executable_path(&self.executable)
                .timeout(timeout),
        )
    }

    fn assert_original_application(&self) {
        assert_eq!(fs::read(&self.executable).unwrap(), ORIGINAL_APPLICATION);
    }
}

impl Drop for HttpFixture {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn serve_request(mut stream: TcpStream, responses: &Mutex<HashMap<String, Response>>) {
    // Accepted sockets can inherit the listener's nonblocking mode on Windows.
    stream.set_nonblocking(false).unwrap();
    stream.set_read_timeout(Some(TEST_TIMEOUT)).unwrap();
    stream.set_write_timeout(Some(TEST_TIMEOUT)).unwrap();
    let mut request = Vec::new();
    let mut buffer = [0; 1024];
    while request.len() < 8192 && !request.windows(4).any(|part| part == b"\r\n\r\n") {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(length) => request.extend_from_slice(&buffer[..length]),
        }
    }
    let path = std::str::from_utf8(&request)
        .ok()
        .and_then(|request| request.split_whitespace().nth(1))
        .unwrap_or("/");
    let response = responses
        .lock()
        .unwrap()
        .get(path)
        .cloned()
        .unwrap_or(Response {
            status: 404,
            body: Vec::new(),
            delay: Duration::ZERO,
        });
    thread::sleep(response.delay);
    let header = format!(
        "HTTP/1.1 {} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.body.len(),
    );
    if stream.write_all(header.as_bytes()).is_ok() {
        let _ = stream.write_all(&response.body);
    }
}

fn platform_format() -> &'static str {
    match std::env::consts::OS {
        "windows" => "nsis",
        "macos" => "app",
        "linux" => "appimage",
        _ => panic!("unsupported desktop platform"),
    }
}

fn assert_timeout(error: &anyhow::Error) {
    assert!(
        matches!(error.downcast_ref::<UpdateError>(), Some(UpdateError::Reqwest(error)) if error.is_timeout()),
        "expected a request timeout, got {error:?}",
    );
}

#[test]
fn updater_targets_the_active_repository_with_a_public_key() {
    let config = updater_config().expect("updater config is valid");
    assert_eq!(config.endpoints[0].as_str(), UPDATE_MANIFEST_URL);
    assert!(UPDATE_MANIFEST_URL.contains("bruceblink/alter-sendmer"));
    assert!(!UPDATE_MANIFEST_URL.contains("bruceblink/alter-sendme/"));
    assert_eq!(config.pubkey, UPDATE_PUBLIC_KEY);
    assert_ne!(config.pubkey, FIXTURE_PUBLIC_KEY);
    assert!(config.pubkey.len() > 100);
}

#[test]
fn same_older_and_empty_releases_do_not_offer_an_install() {
    let fixture = HttpFixture::new();
    for (path, version) in [("/same", "1.0.0"), ("/older", "0.9.9")] {
        fixture.release(path, version, FIXTURE_SIGNATURE);
        assert!(fixture.check(path, TEST_TIMEOUT).unwrap().is_none());
    }
    fixture.respond("/empty", 204, Vec::new(), Duration::ZERO);
    assert!(fixture.check("/empty", TEST_TIMEOUT).unwrap().is_none());
}

#[test]
fn available_release_selects_the_current_platform_and_verifies_its_payload() {
    let fixture = HttpFixture::new();
    fixture.release("/release", "1.1.0", FIXTURE_SIGNATURE);
    fixture.respond("/payload", 200, b"test".to_vec(), Duration::ZERO);
    let available = fixture.check("/release", TEST_TIMEOUT).unwrap().unwrap();
    assert_eq!(available.version, "1.1.0");
    assert_eq!(
        available.update.download_url,
        fixture.base.join("payload").unwrap()
    );
    assert_eq!(available.update.signature, FIXTURE_SIGNATURE);
    assert_eq!(available.update.format.to_string(), platform_format());
    assert_eq!(available.update.timeout, Some(UPDATE_DOWNLOAD_TIMEOUT));
    // The valid fixture is only downloaded. It is never passed to an installer.
    assert_eq!(available.update.download().unwrap(), b"test");
    fixture.assert_original_application();
}

#[test]
fn http_errors_invalid_manifests_and_missing_platforms_are_errors() {
    let fixture = HttpFixture::new();
    for (path, status, body) in [
        ("/server-error", 503, "temporarily unavailable"),
        ("/not-json", 200, "not a manifest"),
        ("/invalid-release", 200, "{\"version\":\"not-semver\"}"),
        (
            "/missing-platform",
            200,
            "{\"version\":\"1.1.0\",\"platforms\":{}}",
        ),
    ] {
        fixture.respond(path, status, body, Duration::ZERO);
        assert!(fixture.check(path, TEST_TIMEOUT).is_err(), "{path}");
    }
}

#[test]
fn a_timed_out_check_can_be_retried_successfully() {
    let fixture = HttpFixture::new();
    fixture.release("/release", "1.1.0", FIXTURE_SIGNATURE);
    let body: Value = json!({"version": "1.1.0", "platforms": {}});
    fixture.respond("/slow", 200, body.to_string(), Duration::from_millis(300));
    let started = Instant::now();
    let error = fixture
        .check("/slow", Duration::from_millis(75))
        .unwrap_err();
    assert_timeout(&error);
    assert!(started.elapsed() < TEST_TIMEOUT);
    assert_eq!(
        fixture
            .check("/release", TEST_TIMEOUT)
            .unwrap()
            .unwrap()
            .version,
        "1.1.0"
    );
}

#[test]
fn tampered_payload_or_signature_cannot_replace_the_original_application() {
    let fixture = HttpFixture::new();
    for (payload, signature) in [
        (b"Test".as_slice(), FIXTURE_SIGNATURE),
        (b"test".as_slice(), TAMPERED_SIGNATURE),
    ] {
        fixture.release("/release", "1.1.0", signature);
        fixture.respond("/payload", 200, payload.to_vec(), Duration::ZERO);
        let mut available = fixture.check("/release", TEST_TIMEOUT).unwrap().unwrap();
        available.update.extract_path = fixture.executable.clone();
        let error = install_update(available).unwrap_err();
        assert!(
            matches!(
                error.downcast_ref::<UpdateError>(),
                Some(UpdateError::Minisign(_))
            ),
            "expected signature rejection before installation, got {error:?}",
        );
        fixture.assert_original_application();
    }
}

#[test]
fn a_timed_out_download_preserves_the_original_and_can_be_retried() {
    let fixture = HttpFixture::new();
    fixture.release("/release", "1.1.0", FIXTURE_SIGNATURE);
    fixture.respond(
        "/payload",
        200,
        b"test".to_vec(),
        Duration::from_millis(300),
    );
    let mut available = fixture.check("/release", TEST_TIMEOUT).unwrap().unwrap();
    available.update.extract_path = fixture.executable.clone();
    available.update.timeout = Some(Duration::from_millis(75));
    let error = install_update(available.clone()).unwrap_err();
    assert_timeout(&error);
    fixture.assert_original_application();
    fixture.respond("/payload", 200, b"test".to_vec(), Duration::ZERO);
    available.update.timeout = Some(TEST_TIMEOUT);
    assert_eq!(available.update.download().unwrap(), b"test");
    fixture.assert_original_application();
}
