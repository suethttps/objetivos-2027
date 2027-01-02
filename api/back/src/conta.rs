//! A conta e os aparelhos conectados a ela.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    erro::{Falha, Resultado},
    login::Sessao,
    rotas::Estado,
};

#[derive(Serialize, FromRow)]
pub struct Conta {
    email: String,
    criada_em: DateTime<Utc>,
}

#[derive(Serialize, FromRow)]
pub struct Aparelho {
    id: Uuid,
    nome: String,
    plataforma: String,
    atual: bool,
    usado_em: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct ListaAparelhos {
    aparelhos: Vec<Aparelho>,
}

pub async fn ver(s: Sessao, State(e): State<Estado>) -> Resultado<Json<Conta>> {
    let conta = sqlx::query_as("select email, criada_em from contas where id = $1")
        .bind(s.conta_id)
        .fetch_optional(&e.banco)
        .await?;
    conta.map(Json).ok_or(Falha::SemSessao)
}

/// Os objetivos, lembretes, dias e sessões saem junto (`on delete cascade`).
pub async fn excluir(s: Sessao, State(e): State<Estado>) -> Resultado<StatusCode> {
    let mut tx = e.banco.begin().await?;
    let email: Option<String> = sqlx::query_scalar("delete from contas where id = $1 returning email")
        .bind(s.conta_id)
        .fetch_optional(&mut *tx)
        .await?;
    // um código pendente também é dado da pessoa
    sqlx::query("delete from codigos where email = $1")
        .bind(email)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn aparelhos(s: Sessao, State(e): State<Estado>) -> Resultado<Json<ListaAparelhos>> {
    let aparelhos = sqlx::query_as(
        "select id, nome, plataforma, id = $2 as atual, usada_em as usado_em
         from sessoes where conta_id = $1 order by usada_em desc",
    )
    .bind(s.conta_id)
    .bind(s.id)
    .fetch_all(&e.banco)
    .await?;
    Ok(Json(ListaAparelhos { aparelhos }))
}

pub async fn desconectar(
    s: Sessao,
    State(e): State<Estado>,
    Path(id): Path<String>,
) -> Resultado<StatusCode> {
    let nao_achou = Falha::NaoEncontrado("Aparelho não encontrado");
    let Ok(id) = id.parse::<Uuid>() else {
        return Err(nao_achou);
    };
    let r = sqlx::query("delete from sessoes where id = $1 and conta_id = $2")
        .bind(id)
        .bind(s.conta_id)
        .execute(&e.banco)
        .await?;
    if r.rows_affected() == 0 {
        Err(nao_achou)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}
