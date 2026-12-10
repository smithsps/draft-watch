use anyhow::Result;
use dirs::{config_dir, data_local_dir};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Config {
    /// Full URL to POST completed sessions to, e.g. https://mysite.com/api/sessions
    pub upload_url: Option<String>,
    /// Sent as X-Api-Key header if set
    pub upload_api_key: Option<String>,
    /// Override League install directory (auto-detected if unset)
    pub league_path: Option<String>,
}

impl Config {
    pub fn load() -> Self {
        match Self::try_load() {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Could not load config: {e}. Using defaults.");
                Self::default()
            }
        }
    }

    fn try_load() -> Result<Self> {
        let current = Self::read(&config_path())?;
        // Releases up to 0.2.5 kept the config in %APPDATA% (Roaming).
        let legacy = Self::read(&legacy_config_path()).unwrap_or_else(|e| {
            tracing::warn!("Ignoring old config: {e}");
            None
        });
        match (current, legacy) {
            (Some(current), Some(legacy)) => Ok(current.or(legacy)),
            (Some(config), None) | (None, Some(config)) => Ok(config),
            (None, None) => {
                let defaults = Self::default();
                defaults.save_if_missing()?;
                Ok(defaults)
            }
        }
    }

    fn read(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        Ok(Some(toml::from_str(&fs::read_to_string(path)?)?))
    }

    // Fills unset fields from `fallback`.
    fn or(self, fallback: Self) -> Self {
        Self {
            upload_url: self.upload_url.or(fallback.upload_url),
            upload_api_key: self.upload_api_key.or(fallback.upload_api_key),
            league_path: self.league_path.or(fallback.league_path),
        }
    }

    fn save_if_missing(&self) -> Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = format!(
            "# DraftWatch config\n\
             # upload_url = \"https://your-site.com/api/sessions\"\n\
             # upload_api_key = \"your-key\"\n\
             # league_path = \"C:\\\\Riot Games\\\\League of Legends\"\n"
        );
        fs::write(&path, text)?;
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, toml::to_string(self)?)?;
        Ok(())
    }
}

pub fn config_path() -> PathBuf {
    config_in(data_local_dir())
}

fn legacy_config_path() -> PathBuf {
    config_in(config_dir())
}

fn config_in(base: Option<PathBuf>) -> PathBuf {
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("DraftWatch")
        .join("config.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_config_wins_and_legacy_fills_gaps() {
        let current = Config {
            upload_url: Some("new".into()),
            ..Default::default()
        };
        let legacy = Config {
            upload_url: Some("old".into()),
            league_path: Some("path".into()),
            ..Default::default()
        };
        let merged = current.or(legacy);
        assert_eq!(merged.upload_url.as_deref(), Some("new"));
        assert_eq!(merged.league_path.as_deref(), Some("path"));
        assert_eq!(merged.upload_api_key, None);
    }
}

