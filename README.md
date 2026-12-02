# Rust SSL Checker
Сервис предназначен для проверки срока действия ssl-сертификатов и информирования об их устаревании.

## Конфигурация
Скопируйте `config.template.yml` в `config.yml` или задайте путь к файлу через
`CONFIG_PATH`. Переменные окружения `APP.<КЛЮЧ>` имеют приоритет над файлом:
например, `APP.LOG_CONFIG.LOG_LEVEL=debug` (в Bash:
`env APP.LOG_CONFIG.LOG_LEVEL=debug ./ssl-checker single_shot`).

Полный пример конфига:
```yaml
log_config:
  log_level: "info"
  use_color: true
  # log_file: "logs/checker.log"
  # extra_directives: ["reqwest=warn", "ssl_checker=debug"]
  # logstash_host: "127.0.0.1"
  # logstash_port: 5000
  # app_name: "ssl-checker"

alarm_days: 5
ssl_alarm_days: 5
check_interval_hours: 24

sources:
  selectel:
    account_id: "12345"
    password: "password"
    project_name: "Project Name"
    user: "user"
  file:
    filename: "hostnames.txt"

notifiers:
  console: ~
  telegram:
    bot_token: "1231231231:WASDwasd..."
    chat_id: "-1231231231"
    retries: 5
  mail:
    host: smtp.yandex.ru
    port: 587
    login: test@yandex.ru
    password: password
    sender: SSL Checker
    use_tls: true   # STARTTLS
    use_ssl: false  # неявный TLS, обычно порт 465
    timeout: 60
    recipients:
      - recipient@yandex.ru
```

Ключи верхнего уровня:
* `alarm_days` - число дней до срока истечения домена, начиная с которого отправляются уведомления (по умолчанию `7`)
* `ssl_alarm_days` - число дней до срока истечения сертификата, начиная с которого отправляются уведомления (по умолчанию `7`)
* `check_interval_hours` - обязательное положительное число часов между проверками
* `sources` - источники доменов для проверки
* `notifiers` - модули отправки уведомлений

## Запуск
### Терминал
```bash
./ssl-checker
```
### Из запущенного Docker-контейнера
```bash
docker exec <container_name> /app/ssl-checker single_shot
```
### По расписанию
```yaml
name: ssl-checker

services:
  ssl-checker:
    image: "wepal/rust-ssl-checker:latest"
    restart: "always"
    volumes:
      - /etc/localtime:/etc/localtime:ro
      - ./config.yaml:/app/config.yml:ro
      - ./hostnames.txt:/app/hostnames.txt:ro
```

## Сборка образа
```bash
make
```
