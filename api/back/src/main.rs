use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use objetivos_api::{
    config::Config,
    correio::CorreioSmtp,
    rotas::{Estado, rotas},
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let c = Config::do_ambiente()?;
    let banco = PgPoolOptions::new()
        .max_connections(10)
        .connect(&c.database_url)
        .await
        .context("não foi possível conectar ao Postgres")?;
    // uma versão anterior, ao voltar atrás, encontra migrações que ainda não conhecia
    let mut migracoes = sqlx::migrate!();
    migracoes
        .set_ignore_missing(true)
        .run(&banco)
        .await
        .context("falha nas migrações")?;

    let app = rotas(Estado {
        banco,
        correio: Arc::new(CorreioSmtp::new(&c.smtp)?),
        segredo: c.segredo_codigos.into(),
        proxy_confiavel: c.proxy_confiavel,
    });
    let escuta = tokio::net::TcpListener::bind(c.endereco)
        .await
        .with_context(|| format!("não foi possível usar {}", c.endereco))?;
    tracing::info!("API em http://{}", c.endereco);
    axum::serve(escuta, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(encerrar())
        .await?;
    Ok(())
}

async fn encerrar() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("sinal de encerramento");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}
