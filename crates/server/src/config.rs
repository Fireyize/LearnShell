//! Server settings, read from environment variables.

use std::{net::SocketAddr, path::PathBuf};

/// Local-only by default. Containers set `LEARNSHELL_ADDR=0.0.0.0:4580` to serve the network.
const DEFAULT_ADDR: &str = "127.0.0.1:4580";
const DEFAULT_DATA_DIR: &str = "data";
/// Long enough that guessing is hopeless; `openssl rand -hex 32` gives 64 characters.
const MIN_KEY_LEN: usize = 32;

#[derive(Debug, Clone)]
pub struct Config {
    pub addr: SocketAddr,
    /// Holds the database and every file the server keeps.
    pub data_dir: PathBuf,
    /// Required from every client, except on a loopback address where only this computer can connect.
    pub access_key: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("LEARNSHELL_ADDR is not an address like 0.0.0.0:4580: {0}")]
    Addr(#[from] std::net::AddrParseError),
    #[error("LEARNSHELL_ACCESS_KEY is required when the server listens beyond this computer ({0})")]
    MissingKey(SocketAddr),
    #[error("LEARNSHELL_ACCESS_KEY must be at least {MIN_KEY_LEN} characters")]
    ShortKey,
}

impl Config {
    /// Reads the settings from the process environment.
    ///
    /// # Errors
    /// If a setting is malformed, or the server would be reachable from the network without a key.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let addr: SocketAddr = var("LEARNSHELL_ADDR")
            .as_deref()
            .unwrap_or(DEFAULT_ADDR)
            .parse()?;
        let data_dir =
            var("LEARNSHELL_DATA").map_or_else(|| DEFAULT_DATA_DIR.into(), PathBuf::from);
        let access_key = var("LEARNSHELL_ACCESS_KEY").filter(|key| !key.is_empty());

        match &access_key {
            None if !addr.ip().is_loopback() => return Err(ConfigError::MissingKey(addr)),
            Some(key) if key.len() < MIN_KEY_LEN => return Err(ConfigError::ShortKey),
            _ => {}
        }
        Ok(Self {
            addr,
            data_dir,
            access_key,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError};

    fn config(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn defaults_to_local_without_key() {
        let config = config(&[]).unwrap();
        assert!(config.addr.ip().is_loopback());
        assert!(config.access_key.is_none());
    }

    #[test]
    fn network_address_needs_a_key() {
        assert!(matches!(
            config(&[("LEARNSHELL_ADDR", "0.0.0.0:4580")]),
            Err(ConfigError::MissingKey(_))
        ));
        let key = "k".repeat(32);
        assert!(
            config(&[
                ("LEARNSHELL_ADDR", "0.0.0.0:4580"),
                ("LEARNSHELL_ACCESS_KEY", &key)
            ])
            .is_ok()
        );
    }

    #[test]
    fn short_key_is_rejected() {
        assert!(matches!(
            config(&[("LEARNSHELL_ACCESS_KEY", "1234")]),
            Err(ConfigError::ShortKey)
        ));
    }
}
