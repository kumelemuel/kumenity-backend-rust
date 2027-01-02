# syntax=docker/dockerfile:1

# Imagen del `oasis` (`apps/oasis`, binario `oasis`).
#
# La toolchain sale de rust-toolchain.toml (la nightly fijada), no de una
# imagen de Rust: rustup se instala sin toolchain por defecto y
# `rustup toolchain install` lee el archivo. cargo-chef separa la
# compilación de las dependencias, que solo se rehace si cambian los
# Cargo.toml o el Cargo.lock.
#
# Configuración solo por variables de entorno (OASIS_SIGNING_KEYS_DIR,
# OASIS_ACTIVE_SIGNING_KEY_ID, OASIS_ISSUER_URL, JWT_EXPIRATION_TIME,
# VERIFICATION_CODE_KEY, IDENTITY_OUTBOX_KEY, IDENTITY_STORE, DIRECTORY_STORE
# y, con `postgres`, sus *_DATABASE_URL; SMTP_HOST, SMTP_PORT, SMTP_FROM, SMTP_TLS y, si el
# servidor las pide, SMTP_USERNAME y SMTP_PASSWORD; opcionales, los
# RATE_LIMIT_*) y las claves de firma, que se montan en el directorio de
# OASIS_SIGNING_KEYS_DIR y tiene que poder leer el usuario nonroot (65532):
# ningún secreto entra en la imagen. Las migraciones van embebidas en el binario
# (`sqlx::migrate!`).
#
# La firma de los tokens usa aws-lc (jsonwebtoken con `aws_lc_rs`, D46):
# aws-lc-sys se compila con el gcc de la etapa `toolchain`, y el job `docker`
# del CI comprueba que la imagen arranca y publica el JWKS.

ARG DEBIAN=trixie

FROM debian:${DEBIAN}-slim AS toolchain
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
WORKDIR /build
COPY rust-toolchain.toml ./
RUN rustup toolchain install && cargo install cargo-chef --locked --version ^0.1

FROM toolchain AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM toolchain AS builder
COPY --from=planner /build/recipe.json recipe.json
RUN cargo chef cook --release --locked --package oasis --recipe-path recipe.json
COPY . .
RUN cargo build --release --locked --package oasis --bin oasis

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=builder /build/target/release/oasis /usr/local/bin/oasis
USER nonroot:nonroot
EXPOSE 3000
# El binario hace la prueba: la imagen no tiene shell ni curl.
HEALTHCHECK --interval=10s --timeout=3s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/oasis", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/oasis"]
