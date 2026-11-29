use crate::config::Config;
use crate::daemon::Daemon;
use crate::store::sqlite::SqliteStore;
use std::path::PathBuf;
use tokio::task::JoinHandle;

pub struct TestDaemon {
    pub socket: PathBuf,
    _dir: tempfile::TempDir,
    _handle: JoinHandle<()>,
}

pub async fn start_test_daemon() -> TestDaemon {
    // Safety: test-only; process-global but acceptable for isolated test harness.
    unsafe { std::env::set_var("CLIPWAKE_ALLOW_TEST_INJECT", "1") };
    let dir = tempfile::tempdir().expect("tempdir");
    let socket = dir.path().join("clipwake.sock");
    let db = dir.path().join("clipwake.db");
    let config = Config::default();
    let store = SqliteStore::open_path(&db).expect("store");
    let daemon = Daemon::new(config, store, socket.clone());
    let state_socket = daemon.socket.clone();
    let handle = tokio::spawn(async move {
        let _ = daemon.run().await;
    });
    // wait for socket to be ready
    for _ in 0..100 {
        if tokio::net::UnixStream::connect(&state_socket).await.is_ok() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    TestDaemon {
        socket,
        _dir: dir,
        _handle: handle,
    }
}
