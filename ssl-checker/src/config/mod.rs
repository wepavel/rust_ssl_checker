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

#[derive(Clone, Deserialize)]
pub struct MailConfig {
    pub host: String,
    pub port: u16,
    pub login: String,
    pub password: String,
    #[serde(default = "MailConfig::default_sender")]
    pub sender: String,
    #[serde(default)]
    pub use_tls: bool,
    #[serde(default)]
    pub use_ssl: bool,
    #[serde(default = "MailConfig::default_timeout")]
    pub timeout: u64,
    #[serde(default)]
    pub recipients: Vec<String>,
}

impl MailConfig {
    fn default_sender() -> String {
        "SSL Checker".to_string()
    }

    fn default_timeout() -> u64 {
        60
    }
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
    Mail(MailConfig),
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
    fn mail_notifier_parses_with_defaults() -> Result<()> {
        let config: ServiceConfig = Config::builder()
            .add_source(File::from_str(
                "check_interval_hours: 1\n\
                 notifiers:\n  mail:\n    host: smtp.yandex.ru\n    port: 587\n    login: test@yandex.ru\n    password: pass\n    use_tls: true\n    recipients: [a@yandex.ru, b@yandex.ru]\n\
                 sources: {}",
                FileFormat::Yaml,
            ))
            .build()?
            .try_deserialize()?;

        match &config.notifiers["mail"] {
            NotifierConfig::Mail(mail) => {
                assert_eq!(mail.port, 587);
                assert!(mail.use_tls);
                assert!(!mail.use_ssl);
                assert_eq!(mail.timeout, 60);
                assert_eq!(mail.sender, "SSL Checker");
                assert_eq!(mail.recipients.len(), 2);
            }
            _ => panic!("mail должен разбираться как NotifierConfig::Mail"),
        }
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
