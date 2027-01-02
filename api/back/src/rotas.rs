//! Rotas da API e o que elas compartilham.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    routing::{delete, get, post},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

use crate::{
    conta,
    correio::Correio,
    erro::{Falha, Resultado},
    login, sincronizacao,
};

const MAX_CORPO: usize = 16 * 1024;
/// Cabe um envio com 500 objetivos de descrição cheia.
const MAX_CORPO_SINCRONIZACAO: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct Estado {
    pub banco: PgPool,
    pub correio: Arc<dyn Correio>,
    /// Chave do HMAC dos códigos: só com o banco não dá para descobri-los.
    pub segredo: Arc<str>,
    /// Há um proxy na frente que informa o IP em `X-Forwarded-For`.
    pub proxy_confiavel: bool,
}

pub fn rotas(estado: Estado) -> Router {
    Router::new()
        .route("/api/health", get(saude))
        .route("/api/auth/codigo", post(login::pedir_codigo))
        .route("/api/auth/sessao", post(login::entrar).delete(login::sair))
        .route("/api/conta", get(conta::ver).delete(conta::excluir))
        .route("/api/conta/aparelhos", get(conta::aparelhos))
        .route("/api/conta/aparelhos/{id}", delete(conta::desconectar))
        .route(
            "/api/sincronizacao",
            post(sincronizacao::sincronizar).layer(DefaultBodyLimit::max(MAX_CORPO_SINCRONIZACAO)),
        )
        .fallback(async || Falha::NaoEncontrado("Rota não encontrada"))
        .layer(DefaultBodyLimit::max(MAX_CORPO))
        .layer(TraceLayer::new_for_http())
        .with_state(estado)
}

async fn saude(State(e): State<Estado>) -> Resultado<Json<Value>> {
    sqlx::query("select 1").execute(&e.banco).await.map_err(|erro| {
        tracing::error!(%erro, "banco indisponível");
        Falha::Indisponivel
    })?;
    Ok(Json(json!({ "status": "ok" })))
}
