# Rust SSL Checker
Сервис предназначен для проверки срока действия ssl-сертификатов и информирования об их устаревании.

## Конфигурация
Скопируйте `config.template.yml` в `config.yml` или задайте путь к файлу через
`CONFIG_PATH`. Переменные окружения `APP.<КЛЮЧ>` имеют приоритет над файлом:
например, `APP.LOG_CONFIG.LOG_LEVEL=debug` (в Bash:
`env APP.LOG_CONFIG.LOG_LEVEL=debug ./ssl-checker single_shot`).

Ключи верхнего уровня:
* `alarm_days` - число дней до срока истечения домена, начиная с которого отправляются уведомления (по умолчанию `7`)
* `ssl_alarm_days` - число дней до срока истечения сертификата, начиная с которого отправляются уведомления (по умолчанию `7`)
* `check_interval_hours` - обязательное положительное число часов между проверками
* `sources` - источники доменов для проверки
* `notifiers` - модули отправки уведомлений

## Логирование

Консольное логирование поддерживает Linux и Windows. По умолчанию уровень
`info`, цвет выключен. Опциональный `log_file` включает ежедневную ротацию:
для `logs/checker.log` создаются файлы `logs/ГГГГ-ММ-ДД.checker.log` без ANSI-цветов.
`extra_directives` задаёт уровни для отдельных модулей. Logstash включается,
если заданы IP-адрес, порт и имя приложения.

```yaml
log_config:
  log_level: info
  use_color: true
  log_file: logs/checker.log
  extra_directives: ["reqwest=warn", "ssl_checker=debug"]
  # logstash_host: "127.0.0.1"
  # logstash_port: 5000
  # app_name: "ssl-checker"
```

## Источники доменов

### Текстовый файл
```yaml
sources:
  file:
    filename: "hostnames.txt"
```
### Selectel
```yaml
sources:
  selectel:
    account_id: "12345"
    password: "password"
    project_name: "Project Name"
    user: "user"
```

## Модули уведомлений

### Вывод в консоль
```yaml
notifiers:
  console: ~
```

### Telegram
Параметр `retries` является опциональным
```yaml
notifiers:
  telegram:
    bot_token: "1231231231:WASDwasd..."
    chat_id: "-1231231231"
    retries: 5
```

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
