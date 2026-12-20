//! Homebrew process runner and operations (port of `src/main/brew-api.js`).
//!
//! brew is always spawned directly with an argument vector — never via a shell.

use std::{path::Path, process::Stdio, time::Duration};

use serde_json::{Value, json};
use tokio::{io::AsyncReadExt, process::Command};

use crate::{
    errors::BrewFailure,
    models::{BrewOutput, LogEntry},
    services::{brewfile, validate},
    state::AppState,
};

pub const DEFAULT_BREW_PATH: &str = "/opt/homebrew/bin/brew";
const COMMON_PATHS: &[&str] = &[
    "/opt/homebrew/bin/brew", // Apple Silicon
    "/usr/local/bin/brew",    // Intel
];
/// GUI-launched apps get a minimal PATH; brew shells out to git/curl/etc.
const CHILD_PATH: &str = "/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/local/sbin:/usr/bin:/bin:/usr/sbin:/sbin";

pub const EV_PROGRESS: &str = "brew:progress";
pub const EV_UPGRADE_PROGRESS: &str = "brew:upgrade:progress";
pub const EV_UPGRADE_CURRENT: &str = "brew:upgrade:current";

pub type Emit<'a> = &'a (dyn Fn(&str, Value) + Send + Sync);

// ---------------------------------------------------------------------------
// brew path detection
// ---------------------------------------------------------------------------

/// Saved path (if it exists) → common install locations → `which brew`.
/// Returns `None` when brew cannot be found.
pub fn detect_brew_path_in(
    saved: Option<&str>,
    candidates: &[&str],
    which: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if let Some(s) = saved.filter(|s| !s.is_empty() && Path::new(s).exists()) {
        return Some(s.to_owned());
    }
    if let Some(c) = candidates.iter().find(|c| Path::new(c).exists()) {
        return Some((*c).to_owned());
    }
    which().filter(|p| Path::new(p).exists())
}

pub fn detect_brew_path(saved: Option<&str>) -> Option<String> {
    detect_brew_path_in(saved, COMMON_PATHS, || {
        let out = std::process::Command::new("/usr/bin/which")
            .arg("brew")
            .env("PATH", CHILD_PATH)
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        (!s.is_empty()).then_some(s)
    })
}

// ---------------------------------------------------------------------------
// Process runner
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

async fn sleep_opt(d: Option<Duration>) {
    match d {
        Some(d) => tokio::time::sleep(d).await,
        None => std::future::pending::<()>().await,
    }
}

pub fn not_found_message(path: &str) -> String {
    format!(
        "Homebrew not found at: {path}\n\nPlease:\n1. Install Homebrew from https://brew.sh/\n2. Or update the brew path in Settings"
    )
}

/// Spawn `brew_path args…`, forwarding output chunks to `on_chunk` as they
/// arrive. Resolves `Ok` only for exit code 0; any other outcome is a
/// `BrewFailure` (including the inactivity timeout, which kills the process).
pub async fn run<F>(
    brew_path: &str,
    args: &[String],
    inactivity: Option<Duration>,
    mut on_chunk: F,
) -> Result<BrewOutput, BrewFailure>
where
    F: FnMut(Stream, &str),
{
    if !Path::new(brew_path).exists() {
        return Err(BrewFailure::new(not_found_message(brew_path)));
    }

    let mut child = Command::new(brew_path)
        .args(args)
        .env("PATH", CHILD_PATH)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        // Own process group, so a timeout can kill brew *and* everything it spawned
        // (curl, git, ruby, make …) instead of leaving orphans running.
        .process_group(0)
        .spawn()
        .map_err(|e| BrewFailure::new(e.to_string()))?;

    let mut out = child.stdout.take().expect("stdout piped");
    let mut err = child.stderr.take().expect("stderr piped");
    let (mut ob, mut eb) = ([0u8; 8192], [0u8; 8192]);
    let (mut stdout, mut stderr) = (String::new(), String::new());
    let (mut out_eof, mut err_eof) = (false, false);

    while !(out_eof && err_eof) {
        tokio::select! {
            r = out.read(&mut ob), if !out_eof => match r {
                Ok(0) | Err(_) => out_eof = true,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&ob[..n]);
                    on_chunk(Stream::Stdout, &s);
                    stdout.push_str(&s);
                }
            },
            r = err.read(&mut eb), if !err_eof => match r {
                Ok(0) | Err(_) => err_eof = true,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&eb[..n]);
                    on_chunk(Stream::Stderr, &s);
                    stderr.push_str(&s);
                }
            },
            _ = sleep_opt(inactivity) => {
                kill_process_group(child.id());
                let _ = child.kill().await;
                return Err(BrewFailure::with_output(
                    stdout,
                    "Upgrade process timed out due to inactivity. It might be stuck waiting for a password. Try running \"brew upgrade\" in your terminal.",
                    -1,
                ));
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| BrewFailure::new(e.to_string()))?;
    match status.code() {
        Some(0) => Ok(BrewOutput::ok(stdout, stderr)),
        Some(code) => Err(BrewFailure::with_output(stdout, stderr, code)),
        None => Err(BrewFailure::with_output(stdout, stderr, -1)),
    }
}

