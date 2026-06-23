# Развертывание RailDesk OSS из Docker-образа

Этот документ описывает установку и базовое администрирование RailDesk OSS
Server из опубликованного Docker-образа.

Официальный образ:

```bash
registry.raildesk.ru/opensource/raildesk-server:1.1.15
registry.raildesk.ru/opensource/raildesk-server:latest
```

Registry публичный. Для скачивания образа Docker login не требуется.

## Что входит в контейнер

Контейнер запускает два серверных процесса:

- `hbbs` - RailDesk ID/Meet server.
- `hbbr` - RailDesk Transit server.

Бинарные имена `hbbs` и `hbbr` сохранены для совместимости с RustDesk/RailDesk
протоколом и существующими схемами развертывания.

Данные, ключи и служебные файлы хранятся в `/data`. Этот каталог обязательно
нужно подключать как persistent volume.

## Требования

- Linux x86_64 сервер.
- Docker Engine с Docker Compose plugin.
- Публичный DNS-адрес или статический внешний IP.
- Открытые входящие порты:

| Порт | Протокол | Назначение |
| --- | --- | --- |
| `21115` | TCP | NAT test, online/admin TCP |
| `21116` | TCP | ID/Meet service |
| `21116` | UDP | Peer registration и UDP punch-hole |
| `21117` | TCP | Transit/relay service |
| `21118` | TCP | WebSocket для ID/Meet |
| `21119` | TCP | WebSocket для Transit |

Если сервер находится за NAT, эти порты должны быть проброшены на Docker host.

## Быстрый старт

Создайте рабочий каталог:

```bash
mkdir -p /opt/raildesk-oss
cd /opt/raildesk-oss
mkdir -p data
```

Создайте файл `.env`:

```bash
RAILDESK_RELAY_HOST=raildesk.example.com
RAILDESK_ENCRYPTED_ONLY=0
RAILDESK_INSTANCE_HEARTBEAT=on
RAILDESK_INSTANCE_HEARTBEAT_URL=https://api.raildesk.ru/version/latest
```

`RAILDESK_RELAY_HOST` должен быть публичным DNS-именем или IP-адресом, по
которому клиенты RailDesk будут подключаться к этому серверу. Указывайте только
host/IP без схемы `https://` и без порта. Порт `21117` добавляется в compose
автоматически.

Создайте `docker-compose.yml`:

```yaml
services:
  raildesk-server:
    image: registry.raildesk.ru/opensource/raildesk-server:1.1.15
    container_name: raildesk-server
    platform: linux/amd64
    restart: unless-stopped
    ports:
      - "21115:21115/tcp"
      - "21116:21116/tcp"
      - "21116:21116/udp"
      - "21117:21117/tcp"
      - "21118:21118/tcp"
      - "21119:21119/tcp"
    environment:
      RELAY: "${RAILDESK_RELAY_HOST}:21117"
      ENCRYPTED_ONLY: "${RAILDESK_ENCRYPTED_ONLY:-0}"
      RAILDESK_INSTANCE_HEARTBEAT: "${RAILDESK_INSTANCE_HEARTBEAT:-on}"
      RAILDESK_INSTANCE_HEARTBEAT_URL: "${RAILDESK_INSTANCE_HEARTBEAT_URL:-https://api.raildesk.ru/version/latest}"
    volumes:
      - ./data:/data
```

Запустите сервер:

```bash
docker compose pull
docker compose up -d
```

Проверьте состояние:

```bash
docker compose ps
docker compose logs --tail=100 raildesk-server
docker exec raildesk-server /usr/bin/hbbs --version
docker exec raildesk-server /usr/bin/hbbr --version
```

Ожидаемая версия для образа `1.1.15`:

```text
hbbs 1.1.15
hbbr 1.1.15
```

## Настройка клиентов

В клиенте RailDesk/RustDesk укажите собственный сервер:

- ID server: публичный host/IP сервера.
- Relay server: публичный host/IP сервера.

Если используется нестандартная сетевая схема, указывайте порты явно в
соответствии с настройками клиента. Для стандартного развертывания достаточно
того же DNS-имени, которое задано в `RAILDESK_RELAY_HOST`.

