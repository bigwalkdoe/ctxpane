use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn second_bin_fails_cleanly_without_daemon() {
    let bin = std::env::var("CARGO_BIN_EXE_ctxpane-mcp").expect("ctxpane-mcp bin must be built");
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("missing.sock");
    let mut child = Command::new(bin)
        .env("CTXPANE_SOCKET", &socket)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        match child.try_wait().unwrap() {
            Some(s) => break s,
            None if Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("ctxpane-mcp did not exit within 10s (would hang)");
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let output = child.wait_with_output().unwrap();
    assert!(!status.success(), "expected non-zero exit without a daemon");
    assert!(!output.stderr.is_empty(), "expected an error on stderr");
}