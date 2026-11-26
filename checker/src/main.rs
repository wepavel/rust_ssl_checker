mod config;
mod injectors;
mod services;

use std::env;

use base::logging::init_logging;
use base::prelude::{anyhow, tokio, tracing};
use config::ServiceConfig;
use injectors::ServicesInj;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    let config = ServiceConfig::load()?;
    let _logger = init_logging(&config.log_config).await?;
    let services = ServicesInj::new(&config);

    if env::args().skip(1).any(|arg| arg == "single_shot") {
        tracing::info!(
            dcl = "MainApp",
            "Запущена одноразовая проверка срока действия доменов"
        );
        services.domain_checker().run().await;
        return Ok(());
    }

    let mut interval = tokio::time::interval(config.check_interval()?);
    tracing::info!(
        dcl = "MainApp",
        "Запущен периодический процесс проверки срока действия доменов"
    );

    loop {
        interval.tick().await;
        services.domain_checker().run().await;
    }
}