## Переменные окружения

| Переменная | Значение по умолчанию | Описание |
| --- | --- | --- |
| `RAILDESK_RELAY_HOST` | нет | Публичный host/IP relay-сервера. Обязательная настройка для production. |
| `RAILDESK_ENCRYPTED_ONLY` | `0` | Если `1`, сервер запускает `hbbs` и `hbbr` с `-k _` и требует зашифрованные подключения. |
| `RAILDESK_INSTANCE_HEARTBEAT` | `on` | Включает ежедневный heartbeat OSS-инстанса в RailDesk API. Установите `off`, чтобы отключить. |
| `RAILDESK_INSTANCE_HEARTBEAT_URL` | `https://api.raildesk.ru/version/latest` | URL API endpoint для heartbeat. Обычно менять не нужно. |

Внутри контейнера entrypoint преобразует эти настройки в параметры `hbbs` и
`hbbr`:

- `RELAY=${RAILDESK_RELAY_HOST}:21117` передается в `hbbs -r`.
- `ENCRYPTED_ONLY=1` добавляет параметр `-k _` для `hbbs` и `hbbr`.

## Heartbeat OSS-инстанса

По умолчанию `hbbs` один раз в сутки отправляет heartbeat в RailDesk API.

Назначение heartbeat - понимать, что OSS-инстанс существует. Запрос использует
тот же формат, что и проверка версии RailDesk client, но поле `typ` равно
`raildesk-oss-instance`, чтобы API отличал OSS server instance от peer/client.

В payload не передается внешний IP-адрес. API должен фиксировать внешний IP по
source address входящего HTTP-запроса.

Для отключения:

```bash
sed -i 's/^RAILDESK_INSTANCE_HEARTBEAT=.*/RAILDESK_INSTANCE_HEARTBEAT=off/' .env
docker compose up -d
```

## Ключи и постоянные данные

Первый запуск создает файлы в `./data`. В этом каталоге находятся ключи сервера,
служебная база и стабильный `instance_id` для heartbeat.

Не удаляйте `./data` при обновлении контейнера. Если удалить каталог, сервер
будет считаться новым инстансом, а клиенты могут потребовать повторной настройки
доверия к серверному ключу.

Рекомендуемый backup:

```bash
cd /opt/raildesk-oss
tar -czf raildesk-oss-data-$(date +%Y%m%d-%H%M%S).tar.gz data
```

Восстановление:

```bash
cd /opt/raildesk-oss
docker compose down
tar -xzf raildesk-oss-data-YYYYMMDD-HHMMSS.tar.gz
docker compose up -d
```

## Генерация и подключение ключей

RailDesk OSS может работать с заранее подготовленной парой ключей. Это удобно,
если нужно перенести инстанс на другой сервер, восстановить его из backup или
подготовить ключ до первого запуска.

Сгенерируйте пару ключей через `raildesk-utils` из Docker-образа:

```bash
cd /opt/raildesk-oss
docker run --rm --platform linux/amd64 \
  registry.raildesk.ru/opensource/raildesk-server:1.1.15 \
  /usr/bin/raildesk-utils genkeypair
```

Команда выведет две строки:

```text
Public Key:  <public-key>
Secret Key:  <secret-key>
```

Проверьте пару ключей:

```bash
docker run --rm --platform linux/amd64 \
  registry.raildesk.ru/opensource/raildesk-server:1.1.15 \
  /usr/bin/raildesk-utils validatekeypair '<public-key>' '<secret-key>'
```

Ожидаемый результат:

```text
Key pair is VALID
```

Чтобы подключить ключ к Docker-инстансу, сохраните public key и secret key в
каталог `data`, который подключается как `/data` внутри контейнера:

```bash
cd /opt/raildesk-oss
mkdir -p data
printf '%s' '<public-key>' > data/id_ed25519.pub
printf '%s' '<secret-key>' > data/id_ed25519
chmod 600 data/id_ed25519.pub data/id_ed25519
```

Затем включите режим ключа в `.env`:

```bash
RAILDESK_ENCRYPTED_ONLY=1
```

и перезапустите контейнер:

```bash
docker compose up -d
```

