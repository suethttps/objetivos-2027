//! Erros devolvidos pela API, sempre como `{ codigo, mensagem }`.

use axum::{
    Json,
    extract::{FromRequest, Request, rejection::JsonRejection},
    http::{StatusCode, header::RETRY_AFTER},
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;
use serde_json::json;

#[derive(Debug)]
pub enum Falha {
    SemSessao,
    CodigoInvalido,
    NaoEncontrado(&'static str),
    Invalido(String),
    /// O aparelho diz ter recebido uma revisão que a conta não tem.
    RevisaoDesconhecida,
    /// Segundos até poder tentar de novo.
    MuitosPedidos(i64),
    Indisponivel,
    Banco(sqlx::Error),
}

pub type Resultado<T> = Result<T, Falha>;

impl From<sqlx::Error> for Falha {
    fn from(e: sqlx::Error) -> Self {
        Falha::Banco(e)
    }
}

impl IntoResponse for Falha {
    fn into_response(self) -> Response {
        use StatusCode as S;
        let mut espera = None;
        let (status, codigo, mensagem) = match self {
            Falha::SemSessao => (
                S::UNAUTHORIZED,
                "sem_sessao",
                "Entre na conta para continuar".into(),
            ),
            Falha::CodigoInvalido => (
                S::UNAUTHORIZED,
                "codigo_invalido",
                "Código errado ou vencido".into(),
            ),
            Falha::NaoEncontrado(m) => (S::NOT_FOUND, "nao_encontrado", m.into()),
            Falha::Invalido(m) => (S::UNPROCESSABLE_ENTITY, "dados_invalidos", m),
            Falha::RevisaoDesconhecida => (
                S::UNPROCESSABLE_ENTITY,
                "revisao_desconhecida",
                "Sincronize de novo a partir de 0".into(),
            ),
            Falha::MuitosPedidos(s) => {
                espera = Some(s.max(1));
                (
                    S::TOO_MANY_REQUESTS,
                    "muitos_pedidos",
                    "Aguarde para tentar de novo".into(),
                )
            }
            Falha::Indisponivel => (
                S::SERVICE_UNAVAILABLE,
                "indisponivel",
                "Serviço indisponível".into(),
            ),
            Falha::Banco(e) => {
                tracing::error!(erro = %e, "erro no banco");
                (
                    S::INTERNAL_SERVER_ERROR,
                    "erro_interno",
                    "Erro interno".to_string(),
                )
            }
        };
        let mut r = (status, Json(json!({ "codigo": codigo, "mensagem": mensagem }))).into_response();
        if let Some(s) = espera {
            r.headers_mut().insert(RETRY_AFTER, s.into());
        }
        r
    }
}

/// Como o `Json` do axum, mas com os erros no formato da API.
pub struct Corpo<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Corpo<T> {
    type Rejection = Falha;

    async fn from_request(req: Request, estado: &S) -> Result<Self, Falha> {
        Json::<T>::from_request(req, estado)
            .await
            .map(|Json(v)| Corpo(v))
            .map_err(|e: JsonRejection| Falha::Invalido(e.body_text()))
    }
}
