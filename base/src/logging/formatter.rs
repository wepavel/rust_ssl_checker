use super::span_fields_layer::SpanFields;
use chrono::Local;
use indexmap::IndexMap;
use nu_ansi_term::Color;
use serde_json::{Value, json};
use std::fmt;
use tracing::{Event, Subscriber};
use tracing_subscriber::{
    fmt::{FmtContext, FormatEvent, FormatFields, format::Writer},
    registry::LookupSpan,
};

pub struct ColorfulFormatter {
    pub use_color: bool,
    /// Держать событие в одной строке (для файлов, которые читают построчно).
    pub single_line: bool,
}

impl ColorfulFormatter {
    pub fn new(use_color: bool, single_line: bool) -> Self {
        Self { use_color, single_line }
    }
}

impl<S, N> FormatEvent<S, N> for ColorfulFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
        let level = event.metadata().level();

        // Собираем поля из event
        let mut fields = IndexMap::new();
        let mut dcl = "app".to_string();
        let mut message = String::new();

        let mut visitor =
            FieldVisitor { fields: &mut fields, dcl: &mut dcl, message: &mut message };
        event.record(&mut visitor);

        // Собираем поля из span'ов
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                let extensions = span.extensions();
                if let Some(span_fields) = extensions.get::<SpanFields>() {
                    for (key, value) in &span_fields.fields {
                        if !fields.contains_key(key) && key != "message" {
                            fields.insert(key.clone(), value.clone());
                        }
                    }
                }
            }
        }

        // Формируем строку
        let mut log_line = format!("[{timestamp}] [{dcl}] {level}: {message}");
        if self.single_line {
            log_line = log_line.replace('\r', "\\r").replace('\n', "\\n");
        }

        if !fields.is_empty() {
            let json_str = serde_json::to_string(&fields).unwrap_or_default();
            log_line.push_str(&format!(" -> {}", json_str));
        }

        // Красим
        if self.use_color {
            let colored = match *level {
                tracing::Level::ERROR => Color::Red.bold().paint(&log_line),
                tracing::Level::WARN => Color::Yellow.paint(&log_line),
                tracing::Level::INFO => Color::Blue.paint(&log_line),
                tracing::Level::DEBUG => Color::White.paint(&log_line),
                tracing::Level::TRACE => Color::DarkGray.paint(&log_line),
            };
            writeln!(writer, "{}", colored)
        } else {
            writeln!(writer, "{}", log_line)
        }
    }
}

struct FieldVisitor<'a> {
    fields: &'a mut IndexMap<String, Value>,
    dcl: &'a mut String,
    message: &'a mut String,
}

impl<'a> tracing::field::Visit for FieldVisitor<'a> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        match field.name() {
            "message" => *self.message = format!("{:?}", value),
            "dcl" => *self.dcl = format!("{value:?}").trim_matches('"').to_string(),
            _ => {
                self.fields
                    .insert(field.name().to_string(), json!(format!("{:?}", value)));
            }
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "message" => *self.message = value.to_string(),
            "dcl" => *self.dcl = value.to_string(),
            _ => {
                self.fields.insert(field.name().to_string(), json!(value));
            }
        }
    }

    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        if field.name() != "message" && field.name() != "dcl" {
            self.fields.insert(field.name().to_string(), json!(value));
        }
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        if field.name() != "message" && field.name() != "dcl" {
            self.fields.insert(field.name().to_string(), json!(value));
        }
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() != "message" && field.name() != "dcl" {
            self.fields.insert(field.name().to_string(), json!(value));
        }
    }

    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        if field.name() != "message" && field.name() != "dcl" {
            self.fields.insert(field.name().to_string(), json!(value));
        }
    }
}