В этом режиме entrypoint передает `-k _` в `hbbs` и `hbbr`. Символ `_`
означает: читать ключи из текущего рабочего каталога контейнера, то есть из
`/data`. Сервер ожидает оба файла:

- `/data/id_ed25519.pub` - public key.
- `/data/id_ed25519` - secret key.

Если задан только один из файлов, сервер не сможет корректно использовать пару.
Всегда храните и переносите оба файла вместе.

Если `RAILDESK_ENCRYPTED_ONLY=1`, но файлов ключей нет, сервер сгенерирует пару
самостоятельно при первом запуске и сохранит ее в `data`. Для production лучше
сгенерировать пару заранее и добавить `data` в backup.

Проверить public key, подключенный к текущему инстансу:

```bash
cat /opt/raildesk-oss/data/id_ed25519.pub
```

Проверить пару ключей уже запущенного инстанса:

```bash
docker exec raildesk-server /usr/bin/raildesk-utils validatekeypair \
  "$(cat /opt/raildesk-oss/data/id_ed25519.pub)" \
  "$(cat /opt/raildesk-oss/data/id_ed25519)"
```

## Обновление

Для обновления в пределах закрепленного тега измените tag в
`docker-compose.yml`, затем выполните:

```bash
cd /opt/raildesk-oss
docker compose pull
docker compose up -d
```

Для production рекомендуется использовать версионный тег, например `1.1.15`, а
не `latest`. Тег `latest` удобен для тестовых стендов, но может измениться при
следующей публикации.

## Проверка сетевой доступности

С внешней машины проверьте TCP-порты:

```bash
nc -vz raildesk.example.com 21115
nc -vz raildesk.example.com 21116
nc -vz raildesk.example.com 21117
nc -vz raildesk.example.com 21118
nc -vz raildesk.example.com 21119
```

UDP `21116` лучше проверять из клиента RailDesk/RustDesk или сетевым
инструментом, который умеет UDP.

На сервере можно проверить, что контейнер слушает порты:

```bash
docker compose ps
docker exec raildesk-server sh -lc 'netstat -lntup 2>/dev/null || ss -lntup'
```

## Логи и диагностика

Посмотреть логи:

```bash
docker compose logs -f raildesk-server
```

Перезапустить:

```bash
docker compose restart raildesk-server
```

Остановить:

```bash
docker compose down
```

Проверить, что образ доступен без авторизации:

```bash
docker pull registry.raildesk.ru/opensource/raildesk-server:1.1.15
```

Проверить архитектуру образа:

```bash
docker image inspect registry.raildesk.ru/opensource/raildesk-server:1.1.15 \
  --format '{{.Os}}/{{.Architecture}}'
```

Ожидаемый результат:

```text
linux/amd64
```

## Частые проблемы

### Клиенты не подключаются к серверу

Проверьте:

- DNS `RAILDESK_RELAY_HOST` указывает на внешний IP сервера.
- Открыты TCP `21115-21119`.
- Открыт UDP `21116`.
- В `docker compose logs` нет ошибки `RELAY must point to the public hbbr endpoint`.

### Relay не работает

Проверьте, что `RAILDESK_RELAY_HOST` указывает на адрес, доступный клиентам
извне, а не на внутренний Docker hostname или `localhost`.

### После пересоздания контейнера изменился серверный ключ

Скорее всего был удален или не был подключен volume `./data:/data`. Верните
backup каталога `data` и перезапустите контейнер.

### Docker pull не требует авторизацию, но push требует

Это штатное поведение. Публичный pull разрешен всем, публикация новых тегов
доступна только администраторам/maintainer-аккаунтам с правом `write_registry`.

## Минимальный production checklist

- DNS-имя указывает на сервер.
- Открыты `21115/tcp`, `21116/tcp`, `21116/udp`, `21117/tcp`, `21118/tcp`,
  `21119/tcp`.
- В `docker-compose.yml` используется версионный тег образа.
- `./data` подключен как persistent volume и попадает в backup.
- `RAILDESK_RELAY_HOST` задан публичным адресом сервера.
- Администратор осознанно выбрал режим `RAILDESK_ENCRYPTED_ONLY`.
- Heartbeat оставлен включенным или явно отключен в `.env`.
