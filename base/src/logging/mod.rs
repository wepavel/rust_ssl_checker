use std::path::Path;

use anyhow::Context;
use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

mod formatter;
mod logstash;
mod span_fields_layer;

use crate::config::LogConfig;
use formatter::ColorfulFormatter;
use logstash::LogstashLayer;
use span_fields_layer::SpanFieldsLayer;

/// Инициализирует глобальный логгер. `WorkerGuard` нужно хранить до завершения приложения.
pub async fn init_logging(config: &LogConfig) -> anyhow::Result<Option<WorkerGuard>> {
    #[cfg(windows)]
    if config.use_color {
        let _ = nu_ansi_term::enable_ansi_support();
    }

    let console = tracing_subscriber::fmt::layer()
        .event_format(ColorfulFormatter::new(config.use_color, false))
        .with_writer(std::io::stdout);

    let mut env_filter = EnvFilter::new(&config.log_level);
    for directive in &config.extra_directives {
        match directive.parse() {
            Ok(directive) => env_filter = env_filter.add_directive(directive),
            Err(error) => {
                eprintln!("Некорректная директива логирования {directive}: {error}")
            }
        }
    }

    let (file_layer, guard) = if let Some(path) = &config.log_file {
        let path = Path::new(path);
        let suffix = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("log_config.log_file должен содержать имя файла")?;
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_suffix(suffix)
            .build(directory)
            .with_context(|| {
                format!("Не удалось открыть файл логов: {}", path.display())
            })?;

        let (writer, guard) = tracing_appender::non_blocking(appender);
        let layer = tracing_subscriber::fmt::layer()
            .event_format(ColorfulFormatter::new(false, true))
            .with_ansi(false)
            .with_writer(writer);
        (Some(layer), Some(guard))
    } else {
        (None, None)
    };

    let subscriber = tracing_subscriber::registry()
        .with(env_filter)
        .with(SpanFieldsLayer)
        .with(console)
        .with(file_layer);

    // Добавляем Logstash если настроен
    if let (Some(host), Some(port), Some(app_name)) =
        (&config.logstash_host, config.logstash_port, &config.app_name)
    {
        let logstash = LogstashLayer::new(host, port, app_name).await?;
        subscriber.with(logstash).try_init()?;
    } else {
        subscriber.try_init()?;
    }

    Ok(guard)
}
