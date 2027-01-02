# Imagem da API. O contexto é a raiz do repositório:
#   docker build -f api/Dockerfile -t objetivos-api .
FROM rust:1.100-bookworm AS build
WORKDIR /app

# Cache das dependências: compila o projeto com os fontes vazios. O app Linux faz parte do
# workspace, então o cargo exige que ele exista, mas não o compila.
COPY Cargo.toml Cargo.lock ./
COPY api/back/Cargo.toml api/back/
COPY crates/core/Cargo.toml crates/core/
COPY app/linux/app/Cargo.toml app/linux/app/
COPY app/linux/nucleo/Cargo.toml app/linux/nucleo/
RUN for p in api/back crates/core app/linux/app app/linux/nucleo; do mkdir -p $p/src && touch $p/src/lib.rs; done \
    && echo 'fn main() {}' | tee api/back/src/main.rs > app/linux/app/src/main.rs \
    && cargo build --release --locked -p objetivos-api

COPY crates/core crates/core
COPY api/back api/back
# toca nos fontes para o cargo recompilar o código de verdade
RUN find api crates -name '*.rs' -exec touch {} + && cargo build --release --locked -p objetivos-api

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 app
COPY --from=build /app/target/release/objetivos-api /usr/local/bin/objetivos-api
USER app
CMD ["objetivos-api"]
