use crate::{
    config::{NotifierConfig, ServiceConfig, SourceConfig},
    services::{
        domain_checker::DomainCheckerService,
        notifiers::{
            BaseNotifierTrait, ConsoleNotifierService, MailNotifierService,
            TelegramNotifierService,
        },
        sources::{DomainSourceTrait, FileSourceService, SelectelSourceService},
    },
};

pub struct ServicesInj<'a> {
    conf: &'a ServiceConfig,
}

impl<'a> ServicesInj<'a> {
    pub fn new(conf: &'a ServiceConfig) -> Self {
        Self { conf }
    }

    fn source(conf: &SourceConfig) -> Box<dyn DomainSourceTrait> {
        match conf {
            SourceConfig::FileConfig { filename } => {
                Box::new(FileSourceService::new(filename))
            }
            SourceConfig::SelectelConfig { account_id, password, project_name, user } => {
                Box::new(SelectelSourceService::new(
                    account_id,
                    password,
                    project_name,
                    user,
                ))
            }
        }
    }

    fn notifier(conf: &NotifierConfig) -> Box<dyn BaseNotifierTrait> {
        match conf {
            NotifierConfig::Console => Box::new(ConsoleNotifierService::new()),
            NotifierConfig::Telegram { bot_token, chat_id, retries } => {
                Box::new(TelegramNotifierService::new(bot_token, chat_id, *retries))
            }
            NotifierConfig::Mail(conf) => {
                Box::new(MailNotifierService::new(conf.clone()))
            }
        }
    }

    pub fn domain_checker(&self) -> DomainCheckerService {
        let sources = self.conf.sources.values().map(Self::source).collect();

        let notifiers = self.conf.notifiers.values().map(Self::notifier).collect();

        DomainCheckerService::new(
            sources,
            notifiers,
            self.conf.ssl_alarm_days,
            self.conf.alarm_days,
        )
    }
}