/// SIGKILL the whole process group led by `pid` (the group id equals the leader's pid
/// because the child was spawned with `process_group(0)`).
fn kill_process_group(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|p| i32::try_from(p).ok()).filter(|p| *p > 1) {
        // SAFETY: killpg only sends a signal; `pid` is our own just-spawned child's group.
        unsafe {
            libc::killpg(pid, libc::SIGKILL);
        }
    }
}

fn argv(command: &str, args: &[&str]) -> Vec<String> {
    std::iter::once(command)
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Non-streaming brew call with optional result caching (`ttl`).
pub async fn exec(
    state: &AppState,
    command: &str,
    args: &[&str],
    ttl: Option<Duration>,
) -> Result<BrewOutput, BrewFailure> {
    let path = state.brew_path();
    let key = format!("{path}::{command}::{}", args.join(" "));
    if let Some(ttl) = ttl
        && let Some(hit) = state.cache.get(&key, ttl)
    {
        return Ok(hit);
    }
    let res = run(&path, &argv(command, args), None, |_, _| {}).await?;
    if ttl.is_some() {
        state.cache.set(key, res.clone());
    }
    Ok(res)
}

// ---------------------------------------------------------------------------
// Parsing helpers (pure, unit-tested)
// ---------------------------------------------------------------------------

pub fn lines(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `brew services list` row → entry. Mirrors the Electron regex
/// `^(\S+)\s+(\S+)\s+(\S+)\s+(.*)$` with a `\s{2,}` fallback.
pub fn parse_service_line(line: &str) -> Option<Value> {
    fn token(s: &str) -> Option<(&str, &str)> {
        let s = s.trim_start();
        if s.is_empty() {
            return None;
        }
        let end = s.find(char::is_whitespace).unwrap_or(s.len());
        Some((&s[..end], &s[end..]))
    }
    // Strict 4-field form: three tokens, then whitespace, then the rest.
    if !line.starts_with(char::is_whitespace)
        && let Some((name, r)) = token(line)
        && let Some((status, r)) = token(r)
        && let Some((user, r)) = token(r)
        && r.starts_with(char::is_whitespace)
    {
        return Some(json!({
            "name": name,
            "status": status,
            "user": user,
            "plist": r.trim(),
            "raw": line,
        }));
    }
    // Fallback: split on runs of 2+ whitespace characters.
    let parts = split_on_wide_space(line.trim());
    if parts.len() >= 2 {
        return Some(json!({ "name": parts[0], "status": parts[1], "raw": line }));
    }
    None
}

fn split_on_wide_space(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let bytes: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].1.is_whitespace() {
            let mut j = i;
            while j < bytes.len() && bytes[j].1.is_whitespace() {
                j += 1;
            }
            if j - i >= 2 {
                parts.push(&s[start..bytes[i].0]);
                start = if j < bytes.len() { bytes[j].0 } else { s.len() };
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if start < s.len() {
        parts.push(&s[start..]);
    }
    parts
}

/// Extract the package name from an "Upgrading <name> …" progress chunk.
/// Mirrors `/^(?:==>\s)?Upgrading\s(.+?)\s/` plus the "contains a letter" guard.
pub fn parse_upgrading(chunk: &str) -> Option<String> {
    let mut s = chunk;
    if let Some(rest) = s.strip_prefix("==>") {
        let mut it = rest.chars();
        if it.next().is_some_and(char::is_whitespace) {
            s = it.as_str();
        }
    }
    let rest = s.strip_prefix("Upgrading")?;
    let mut it = rest.chars();
    if !it.next().is_some_and(char::is_whitespace) {
        return None;
    }
    let rest = it.as_str();
    let end = rest.find(char::is_whitespace)?;
    let candidate = rest[..end].trim();
    (!candidate.is_empty() && candidate.chars().any(|c| c.is_ascii_alphabetic()))
        .then(|| candidate.to_owned())
}

/// Normalise `brew outdated` output: v2 object, legacy array, or plain lines.
pub fn parse_outdated(output: &str) -> Vec<Value> {
    if output.trim().is_empty() {
        return vec![];
    }
    match serde_json::from_str::<Value>(output) {
        Ok(Value::Array(a)) => a,
        Ok(Value::Object(o)) => {
            let mut combined = Vec::new();
            for (key, kind) in [("formulae", "formula"), ("casks", "cask")] {
                if let Some(Value::Array(items)) = o.get(key) {
                    for item in items {
                        let mut item = item.clone();
                        if let Value::Object(m) = &mut item {
                            m.insert("type".into(), json!(kind));
                        }
                        combined.push(item);
                    }
                }
            }
            combined
        }
        Ok(_) => vec![],
        Err(_) => lines(output)
            .into_iter()
            .map(|name| json!({ "name": name, "installed_versions": [], "current_version": null }))
            .collect(),
    }
}

fn json_error(e: serde_json::Error) -> BrewFailure {
    BrewFailure::new(e.to_string())
}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------

pub fn log_action(
    state: &AppState,
    action: &str,
    target: &str,
    success: bool,
    error: Option<&str>,
) {
    let entry = LogEntry {
        timestamp: now_iso(),
        action: action.into(),
        target: target.into(),
        success,
        error: error.map(str::to_owned),
    };
    state.store.modify(|m| {
        let mut logs = match m.get("logs") {
            Some(Value::Array(a)) => a.clone(),
            _ => vec![],
        };
        logs.insert(0, serde_json::to_value(&entry).unwrap_or(Value::Null));
        logs.truncate(100);
        m.insert("logs".into(), Value::Array(logs));
    });
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

const T5: Option<Duration> = Some(Duration::from_secs(5));
const T3: Option<Duration> = Some(Duration::from_secs(3));

/// `brew:execute` — allow-listed command, stdout streamed as `brew:progress`.
pub async fn execute(
    state: &AppState,
    command: &str,
    args: &[String],
    emit: Emit<'_>,
) -> Result<BrewOutput, BrewFailure> {
    validate::execute_command(command, args)?;
    let mut full = vec![command.to_owned()];
    full.extend(args.iter().cloned());
    let res = run(&state.brew_path(), &full, None, |s, text| {
        if s == Stream::Stdout {
            emit(EV_PROGRESS, json!(text));
        }
    })
    .await;
    state.cache.clear();
    res
}

pub async fn info(state: &AppState) -> Result<Value, BrewFailure> {
    let version = exec(state, "--version", &[], T5).await?;
    let version = version.output.split('\n').next().unwrap_or("").to_owned();
    let (formulae, casks, outdated) = tokio::try_join!(
        exec(state, "list", &["--formula"], T5),
        exec(state, "list", &["--cask"], T5),
        exec(state, "outdated", &[], T3),
    )?;
    Ok(json!({
        "version": version,
        "formulaeCount": lines(&formulae.output).len(),
        "casksCount": lines(&casks.output).len(),
        "outdatedCount": lines(&outdated.output).len(),
        "lastUpdate": state.store.get("lastUpdate").unwrap_or(Value::Null),
    }))
}

pub async fn installed(state: &AppState, kind: &str) -> Result<Value, BrewFailure> {
    let one = |kind: &'static str, names: Vec<String>| -> Vec<Value> {
        names
            .into_iter()
            .map(|name| json!({ "name": name, "types": [kind], "type": kind }))
            .collect()
    };
    match kind {
        "formula" => {
            let r = exec(state, "list", &["--formula"], T5).await?;
            Ok(Value::Array(one("formula", lines(&r.output))))
        }
        "cask" => {
            let r = exec(state, "list", &["--cask"], T5).await?;
            Ok(Value::Array(one("cask", lines(&r.output))))
        }
        _ => {
            let (f, c) = tokio::try_join!(
                exec(state, "list", &["--formula"], T5),
                exec(state, "list", &["--cask"], T5),
            )?;
            let mut map: std::collections::BTreeMap<String, (bool, bool)> = Default::default();
            for n in lines(&f.output) {
                map.entry(n).or_default().0 = true;
            }
            for n in lines(&c.output) {
                map.entry(n).or_default().1 = true;
            }
            Ok(Value::Array(
                map.into_iter()
                    .map(|(name, flags)| match flags {
                        (true, true) => {
                            json!({ "name": name, "types": ["formula", "cask"], "type": "both" })
                        }
                        (true, false) => {
                            json!({ "name": name, "types": ["formula"], "type": "formula" })
                        }
                        _ => json!({ "name": name, "types": ["cask"], "type": "cask" }),
                    })
                    .collect(),
            ))
        }
    }
}

pub async fn outdated(state: &AppState) -> Vec<Value> {
    let res = match exec(state, "outdated", &["--json=v2"], None).await {
        Ok(r) => Ok(r),
        Err(_) => match exec(state, "outdated", &["--json"], None).await {
            Ok(r) => Ok(r),
            Err(_) => exec(state, "outdated", &[], None).await,
        },
    };
    res.map(|r| parse_outdated(&r.output)).unwrap_or_default()
}

pub async fn search(state: &AppState, query: &str) -> Result<Vec<String>, BrewFailure> {
    let q = validate::search_query(query)?;
    let r = exec(state, "search", &[q], None).await?;
    Ok(r.output
        .split('\n')
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect())
}

pub async fn package_info(state: &AppState, name: &str) -> Result<Value, BrewFailure> {
    let name = validate::package_name(name)?;
    let r = match exec(state, "info", &["--json=v2", name], None).await {
        Ok(r) => r,
        Err(_) => match exec(state, "info", &["--json", name], None).await {
            Ok(r) => r,
            Err(_) => exec(state, "info", &[name, "--json"], None).await?,
        },
    };
    let out = r.output.trim();
    if out.is_empty() {
        return Ok(Value::Null);
    }
    let parsed: Value = serde_json::from_str(out).map_err(json_error)?;
    let (mut formulae, mut casks) = (vec![], vec![]);
    match &parsed {
        Value::Array(a) => formulae = a.clone(),
        Value::Object(o) => {
            if let Some(Value::Array(a)) = o.get("formulae") {
                formulae = a.clone();
            }
            if let Some(Value::Array(a)) = o.get("casks") {
                casks = a.clone();
            }
        }
        _ => {}
    }
    let mut types = vec![];
    if !formulae.is_empty() {
        types.push("formula");
    }
    if !casks.is_empty() {
        types.push("cask");
    }
    Ok(
        json!({ "success": true, "types": types, "formulae": formulae, "casks": casks, "raw": parsed }),
    )
}

pub async fn install(
    state: &AppState,
    name: &str,
    is_cask: bool,
) -> Result<BrewOutput, BrewFailure> {
    let name = validate::package_name(name)?;
    let args: Vec<&str> = if is_cask {
        vec!["--cask", name]
    } else {
        vec![name]
    };
    let res = exec(state, "install", &args, None).await;
    state.cache.clear();
    match &res {
        Ok(_) => log_action(state, "install", name, true, None),
        Err(e) => log_action(state, "install", name, false, Some(&e.error)),
    }
    res
}

pub async fn uninstall(state: &AppState, name: &str) -> Result<BrewOutput, BrewFailure> {
    let name = validate::package_name(name)?;
    let res = exec(state, "uninstall", &[name], None).await;
    state.cache.clear();
    match &res {
        Ok(_) => log_action(state, "uninstall", name, true, None),
        Err(e) => log_action(state, "uninstall", name, false, Some(&e.error)),
    }
    res
}

/// A tap is exactly `user/repo`.
fn tap_name(name: &str) -> Result<&str, BrewFailure> {
    let name = validate::package_name(name)?;
    let mut parts = name.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(u), Some(r), None) if !u.is_empty() && !r.is_empty() => Ok(name),
        _ => Err(BrewFailure::invalid(format!("Invalid tap name: {name:?}"))),
    }
}

/// `brew untap <user/repo>`.
pub async fn untap(state: &AppState, name: &str) -> Result<BrewOutput, BrewFailure> {
    let name = tap_name(name)?;
    let res = exec(state, "untap", &[name], None).await;
    state.cache.clear();
    match &res {
        Ok(_) => log_action(state, "untap", name, true, None),
        Err(e) => log_action(state, "untap", name, false, Some(&e.error)),
    }
    res
}

fn upgrade_timeout(state: &AppState) -> Duration {
    let minutes = state
        .store
        .get_f64("upgradeTimeoutMinutes")
        .filter(|m| *m > 0.0)
        .unwrap_or(10.0)
        .max(1.0);
    Duration::from_secs_f64(minutes * 60.0)
}

/// `brew upgrade [name]` with progress events and an inactivity timeout.
pub async fn upgrade(
    state: &AppState,
    name: Option<&str>,
    emit: Emit<'_>,
) -> Result<BrewOutput, BrewFailure> {
    let target = name.unwrap_or("all");
    let mut args = vec!["upgrade".to_owned()];
    if let Some(n) = name {
        match validate::package_name(n) {
            Ok(n) => args.push(n.to_owned()),
            Err(e) => {
                log_action(state, "upgrade", target, false, Some(&e.error));
                return Err(e);
            }
        }
    }
    let res = run(
        &state.brew_path(),
        &args,
        Some(upgrade_timeout(state)),
        |s, text| {
            emit(EV_UPGRADE_PROGRESS, json!({ "line": text }));
            if s == Stream::Stdout
                && let Some(pkg) = parse_upgrading(text)
            {
                emit(EV_UPGRADE_CURRENT, json!({ "package": pkg }));
            }
        },
    )
    .await;
    state.cache.clear();
    match &res {
        Ok(_) => log_action(state, "upgrade", target, true, None),
        Err(e) => log_action(state, "upgrade", target, false, Some(&e.error)),
    }
    res.map(|r| BrewOutput::ok(r.output, String::new()))
}

/// `brew update`, streaming output as `brew:progress`.
pub async fn update(state: &AppState, emit: Emit<'_>) -> Result<BrewOutput, BrewFailure> {
    let res = run(
        &state.brew_path(),
        &["update".to_owned()],
        None,
        |_, text| {
            emit(EV_PROGRESS, json!(text));
        },
    )
    .await;
    state.cache.clear();
    match &res {
        Ok(_) => {
            state.store.set("lastUpdate", json!(now_iso()));
            log_action(state, "update", "brew", true, None);
        }
        Err(e) => log_action(state, "update", "brew", false, Some(&e.error)),
    }
    res
}

pub async fn leaves(state: &AppState) -> Value {
    match exec(state, "leaves", &[], None).await {
        Ok(r) => json!({ "success": true, "packages": lines(&r.output) }),
        Err(e) => json!({ "success": false, "packages": [], "error": e.error }),
    }
}

pub async fn services_list(state: &AppState) -> Vec<Value> {
    match exec(state, "services", &["list"], None).await {
        Ok(r) => r
            .output
            .split('\n')
            .filter(|l| !l.trim().is_empty())
            .filter_map(parse_service_line)
            .collect(),
        Err(_) => vec![],
    }
}

pub async fn services_action(state: &AppState, action: &str, name: &str) -> Value {
    if !["start", "stop", "restart"].contains(&action) {
        return json!({ "success": false, "error": "Invalid action" });
    }
    let name = match validate::package_name(name) {
        Ok(n) => n,
        Err(e) => return json!({ "success": false, "error": e.error }),
    };
    match exec(state, "services", &[action, name], None).await {
        Ok(r) => json!({ "success": true, "output": r.output }),
        Err(e) => json!({ "success": false, "error": e.error }),
    }
}

pub async fn deps_tree(state: &AppState, formula: &str) -> Value {
    let formula = match validate::package_name(formula) {
        Ok(n) => n,
        Err(e) => return json!({ "success": false, "error": e.error }),
    };
    match exec(state, "deps", &["--tree", formula], None).await {
        Ok(r) => json!({ "success": true, "tree": r.output }),
        Err(e) => json!({ "success": false, "error": e.error }),
    }
}

pub async fn deps_graph(state: &AppState, packages: &[String]) -> Value {
    let mut trees = Vec::new();
    for pkg in packages {
        let r = match validate::package_name(pkg) {
            Ok(p) => exec(state, "deps", &["--tree", p], None).await,
            Err(e) => Err(e),
        };
        trees.push(match r {
            Ok(r) => json!({ "package": pkg, "tree": r.output, "success": true }),
            Err(e) => json!({ "package": pkg, "tree": "", "success": false, "error": e.error }),
        });
    }
    json!({ "success": true, "trees": trees })
}

pub async fn brewfile_export(state: &AppState) -> Value {
    let f = exec(state, "list", &["--formula"], None).await;
    let c = exec(state, "list", &["--cask"], None).await;
    match (f, c) {
        (Ok(f), Ok(c)) => {
            let split = |s: &str| -> Vec<String> {
                s.split('\n')
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            json!({ "success": true, "content": brewfile::render(&split(&f.output), &split(&c.output)) })
        }
        (Err(e), _) | (_, Err(e)) => json!({ "success": false, "error": e.error }),
    }
}

pub async fn brewfile_import(state: &AppState, content: &str, dry_run: bool) -> Value {
    let to_install = brewfile::parse(content);
    if dry_run {
        return json!({ "success": true, "toInstall": to_install });
    }
    let mut results = Vec::new();
    for pkg in &to_install {
        let r = match validate::package_name(&pkg.name) {
            Err(e) => Err(e),
            Ok(name) => {
                let args: Vec<&str> = if pkg.kind == "cask" {
                    vec!["--cask", name]
                } else {
                    vec![name]
                };
                exec(state, "install", &args, None).await
            }
        };
        results.push(match r {
            Ok(_) => json!({ "pkg": pkg, "success": true }),
            Err(e) => json!({ "pkg": pkg, "success": false, "error": e.error }),
        });
    }
    state.cache.clear();
    json!({ "success": true, "results": results })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_name_rules() {
        assert_eq!(tap_name("kotuke/tap").unwrap(), "kotuke/tap");
        for bad in ["", "foo", "a/b/c", "/b", "a/", "--all", "a/../b"] {
            assert!(tap_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn parses_service_lines() {
        let v = parse_service_line(
            "postgresql@16 started alice /Users/alice/Library/LaunchAgents/x.plist",
        )
        .unwrap();
        assert_eq!(v["name"], "postgresql@16");
        assert_eq!(v["status"], "started");
        assert_eq!(v["user"], "alice");
        assert_eq!(v["plist"], "/Users/alice/Library/LaunchAgents/x.plist");
        // two-field row falls back to wide-space split
        let v = parse_service_line("unbound  none").unwrap();
        assert_eq!(v["name"], "unbound");
        assert_eq!(v["status"], "none");
        assert!(v.get("user").is_none());
        assert!(parse_service_line("lonely").is_none());
    }

    #[test]
    fn parses_upgrading_lines() {
        assert_eq!(
            parse_upgrading("==> Upgrading wget 1.0 -> 1.1\n").as_deref(),
            Some("wget")
        );
        assert_eq!(
            parse_upgrading("Upgrading node@20 20.1 -> 20.2").as_deref(),
            Some("node@20")
        );
        assert_eq!(
            parse_upgrading("==> Upgrading 1/23 something").as_deref(),
            None
        );
        assert_eq!(parse_upgrading("==> Downloading foo").as_deref(), None);
        assert_eq!(parse_upgrading("Upgradingfoo bar"), None);
    }

    #[test]
    fn parses_outdated_variants() {
        let v2 = r#"{"formulae":[{"name":"a"}],"casks":[{"name":"b"}]}"#;
        let p = parse_outdated(v2);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0]["type"], "formula");
        assert_eq!(p[1]["type"], "cask");
        assert_eq!(parse_outdated(r#"[{"name":"x"}]"#).len(), 1);
        let plain = parse_outdated("foo\nbar\n");
        assert_eq!(plain[0]["name"], "foo");
        assert!(plain[0]["current_version"].is_null());
        assert!(parse_outdated("  \n").is_empty());
    }

    #[test]
    fn line_splitting() {
        assert_eq!(lines("a\r\n b \n\n c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn detect_prefers_saved_then_candidates_then_which() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("saved-brew");
        let cand = dir.path().join("cand-brew");
        std::fs::write(&saved, "").unwrap();
        std::fs::write(&cand, "").unwrap();
        let s = saved.to_str().unwrap();
        let c = cand.to_str().unwrap();
        assert_eq!(
            detect_brew_path_in(Some(s), &[c], || None).as_deref(),
            Some(s)
        );
        assert_eq!(
            detect_brew_path_in(Some("/nope"), &[c], || None).as_deref(),
            Some(c)
        );
        assert_eq!(
            detect_brew_path_in(None, &["/nope"], || Some(s.to_owned())).as_deref(),
            Some(s)
        );
        assert_eq!(detect_brew_path_in(None, &["/nope"], || None), None);
    }
}
