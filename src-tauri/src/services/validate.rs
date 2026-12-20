//! Input validation for everything the frontend can hand to the brew process.
//!
//! brew is always spawned directly (never through a shell), so metacharacters
//! cannot inject commands. These checks additionally stop *option injection*
//! (a "package name" such as `--cask` or `-s`) and path tricks.

use crate::errors::BrewFailure;

/// Subcommands the generic `brew_execute` command may run. Install, uninstall,
/// upgrade, update, search, info, services and deps have dedicated commands.
pub const EXECUTE_ALLOWED: &[&str] = &[
    "link",
    "unlink",
    "pin",
    "unpin",
    "cleanup",
    "doctor",
    "autoremove",
    "config",
    "list",
    "leaves",
    "outdated",
    "--version",
];

pub fn package_name(name: &str) -> Result<&str, BrewFailure> {
    let valid = !name.is_empty()
        && name.len() <= 200
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '@' | '+' | '.' | '_' | '/' | '-'))
        && !name.contains("..");
    if valid {
        Ok(name)
    } else {
        Err(BrewFailure::invalid(format!(
            "Invalid package name: {name:?}"
        )))
    }
}

pub fn search_query(query: &str) -> Result<&str, BrewFailure> {
    let q = query.trim();
    if q.is_empty() || q.len() > 200 || q.starts_with('-') || q.chars().any(char::is_control) {
        return Err(BrewFailure::invalid("Invalid search query"));
    }
    Ok(q)
}

fn is_flag(arg: &str) -> bool {
    let body = if let Some(rest) = arg.strip_prefix("--") {
        rest
    } else if let Some(rest) = arg.strip_prefix('-') {
        rest
    } else {
        return false;
    };
    let (name, value) = match body.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (body, None),
    };
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && value.is_none_or(|v| {
            !v.is_empty()
                && v.chars().all(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | '/' | ',')
                })
        })
}

/// Validate a `brew_execute` request: allow-listed subcommand, and every
/// argument is either a well-formed flag or a valid package name.
pub fn execute_command(command: &str, args: &[String]) -> Result<(), BrewFailure> {
    if !EXECUTE_ALLOWED.contains(&command) {
        return Err(BrewFailure::invalid(format!(
            "Command not permitted: {command:?}"
        )));
    }
    for a in args {
        if !(is_flag(a) || package_name(a).is_ok()) {
            return Err(BrewFailure::invalid(format!("Invalid argument: {a:?}")));
        }
    }
    Ok(())
}

/// `brewPath` must be an absolute path to a binary literally named `brew`, so a
/// compromised webview cannot repoint the app at an arbitrary executable.
pub fn brew_path(path: &str) -> Result<&str, String> {
    let p = std::path::Path::new(path);
    if p.is_absolute()
        && p.file_name().is_some_and(|f| f == "brew")
        && !path.contains("..")
        && !path.chars().any(char::is_control)
    {
        Ok(path)
    } else {
        Err("brewPath must be an absolute path to a binary named 'brew'".into())
    }
}

/// Settings keys: short, simple identifiers only. `logs` is app-managed.
pub fn settings_key(key: &str) -> Result<&str, String> {
    let ok = !key.is_empty()
        && key.len() <= 64
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if !ok {
        return Err(format!("Invalid settings key: {key:?}"));
    }
    if key == "logs" {
        return Err("The 'logs' setting is managed by the app".into());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_package_names() {
        for n in [
            "wget",
            "node@20",
            "g++",
            "homebrew/cask/firefox",
            "7zip",
            "python@3.12",
        ] {
            assert!(package_name(n).is_ok(), "{n}");
        }
    }

    #[test]
    fn rejects_injection_and_option_names() {
        for n in [
            "",
            "--cask",
            "-s",
            "a b",
            "a;rm -rf /",
            "$(id)",
            "`id`",
            "a|b",
            "a&&b",
            "../x",
            "a/../b",
            "foo\nbar",
            "-",
            "/etc/passwd",
        ] {
            assert!(package_name(n).is_err(), "{n:?}");
        }
        assert!(package_name(&"a".repeat(201)).is_err());
    }

    #[test]
    fn search_query_rules() {
        assert!(search_query("node").is_ok());
        assert!(search_query("/^py.*/").is_ok());
        assert!(search_query("two words").is_ok());
        assert!(search_query("--help").is_err());
        assert!(search_query("  ").is_err());
        assert!(search_query("a\u{0}b").is_err());
    }

    #[test]
    fn execute_allowlist_and_args() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(execute_command("link", &a(&["--overwrite", "node"])).is_ok());
        assert!(execute_command("cleanup", &a(&["--prune=all"])).is_ok());
        assert!(execute_command("install", &a(&["x"])).is_err());
        assert!(execute_command("ruby", &a(&["-e", "x"])).is_err());
        assert!(execute_command("link", &a(&["--overwrite", "a;b"])).is_err());
        assert!(execute_command("link", &a(&["--Overwrite"])).is_err());
        assert!(execute_command("link", &a(&["--x=$(id)"])).is_err());
    }

    #[test]
    fn brew_path_rules() {
        assert!(brew_path("/opt/homebrew/bin/brew").is_ok());
        assert!(brew_path("/usr/local/bin/brew").is_ok());
        assert!(brew_path("brew").is_err());
        assert!(brew_path("/bin/sh").is_err());
        assert!(brew_path("/opt/../bin/brew").is_err());
    }

    #[test]
    fn settings_key_rules() {
        assert!(settings_key("theme").is_ok());
        assert!(settings_key("upgradeTimeoutMinutes").is_ok());
        assert!(settings_key("logs").is_err());
        assert!(settings_key("a.b").is_err());
        assert!(settings_key("").is_err());
        assert!(settings_key("__proto__").is_ok()); // plain JSON map key; harmless in Rust
    }
}
