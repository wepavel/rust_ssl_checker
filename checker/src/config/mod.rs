use std::{
    collections::HashMap,
    env,
    time::{Duration, Instant},
};

use base::config::LogConfig;
use base::prelude::anyhow::{Context, Result};
use config::{Config, Environment, File};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum SourceConfig {
    FileConfig {
        filename: String,
    },
    SelectelConfig {
        account_id: String,
        password: String,
        project_name: String,
        user: String,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum NotifierConfig {
    Telegram {
        bot_token: String,
        chat_id: String,
        #[serde(default = "NotifierConfig::default_retries")]
        retries: u32,
    },
    Console,
}

impl NotifierConfig {
    fn default_retries() -> u32 {
        5
    }
}

#[derive(Deserialize)]
pub struct ServiceConfig {
    #[serde(default)]
    pub log_config: LogConfig,
    check_interval_hours: u64,
    pub notifiers: HashMap<String, NotifierConfig>,
    pub sources: HashMap<String, SourceConfig>,
    #[serde(default = "ServiceConfig::default_alarm_days")]
    pub alarm_days: i64,
    #[serde(default = "ServiceConfig::default_alarm_days")]
    pub ssl_alarm_days: i64,
}

impl ServiceConfig {
    pub fn load() -> Result<Self> {
        let path = env::var("CONFIG_PATH").unwrap_or_else(|_| "config.yml".to_string());

        Config::builder()
            .add_source(File::with_name(&path).required(false))
            .add_source(Environment::with_prefix("APP").separator("."))
            .build()
            .and_then(Config::try_deserialize)
            .with_context(|| format!("Ошибка загрузки конфигурации ({path})"))
    }

    pub fn check_interval(&self) -> Result<Duration> {
        self.check_interval_hours
            .checked_mul(3600)
            .filter(|seconds| *seconds > 0)
            .map(Duration::from_secs)
            .filter(|interval| Instant::now().checked_add(*interval).is_some())
            .context("check_interval_hours должен задавать положительный интервал без переполнения")
    }

    fn default_alarm_days() -> i64 {
        7
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::FileFormat;

    #[test]
    fn template_loads_with_expected_defaults() -> Result<()> {
        let config: ServiceConfig = Config::builder()
            .add_source(File::from_str(
                include_str!("../../../config.template.yml"),
                FileFormat::Yaml,
            ))
            .build()?
            .try_deserialize()?;

        assert_eq!(config.log_config.log_level, "info");
        assert!(config.log_config.use_color);
        assert!(config.log_config.log_file.is_none());
        assert!(config.log_config.extra_directives.is_empty());
        assert_eq!(config.check_interval()?, Duration::from_secs(24 * 3600));
        assert!(matches!(config.notifiers["console"], NotifierConfig::Console));
        assert!(matches!(
            config.notifiers["telegram"],
            NotifierConfig::Telegram { retries: 5, .. }
        ));
        Ok(())
    }

    #[test]
    fn rejects_zero_and_overflowing_intervals() -> Result<()> {
        let mut config: ServiceConfig = Config::builder()
            .add_source(File::from_str(
                "check_interval_hours: 0\nnotifiers: {}\nsources: {}",
                FileFormat::Yaml,
            ))
            .build()?
            .try_deserialize()?;
        assert!(config.check_interval().is_err());
        config.check_interval_hours = u64::MAX;
        assert!(config.check_interval().is_err());
        Ok(())
    }
}
