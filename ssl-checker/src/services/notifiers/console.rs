use super::BaseNotifierTrait;
use async_trait::async_trait;
use base::prelude::{
    anyhow::{self, Result},
    serde_json::Value,
    tracing,
};

use ssl_checker_macros::Service;

#[derive(Service)]
pub struct ConsoleNotifierService {
    ssl_entries: Vec<Value>,
    domain_entries: Vec<Value>,
    errors: Vec<String>,
}

impl ConsoleNotifierService {
    pub fn new() -> Self {
        Self { ssl_entries: Vec::new(), domain_entries: Vec::new(), errors: Vec::new() }
    }

    /// Оформляет ошибку пунктом списка, продолжения строк — с отступом.
    fn format_error(error: &str) -> String {
        let mut lines = error.lines();
        let first = lines.next().unwrap_or_default();
        let nested: String = lines.map(|line| format!("\n  {line}")).collect();
        format!("- {first}{nested}")
    }

    fn format_ssl_entries(&self) -> Vec<String> {
        let mut messages = Vec::new();

        for entry in &self.ssl_entries {
            let result: Result<String> = (|| {
                // Извлекаем данные из JSON
                let serial = entry
                    .get("info")
                    .and_then(|v| v.get("serial"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("Missing serial"))?;

                let issuer = entry
                    .get("info")
                    .and_then(|v| v.get("issuer"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("Missing issuer"))?;

                let hostname = entry
                    .get("hostname")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("Missing hostname"))?;

                let days = entry
                    .get("days")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| anyhow::anyhow!("Missing days"))?
                    as i32;

                let day_word = self.format_days(days);

                let more_info = entry
                    .get("more")
                    .and_then(|v| v.as_str())
                    .map(|m| format!(" (+{})", m))
                    .unwrap_or_default();

                let msg = if days >= 0 {
                    format!(
                        "- Сертификат {} ({}) истекает через: {} {} для {}{}",
                        serial, issuer, days, day_word, hostname, more_info
                    )
                } else {
                    format!(
                        "- Сертификат {} ({}) истёк: {} {} назад для {}{}",
                        serial,
                        issuer,
                        days.abs(),
                        day_word,
                        hostname,
                        more_info
                    )
                };

                Ok(msg)
            })();

            match result {
                Ok(msg) => messages.push(msg),
                Err(error) => {
                    tracing::error!(dcl = Self::dcl, %error, "Ошибка форматирования SSL-записи")
                }
            }
        }

        messages
    }

    fn format_domain_entries(&self) -> Vec<String> {
        let mut messages = Vec::new();

        for entry in &self.domain_entries {
            let result: Result<String> = (|| {
                let hostname = entry
                    .get("hostname")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("Missing hostname"))?;

                let days = entry
                    .get("days")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| anyhow::anyhow!("Missing days"))?
                    as i32;

                let day_word = self.format_days(days);

                let msg = if days >= 0 {
                    format!("- Домен {} истекает через {} {}", hostname, days, day_word)
                } else {
                    format!("- Домен истёк: {} {} назад", days.abs(), day_word)
                };

                Ok(msg)
            })();

            match result {
                Ok(msg) => messages.push(msg),
                Err(error) => {
                    tracing::error!(dcl = Self::dcl, %error, "Ошибка форматирования записи домена")
                }
            }
        }

        messages
    }
}

#[async_trait]
impl BaseNotifierTrait for ConsoleNotifierService {
    async fn ssl_expiration(&mut self, entry: &Value) {
        self.ssl_entries.push(entry.clone());
    }
    async fn exception(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
    }
    async fn expiration(&mut self, entry: &Value) {
        self.domain_entries.push(entry.clone());
    }

    async fn commit(&self) -> Result<()> {
        let ssl_messages = self.format_ssl_entries();
        let domain_messages = self.format_domain_entries();

        if ssl_messages.is_empty() && domain_messages.is_empty() && self.errors.is_empty()
        {
            tracing::warn!(dcl = Self::dcl, "Отсутствуют сообщения для отправки");
            return Ok(());
        }

        if !ssl_messages.is_empty() {
            tracing::warn!(
                dcl = Self::dcl,
                "Срок действия SSL‑сертификатов истекает:\n{}",
                ssl_messages.join("\n")
            );
        }

        if !domain_messages.is_empty() {
            tracing::warn!(
                dcl = Self::dcl,
                "Срок действия доменов истекает:\n{}",
                domain_messages.join("\n")
            );
        }

        if !self.errors.is_empty() {
            let errors = self
                .errors
                .iter()
                .map(|error| Self::format_error(error))
                .collect::<Vec<_>>()
                .join("\n\n");
            tracing::error!(dcl = Self::dcl, "Произошли ошибки:\n{errors}");
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests_multiline_errors_and_separates_them() {
        let errors = [
            "Ошибка загрузки из источника: selectel.\nConnection timed out",
            "Ошибка проверки 2 доменов:\n- orbisystems.ru\n- dgearth.ru",
            "Ошибка проверки 1 сертификата: cdn.devgis.ru",
        ];

        let formatted = errors
            .iter()
            .map(|error| ConsoleNotifierService::format_error(error))
            .collect::<Vec<_>>()
            .join("\n\n");

        let expected = [
            "- Ошибка загрузки из источника: selectel.",
            "  Connection timed out",
            "",
            "- Ошибка проверки 2 доменов:",
            "  - orbisystems.ru",
            "  - dgearth.ru",
            "",
            "- Ошибка проверки 1 сертификата: cdn.devgis.ru",
        ]
        .join("\n");

        assert_eq!(formatted, expected);
    }
}
