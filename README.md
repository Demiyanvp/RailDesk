# RailDesk OpenSource Server

Self-host your own RailDesk OpenSource Server.

The project provides RailDesk ID/Meet and Transit services for deployments that need an
open server stack.

## Происхождение / Fork provenance

RailDesk — форк форка: клиентская часть основана на открытом проекте RustDesk, сервер и клиент доработаны под RailDesk.

- RustDesk (оригинальный проект): https://rustdesk.com — исходный код: https://github.com/rustdesk/rustdesk
- Сайт RailDesk: https://raildesk.ru
- Открытый код RailDesk (GitHub): https://github.com/Demiyanvp/RailDesk
- Лицензия: GNU AGPLv3 (см. файл LICENSE в корне репозитория).

## How to build manually

```bash
cargo build --release
```

Three executables will be generated in target/release.

- hbbs - RailDesk ID/Meet server
- hbbr - RailDesk Transit server
- raildesk-utils - RailDesk CLI utilities

`hbbs` and `hbbr` keep their legacy binary names for protocol and deployment compatibility.

## Installation

Use the Docker Compose, Kubernetes, systemd, or Debian packaging examples in this repository as a starting point.
For production Docker deployments from the published RailDesk OSS image, see
[docs/RAILDESK-OSS-DOCKER-RU.md](docs/RAILDESK-OSS-DOCKER-RU.md).

## Run with Docker Compose

Set the public DNS name or IP address that RailDesk clients will use to reach
the server, then build and start the OSS container from this checkout:

```bash
cp .env.example .env
# edit RAILDESK_RELAY_HOST in .env
docker compose up -d --build
```

The public production image is also available without Docker authentication:

```bash
docker pull registry.raildesk.ru/opensource/raildesk-server:1.1.15
```

The Compose file builds `raildesk-server-oss:local` from this checkout and runs
`hbbs` and `hbbr` in one container. Persistent keys and server data are stored
in `./data`. The default target platform is `linux/amd64`, which is also used
when building from Apple Silicon hosts.

`hbbs` sends a daily RailDesk OSS instance heartbeat to the RailDesk API by
default. The heartbeat uses the same request shape as the RailDesk client
version check, but sets `typ` to `raildesk-oss-instance` so the API treats it as
an OSS server instance rather than a peer. The public IP is intentionally not
sent in the JSON payload; the API should record it from the request source
address. Set `RAILDESK_INSTANCE_HEARTBEAT=off` to disable this report.

Published ports:

- 21115/tcp - hbbs NAT test port
- 21116/tcp and 21116/udp - hbbs ID/Meet service
- 21117/tcp - hbbr Transit service
- 21118/tcp - hbbs WebSocket service
- 21119/tcp - hbbr WebSocket service

To require encrypted client connections, set:

```bash
export RAILDESK_ENCRYPTED_ONLY=1
docker compose up -d
```

## Code signing policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

Windows binaries are code-signed via SignPath Foundation (SignPath.io).

Committers and reviewers: [Demiyanvp](https://github.com/Demiyanvp)
Approvers: [Demiyanvp](https://github.com/Demiyanvp)
Privacy policy: This program will not transfer any information to other networked systems unless specifically requested by the user, such as connecting to a rendezvous/relay/server endpoint configured in the application for a remote session.
