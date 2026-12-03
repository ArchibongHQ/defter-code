//! Fail-closed no-key rule (driver-protocol contract §6.5, frozen).
//!
//! `defter --driver` MUST refuse to start if a provider key is
//! configured for the driver process. The point of driver mode is that
//! there is no language model inside it; a configured key means the
//! process is not in the mode it claims. There is no override flag
//! for this rule in v1.
//!
//! The check, in order, at startup before any protocol I/O:
//!
//! 1. Environment: `DEFTER_API_KEY` set and non-empty → refuse. Any
//!    environment variable matching `*_API_KEY` set and non-empty →
//!    refuse.
//! 2. Config file: any `[providers.*]` entry carrying an `api_key` /
//!    `api_key_env` value that resolves to a non-empty key for this
//!    process → refuse. (The schema forbids keys in the file at all,
//!    so any key found here is already a config violation; the driver
//!    check treats it as a refusal, not a warning.)
//!
//! On refusal the caller prints one line to stderr
//! (`driver mode refuses to start: provider key configured (<source>)`),
//! exits with code 3, and writes NOTHING to stdout.
//!
//! No LLM client is linked into the driver path at all — this module
//! only *detects* keys; it never reads a key value into a client, and
//! the refusal message never contains a key value, only its source.

use std::path::{Path, PathBuf};

/// Key-like TOML field names whose non-empty string value is a
/// configured key. `api_key_env` is handled separately (it names a
/// variable; the refusal fires only when that variable resolves to a
/// non-empty value).
const KEY_LIKE_SUBSTRINGS: &[&str] =
    &["api_key", "apikey", "token", "secret", "password", "bearer"];

/// Run the fail-closed check. `config_paths` are the config files to
/// scan (missing files are skipped). Returns `Err(source)` naming
/// where the key was found — never the key itself.
pub fn check_fail_closed(config_paths: &[PathBuf]) -> Result<(), String> {
    // 1. Environment.
    for (name, value) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if (name == "DEFTER_API_KEY" || name.ends_with("_API_KEY"))
            && !value.to_string_lossy().trim().is_empty()
        {
            return Err(format!("environment variable {name} is set"));
        }
    }
    // 2. Config files.
    for path in config_paths {
        if path.is_file() {
            check_config_file(path)?;
        }
    }
    Ok(())
}

fn check_config_file(path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read config {}: {e}", path.display()))?;
    // `toml::from_str` parses a full document; `str::parse::<Value>`
    // would try to read the text as a single TOML value.
    let value: toml::Value = toml::from_str(&text).map_err(|e| {
        format!(
            "cannot verify config {} contains no provider key (TOML parse error: {e})",
            path.display()
        )
    })?;
    scan_toml(&value, path)
}

fn scan_toml(value: &toml::Value, path: &Path) -> Result<(), String> {
    match value {
        toml::Value::Table(table) => {
            for (key, val) in table {
                let lower = key.to_ascii_lowercase();
                if lower == "api_key_env" {
                    // Holds a variable NAME, not a value: refuse only
                    // when the named variable resolves to a non-empty
                    // key for this process.
                    if let Some(var_name) = val.as_str()
                        && let Ok(resolved) = std::env::var(var_name)
                        && !resolved.trim().is_empty()
                    {
                        return Err(format!(
                            "config {} names key variable {var_name} which is set",
                            path.display()
                        ));
                    }
                    continue;
                }
                if KEY_LIKE_SUBSTRINGS.iter().any(|n| lower.contains(n))
                    && let Some(text) = val.as_str()
                    && !text.trim().is_empty()
                {
                    return Err(format!(
                        "config {} sets key-like field {key}",
                        path.display()
                    ));
                }
                scan_toml(val, path)?;
            }
            Ok(())
        }
        toml::Value::Array(items) => {
            for item in items {
                scan_toml(item, path)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Run `check_fail_closed` with exactly the given env vars set
    /// (all other `*_API_KEY` vars removed) and no config files.
    /// Env mutation is process-global, so these tests are serialised
    /// with a mutex.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_env(
        vars: &[(&str, &str)],
        f: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let _guard = ENV_LOCK.lock().unwrap();
        let saved: Vec<(String, Option<std::ffi::OsString>)> = std::env::vars_os()
            .filter_map(|(k, _)| {
                let k = k.to_string_lossy().into_owned();
                if k.ends_with("_API_KEY") {
                    Some((k.clone(), std::env::var_os(&k)))
                } else {
                    None
                }
            })
            .collect();
        for (k, _) in &saved {
            unsafe { std::env::remove_var(k) };
        }
        for (k, v) in vars {
            unsafe { std::env::set_var(k, v) };
        }
        let out = f();
        for (k, _) in vars {
            unsafe { std::env::remove_var(k) };
        }
        for (k, v) in saved {
            match v {
                Some(v) => unsafe { std::env::set_var(&k, v) },
                None => unsafe { std::env::remove_var(&k) },
            }
        }
        out
    }

    #[test]
    fn refuses_when_defter_api_key_is_set() {
        let err = with_env(&[("DEFTER_API_KEY", "sk-test")], || check_fail_closed(&[]));
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("DEFTER_API_KEY"));
    }

    #[test]
    fn refuses_when_any_api_key_var_is_set() {
        let err = with_env(&[("SOME_PROVIDER_API_KEY", "x")], || check_fail_closed(&[]));
        assert!(err.is_err());
        // An empty value does not count as configured.
        let ok = with_env(&[("SOME_PROVIDER_API_KEY", "")], || check_fail_closed(&[]));
        assert!(ok.is_ok());
    }

    #[test]
    fn allows_unrelated_env_vars() {
        let ok = with_env(&[("BRAVE_API_URL", "https://x"), ("HOME", "/tmp")], || {
            check_fail_closed(&[])
        });
        assert!(ok.is_ok());
    }

    #[test]
    fn refuses_key_in_config_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(
                f,
                "[providers.meta]\nbase_url = \"https://api.example.test/v1\"\nmodel = \"m\"\nsurface = \"responses\"\napi_key = \"sk-live-key\"\n"
            )
            .unwrap();
        }
        // Clean env (no *_API_KEY set) so the refusal must come from
        // the config file, not the environment.
        let err = with_env(&[], || check_fail_closed(std::slice::from_ref(&path)));
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("api_key"));
    }

    #[test]
    fn config_api_key_env_refuses_only_when_it_resolves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(
                f,
                "[providers.meta]\nbase_url = \"https://api.example.test/v1\"\nmodel = \"m\"\nsurface = \"responses\"\napi_key_env = \"DEFTER_API_KEY\"\n"
            )
            .unwrap();
        }
        // Unset: the example config shape is fine.
        let ok = with_env(&[], || check_fail_closed(std::slice::from_ref(&path)));
        assert!(ok.is_ok(), "{ok:?}");
        // Set: refuse (and the env scan would refuse first anyway).
        let err = with_env(&[("DEFTER_API_KEY", "sk-test")], || {
            check_fail_closed(std::slice::from_ref(&path))
        });
        assert!(err.is_err());
    }

    #[test]
    fn missing_config_file_is_skipped() {
        let ok = check_fail_closed(&[PathBuf::from("/definitely/not/here/config.toml")]);
        assert!(ok.is_ok());
    }

    #[test]
    fn unparseable_config_is_a_refusal_not_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "this is [ not valid toml").unwrap();
        let err = check_fail_closed(std::slice::from_ref(&path));
        assert!(err.is_err());
    }
}
