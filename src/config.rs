//! Group limits from `~/.config/qrun/config.toml`:
//!
//! ```toml
//! [groups]
//! gpu = 1
//! cpu = 2
//! ```
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const DEFAULT_GROUP: &str = "heavy";

#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub groups: BTreeMap<String, u32>,
}

/// A config error as one line. TOML's reasons and quoted group names can hold line breaks.
fn bad_config(reason: &str) -> String {
    let parts: Vec<&str> = reason
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    format!("qrun: bad config: {}", parts.join(", "))
}

fn syntax_error(text: &str, e: &toml::de::Error) -> String {
    match e.span().and_then(|s| text.get(..s.start)) {
        Some(before) => {
            let line = before.matches('\n').count() + 1;
            bad_config(&format!("line {line}: {}", e.message()))
        }
        None => bad_config(e.message()),
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let value: toml::Table = text.parse().map_err(|e| syntax_error(text, &e))?;
        let mut groups = BTreeMap::new();
        if let Some(t) = value.get("groups").and_then(|v| v.as_table()) {
            for (k, v) in t {
                let n = v
                    .as_integer()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| bad_config(&format!("group {k} needs an integer limit >= 1")))?;
                groups.insert(k.clone(), n as u32);
            }
        }
        Ok(Config { groups })
    }

    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(config_path()) {
            Ok(t) => Config::parse(&t),
            Err(_) => Ok(Config::default()),
        }
    }

    /// Parallel limit for a group: configured, else 1.
    pub fn limit(&self, group: &str) -> u32 {
        self.groups.get(group).copied().unwrap_or(1)
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

pub fn config_path() -> PathBuf {
    match std::env::var_os("QRUN_CONFIG") {
        Some(p) => PathBuf::from(p),
        None => home().join(".config/qrun/config.toml"),
    }
}

/// Cache directory (`QRUN_HOME` or `~/.cache/qrun`).
pub fn cache_dir() -> PathBuf {
    match std::env::var_os("QRUN_HOME") {
        Some(p) => PathBuf::from(p),
        None => home().join(".cache/qrun"),
    }
}

pub fn log_dir() -> PathBuf {
    cache_dir().join("logs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groups() {
        let c = Config::parse("[groups]\ngpu = 1\ncpu = 2\n").unwrap();
        assert_eq!(c.limit("cpu"), 2);
        assert_eq!(c.limit("gpu"), 1);
        assert_eq!(c.limit("other"), 1);
    }

    #[test]
    fn rejects_bad_limit() {
        assert!(Config::parse("[groups]\ngpu = 0\n").is_err());
        assert!(Config::parse("[groups]\ngpu = \"x\"\n").is_err());
    }

    #[test]
    fn errors_are_one_line() {
        assert_eq!(
            Config::parse("[groups]\ngpu = = 1\n").unwrap_err(),
            "qrun: bad config: line 2: invalid string, expected `\"`, `'`"
        );
        assert_eq!(
            Config::parse("[groups]\n\"a\\nb\" = 0\n").unwrap_err(),
            "qrun: bad config: group a, b needs an integer limit >= 1"
        );
    }
}
