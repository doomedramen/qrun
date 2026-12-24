//! Group limits from `~/.config/agentq/config.toml`:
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

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let value: toml::Table = text.parse().map_err(|e| format!("bad config: {e}"))?;
        let mut groups = BTreeMap::new();
        if let Some(t) = value.get("groups").and_then(|v| v.as_table()) {
            for (k, v) in t {
                let n = v
                    .as_integer()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| format!("bad config: group {k} needs an integer limit >= 1"))?;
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
    match std::env::var_os("AGENTQ_CONFIG") {
        Some(p) => PathBuf::from(p),
        None => home().join(".config/agentq/config.toml"),
    }
}

/// Cache directory (`AGENTQ_HOME` or `~/.cache/agentq`).
pub fn cache_dir() -> PathBuf {
    match std::env::var_os("AGENTQ_HOME") {
        Some(p) => PathBuf::from(p),
        None => home().join(".cache/agentq"),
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
}
