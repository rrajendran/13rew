//! Integration tests for the brew process runner, using a fake `brew` script.

use std::{os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use rew13_lib::services::brew::{Stream, run};

fn fake_brew(dir: &tempfile::TempDir, body: &str) -> PathBuf {
    let path = dir.path().join("brew");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn success_streams_chunks_and_captures_output() {
    let dir = tempfile::tempdir().unwrap();
    let brew = fake_brew(&dir, r#"echo "hello $1"; echo "warn" >&2"#);
    let mut chunks = Vec::new();
    let out = run(brew.to_str().unwrap(), &args(&["world"]), None, |s, t| {
        chunks.push((s, t.to_owned()))
    })
    .await
    .unwrap();
    assert!(out.success);
    assert_eq!(out.output, "hello world\n");
    assert_eq!(out.error, "warn\n");
    assert!(chunks.contains(&(Stream::Stdout, "hello world\n".into())));
    assert!(chunks.contains(&(Stream::Stderr, "warn\n".into())));
}

#[tokio::test]
async fn nonzero_exit_rejects_with_electron_shape() {
    let dir = tempfile::tempdir().unwrap();
    let brew = fake_brew(&dir, r#"echo partial; echo "boom" >&2; exit 3"#);
    let err = run(brew.to_str().unwrap(), &args(&["x"]), None, |_, _| {})
        .await
        .unwrap_err();
    assert!(!err.success);
    assert_eq!(err.output, "partial\n");
    assert_eq!(err.error, "boom\n");
    assert_eq!(err.code, 3);
    let json = serde_json::to_value(&err).unwrap();
    assert_eq!(json["success"], false);
    assert_eq!(json["code"], 3);
}

#[tokio::test]
async fn inactivity_timeout_kills_the_process() {
    let dir = tempfile::tempdir().unwrap();
    let brew = fake_brew(&dir, "echo started; sleep 30");
    let started = std::time::Instant::now();
    let err = run(
        brew.to_str().unwrap(),
        &args(&["upgrade"]),
        Some(Duration::from_millis(1500)),
        |_, _| {},
    )
    .await
    .unwrap_err();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "should not wait for sleep 30"
    );
    assert!(err.error.contains("timed out due to inactivity"));
    assert_eq!(err.output, "started\n");
}

#[tokio::test]
async fn activity_resets_the_inactivity_timer() {
    let dir = tempfile::tempdir().unwrap();
    // Total runtime (~0.9s) exceeds the 0.5s timeout, but output arrives every 0.3s.
    let brew = fake_brew(&dir, "for i in 1 2 3; do echo $i; sleep 0.3; done");
    let out = run(
        brew.to_str().unwrap(),
        &args(&["upgrade"]),
        Some(Duration::from_millis(500)),
        |_, _| {},
    )
    .await
    .unwrap();
    assert_eq!(out.output, "1\n2\n3\n");
}

#[tokio::test]
async fn arguments_are_passed_verbatim_without_a_shell() {
    let dir = tempfile::tempdir().unwrap();
    let brew = fake_brew(&dir, r#"printf '%s|' "$@""#);
    let out = run(
        brew.to_str().unwrap(),
        &args(&["a;touch /tmp/pwned", "$(id)", "b c"]),
        None,
        |_, _| {},
    )
    .await
    .unwrap();
    assert_eq!(out.output, "a;touch /tmp/pwned|$(id)|b c|");
}

#[tokio::test]
async fn missing_brew_reports_helpful_message() {
    let err = run("/nonexistent/brew", &args(&["list"]), None, |_, _| {})
        .await
        .unwrap_err();
    assert!(
        err.error
            .contains("Homebrew not found at: /nonexistent/brew")
    );
    assert_eq!(err.code, -1);
}

#[tokio::test]
async fn timeout_kills_grandchild_processes_too() {
    let dir = tempfile::tempdir().unwrap();
    let pidfile = dir.path().join("grandchild.pid");
    // brew spawns a long-running child (like curl/git do) and waits for it.
    let brew = fake_brew(
        &dir,
        &format!("sleep 60 &\necho $! > {}\nwait", pidfile.display()),
    );
    let err = run(
        brew.to_str().unwrap(),
        &args(&["upgrade"]),
        Some(Duration::from_millis(1500)),
        |_, _| {},
    )
    .await
    .unwrap_err();
    assert!(err.error.contains("timed out"));

    let pid: i32 = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Give the kernel a moment to reap, then the grandchild must be gone.
    for _ in 0..40 {
        if !process_alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("grandchild process {pid} survived the timeout kill");
}

fn process_alive(pid: i32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
