use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct LogConfig {
    pub log_level: String,
    pub use_color: bool,
    pub logstash_host: Option<String>,
    pub logstash_port: Option<u16>,
    pub app_name: Option<String>,
    pub log_file: Option<String>,
    pub extra_directives: Vec<String>,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            log_level: "info".to_string(),
            use_color: false,
            logstash_host: None,
            logstash_port: None,
            app_name: None,
            log_file: None,
            extra_directives: Vec::new(),
        }
    }
}
