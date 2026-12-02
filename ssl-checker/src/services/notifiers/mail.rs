use super::BaseNotifierTrait;
use async_trait::async_trait;
use base::prelude::{
    anyhow::{self, Context, Result},
    serde_json::Value,
    tracing,
};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart, SinglePart},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use ssl_checker_macros::Service;
use std::time::Duration;

use crate::config::MailConfig;

#[derive(Service)]
pub struct MailNotifierService {
    config: MailConfig,
    ssl_entries: Vec<Value>,
    domain_entries: Vec<Value>,
    errors: Vec<String>,
}

impl MailNotifierService {
    pub fn new(config: MailConfig) -> Self {
        Self {
            config,
            ssl_entries: Vec::new(),
            domain_entries: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn transport(&self) -> Result<AsyncSmtpTransport<Tokio1Executor>> {
        let builder =
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.config.host)
                .port(self.config.port)
                .timeout(Some(Duration::from_secs(self.config.timeout)))
                .credentials(Credentials::new(
                    self.config.login.clone(),
                    self.config.password.clone(),
                ));

        let tls = if self.config.use_ssl {
            Tls::Wrapper(self.tls_parameters()?)
        } else if self.config.use_tls {
            Tls::Required(self.tls_parameters()?)
        } else {
            Tls::None
        };

        Ok(builder.tls(tls).build())
    }

    fn tls_parameters(&self) -> Result<TlsParameters> {
        TlsParameters::new(self.config.host.clone())
            .with_context(|| format!("Ошибка TLS для SMTP-хоста {}", self.config.host))
    }

    fn message(&self, recipient: &str, html: &str) -> Result<Message> {
        let from = Mailbox::new(
            Some(self.config.sender.clone()),
            self.config.login.parse().context("Некорректный адрес отправителя")?,
        );
        let to: Mailbox = recipient
            .parse()
            .with_context(|| format!("Некорректный адрес получателя: {recipient}"))?;

        Message::builder()
            .from(from)
            .to(to)
            .subject("Уведомление о доменах и сертификатах")
            .multipart(
                MultiPart::alternative().singlepart(SinglePart::html(html.to_string())),
            )
            .context("Ошибка сборки письма")
    }

    fn exp_words(&self, days: i32) -> String {
        let day_word = self.format_days(days);
        if days >= 0 {
            format!("Истекает через: <b>{} {}</b>", days, day_word)
        } else {
            format!("Истёк: <b>{} {} назад</b>", days.abs(), day_word)
        }
    }

    fn item(border: &str, content: String) -> String {
        format!(
            "<li style=\"margin: 10px 0; padding: 12px; border-left: 4px solid \
             {border}; background: #fafafa;\">{content}</li>"
        )
    }

    fn ssl_item(&self, entry: &Value) -> Result<String> {
        let serial = entry
            .get("info")
            .and_then(|v| v.get("serial"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing serial"))?;
        let serial = html_escape::encode_text(serial);

        let issuer = entry
            .get("info")
            .and_then(|v| v.get("issuer"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing issuer"))?;
        let issuer = html_escape::encode_text(issuer);

        let hostname = entry
            .get("hostname")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing hostname"))?;
        let hostname = html_escape::encode_text(hostname);

        let days = entry
            .get("days")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| anyhow::anyhow!("Missing days"))? as i32;

        let more = entry.get("more").and_then(|v| v.as_i64()).unwrap_or(0);
        let more = if more > 0 { format!(" (+{more})") } else { String::new() };

        let border = if days <= 2 { "#f44336" } else { "#ff9800" };

        Ok(Self::item(
            border,
            format!(
                "<div><b>Сертификат:</b> <code>{serial}</code></div>\
                 <div><b>Издатель:</b> <code>{issuer}</code></div>\
                 <div><b>Хост:</b> <a href=\"https://{hostname}\">{hostname}</a>{more}</div>\
                 <div>{}</div>",
                self.exp_words(days)
            ),
        ))
    }

    fn domain_item(&self, entry: &Value) -> Result<String> {
        let hostname = entry
            .get("hostname")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing hostname"))?;
        let hostname = html_escape::encode_text(hostname);

        let days = entry
            .get("days")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| anyhow::anyhow!("Missing days"))? as i32;

        let border = if days <= 2 { "#f44336" } else { "#ff9800" };

        Ok(Self::item(
            border,
            format!(
                "<div><b>Домен:</b> <a href=\"https://{hostname}\">{hostname}</a></div>\
                 <div>{}</div>",
                self.exp_words(days)
            ),
        ))
    }

    fn render_html(&self) -> String {
        let mut body = String::from(
            "<!DOCTYPE html><html><head><meta charset=\"UTF-8\"></head>\
             <body style=\"font-family: Arial, sans-serif; color: #333;\">\
             <h1>Уведомления о доменах и сертификатах</h1>",
        );

        if !self.ssl_entries.is_empty() {
            body.push_str("<h2>SSL-сертификаты</h2><ul>");
            for entry in &self.ssl_entries {
                match self.ssl_item(entry) {
                    Ok(item) => body.push_str(&item),
                    Err(e) => tracing::error!(
                        dcl = Self::dcl,
                        %e,
                        "Ошибка форматирования SSL-записи"
                    ),
                }
            }
            body.push_str("</ul>");
        }

        if !self.domain_entries.is_empty() {
            body.push_str("<h2>Домены</h2><ul>");
            for entry in &self.domain_entries {
                match self.domain_item(entry) {
                    Ok(item) => body.push_str(&item),
                    Err(e) => tracing::error!(
                        dcl = Self::dcl,
                        %e,
                        "Ошибка форматирования записи домена"
                    ),
                }
            }
            body.push_str("</ul>");
        }

        if !self.errors.is_empty() {
            body.push_str("<h2>Ошибки</h2><ul>");
            for error in &self.errors {
                body.push_str(&Self::item(
                    "#f44336",
                    format!(
                        "<pre style=\"white-space: pre-wrap; margin: 0;\">{}</pre>",
                        html_escape::encode_text(error)
                    ),
                ));
            }
            body.push_str("</ul>");
        }

        body.push_str("</body></html>");
        body
    }
}

#[async_trait]
impl BaseNotifierTrait for MailNotifierService {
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
        if self.ssl_entries.is_empty()
            && self.domain_entries.is_empty()
            && self.errors.is_empty()
        {
            tracing::warn!(dcl = Self::dcl, "Отсутствуют сообщения для отправки");
            return Ok(());
        }

        if self.config.recipients.is_empty() {
            tracing::warn!(dcl = Self::dcl, "Не заданы получатели почты");
            return Ok(());
        }

        let html = self.render_html();
        let transport = self.transport()?;

        for recipient in &self.config.recipients {
            let message = self.message(recipient, &html)?;
            transport
                .send(message)
                .await
                .with_context(|| format!("Не удалось отправить письмо на {recipient}"))?;
        }

        Ok(())
    }
}
