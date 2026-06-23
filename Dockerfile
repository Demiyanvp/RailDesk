FROM rust:1.88-alpine AS builder

WORKDIR /build

RUN apk add --no-cache build-base git sqlite

COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY libs ./libs

ENV DATABASE_URL=sqlite:///build/sqlx-compile.sqlite3

RUN sqlite3 /build/sqlx-compile.sqlite3 \
    "create table peer (guid blob primary key not null, id varchar(100) not null, uuid blob not null, pk blob not null, created_at datetime not null default(current_timestamp), user blob, status tinyint, note varchar(300), info text not null) without rowid;" && \
    cargo build --release --locked --all-features

FROM alpine:3.22

RUN mkdir -p /data

COPY --from=builder /build/target/release/hbbs /usr/bin/hbbs
COPY --from=builder /build/target/release/hbbr /usr/bin/hbbr
COPY --from=builder /build/target/release/raildesk-utils /usr/bin/raildesk-utils
COPY docker/oss-entrypoint.sh /usr/bin/oss-entrypoint.sh

ENV RELAY=relay.example.com:21117
ENV ENCRYPTED_ONLY=0

EXPOSE 21115 21116 21116/udp 21117 21118 21119

HEALTHCHECK --interval=10s --timeout=5s --start-period=10s \
  CMD nc -z 127.0.0.1 21116 && nc -z 127.0.0.1 21117

WORKDIR /data
VOLUME /data

ENTRYPOINT ["/usr/bin/oss-entrypoint.sh"]
