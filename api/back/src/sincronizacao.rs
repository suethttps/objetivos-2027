//! Recebe as mudanças de um aparelho e devolve as da conta. Regras em
//! docs/dados-e-sincronizacao.md.
//!
//! Cada item gravado recebe uma revisão própria, sempre crescente dentro da conta. A linha
//! da conta fica travada durante o envio, então os aparelhos nunca veem revisões fora de
//! ordem.

use axum::{Json, extract::State};
use chrono::NaiveDateTime;
use objetivos_core::{Dia, Lembrete, MAX_ITENS, Objetivo, PedidoSincronizacao, RespostaSincronizacao};
use sqlx::{FromRow, PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    erro::{Corpo, Falha, Resultado},
    login::Sessao,
    rotas::Estado,
};

pub async fn sincronizar(
    s: Sessao,
    State(e): State<Estado>,
    Corpo(p): Corpo<PedidoSincronizacao>,
) -> Resultado<Json<RespostaSincronizacao>> {
    p.validar().map_err(Falha::Invalido)?;

    let mut tx = e.banco.begin().await?;
    let atual: i64 = sqlx::query_scalar("select revisao from contas where id = $1 for update")
        .bind(s.conta_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Falha::SemSessao)?;
    if p.desde > atual {
        return Err(Falha::RevisaoDesconhecida);
    }

    let mut revisao = atual;
    for o in &p.objetivos {
        revisao = gravar_objetivo(&mut tx, s.conta_id, o, revisao).await?;
    }
    for l in &p.lembretes {
        revisao = gravar_lembrete(&mut tx, s.conta_id, l, revisao).await?;
    }
    for d in &p.dias {
        revisao = gravar_dia(&mut tx, s.conta_id, d, revisao).await?;
    }
    if revisao != atual {
        sqlx::query("update contas set revisao = $2 where id = $1")
            .bind(s.conta_id)
            .bind(revisao)
            .execute(&mut *tx)
            .await?;
    }
    let resposta = mudancas(&mut tx, s.conta_id, p.desde, revisao).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}

/// Grava e devolve a última revisão usada. Um item igual ao gravado não usa revisão.
async fn gravar_objetivo(db: &mut PgConnection, conta: Uuid, o: &Objetivo, revisao: i64) -> Resultado<i64> {
    let mudou = sqlx::query(
        "insert into objetivos (conta_id, id, titulo, descricao, mes, status, ordem, excluido, revisao)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         on conflict (conta_id, id) do update
         set titulo = excluded.titulo, descricao = excluded.descricao, mes = excluded.mes,
             status = excluded.status, ordem = excluded.ordem, excluido = excluded.excluido,
             revisao = excluded.revisao
         where (objetivos.titulo, objetivos.descricao, objetivos.mes, objetivos.status,
                objetivos.ordem, objetivos.excluido)
            is distinct from
               (excluded.titulo, excluded.descricao, excluded.mes, excluded.status,
                excluded.ordem, excluded.excluido)",
    )
    .bind(conta)
    .bind(o.id)
    .bind(&o.titulo)
    .bind(&o.descricao)
    .bind(o.mes)
    .bind(o.status.as_str())
    .bind(o.ordem)
    .bind(o.excluido)
    .bind(revisao + 1)
    .execute(&mut *db)
    .await?
    .rows_affected() as i64;
    let revisao = revisao + mudou;
    if !o.excluido {
        return Ok(revisao);
    }
    let junto = sqlx::query(
        "update lembretes l set excluido = true, revisao = $3 + n.pos
         from (select id, row_number() over (order by id) as pos from lembretes
               where conta_id = $1 and objetivo_id = $2 and not excluido) n
         where l.conta_id = $1 and l.id = n.id",
    )
    .bind(conta)
    .bind(o.id)
    .bind(revisao)
    .execute(db)
    .await?
    .rows_affected() as i64;
    Ok(revisao + junto)
}

async fn gravar_lembrete(db: &mut PgConnection, conta: Uuid, l: &Lembrete, revisao: i64) -> Resultado<i64> {
    let objetivo_excluido: bool =
        sqlx::query_scalar("select excluido from objetivos where conta_id = $1 and id = $2")
            .bind(conta)
            .bind(l.objetivo_id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or_else(|| Falha::Invalido(format!("lembrete {}: objetivo não encontrado", l.id)))?;
    // Outro aparelho já excluiu o objetivo: o lembrete entra excluído. Como fica diferente
    // do enviado, sempre ganha revisão, para quem enviou receber a correção.
    let corrigir = objetivo_excluido && !l.excluido;
    let mudou = sqlx::query(
        "insert into lembretes (conta_id, id, objetivo_id, data_hora, repeticao, ativo, excluido, revisao)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         on conflict (conta_id, id) do update
         set objetivo_id = excluded.objetivo_id, data_hora = excluded.data_hora,
             repeticao = excluded.repeticao, ativo = excluded.ativo,
             excluido = excluded.excluido, revisao = excluded.revisao
         where $9 or (lembretes.objetivo_id, lembretes.data_hora, lembretes.repeticao,
                      lembretes.ativo, lembretes.excluido)
            is distinct from
               (excluded.objetivo_id, excluded.data_hora, excluded.repeticao,
                excluded.ativo, excluded.excluido)",
    )
    .bind(conta)
    .bind(l.id)
    .bind(l.objetivo_id)
    .bind(l.data_hora)
    .bind(l.repeticao.as_str())
    .bind(l.ativo)
    .bind(l.excluido || objetivo_excluido)
    .bind(revisao + 1)
    .bind(corrigir)
    .execute(db)
    .await?
    .rows_affected() as i64;
    Ok(revisao + mudou)
}

async fn gravar_dia(db: &mut PgConnection, conta: Uuid, d: &Dia, revisao: i64) -> Resultado<i64> {
    let mudou = sqlx::query(
        "insert into dias (conta_id, data, texto, revisao) values ($1, $2, $3, $4)
         on conflict (conta_id, data) do update
         set texto = excluded.texto, revisao = excluded.revisao
         where dias.texto is distinct from excluded.texto",
    )
    .bind(conta)
    .bind(d.data)
    .bind(&d.texto)
    .bind(revisao + 1)
    .execute(db)
    .await?
    .rows_affected() as i64;
    Ok(revisao + mudou)
}

// ---------- o que mudou ----------

struct Linha<T>(T);

fn ler<T: std::str::FromStr<Err = String>>(r: &PgRow, coluna: &str) -> sqlx::Result<T> {
    r.try_get::<&str, _>(coluna)?
        .parse()
        .map_err(|e: String| sqlx::Error::Decode(e.into()))
}

impl FromRow<'_, PgRow> for Linha<Objetivo> {
    fn from_row(r: &PgRow) -> sqlx::Result<Self> {
        Ok(Linha(Objetivo {
            id: r.try_get("id")?,
            titulo: r.try_get("titulo")?,
            descricao: r.try_get("descricao")?,
            mes: r.try_get("mes")?,
            status: ler(r, "status")?,
            ordem: r.try_get("ordem")?,
            excluido: r.try_get("excluido")?,
            revisao: Some(r.try_get("revisao")?),
        }))
    }
}

impl FromRow<'_, PgRow> for Linha<Lembrete> {
    fn from_row(r: &PgRow) -> sqlx::Result<Self> {
        Ok(Linha(Lembrete {
            id: r.try_get("id")?,
            objetivo_id: r.try_get("objetivo_id")?,
            data_hora: r.try_get::<NaiveDateTime, _>("data_hora")?,
            repeticao: ler(r, "repeticao")?,
            ativo: r.try_get("ativo")?,
            excluido: r.try_get("excluido")?,
            revisao: Some(r.try_get("revisao")?),
        }))
    }
}

impl FromRow<'_, PgRow> for Linha<Dia> {
    fn from_row(r: &PgRow) -> sqlx::Result<Self> {
        Ok(Linha(Dia {
            data: r.try_get("data")?,
            texto: r.try_get("texto")?,
            revisao: Some(r.try_get("revisao")?),
        }))
    }
}

/// As primeiras mudanças depois de `desde`, somando os três tipos até `MAX_ITENS`.
async fn mudancas(
    db: &mut PgConnection,
    conta: Uuid,
    desde: i64,
    atual: i64,
) -> Resultado<RespostaSincronizacao> {
    // última revisão desta página; sem linha, a página vai até o fim
    let corte: Option<i64> = sqlx::query_scalar(
        "select revisao from
           (select revisao from objetivos where conta_id = $1 and revisao > $2
            union all
            select revisao from lembretes where conta_id = $1 and revisao > $2
            union all
            select revisao from dias where conta_id = $1 and revisao > $2) m
         order by revisao offset $3 limit 1",
    )
    .bind(conta)
    .bind(desde)
    .bind(MAX_ITENS as i64 - 1)
    .fetch_optional(&mut *db)
    .await?;
    let ate = corte.unwrap_or(atual);

    let objetivos: Vec<Linha<Objetivo>> = sqlx::query_as(
        "select * from objetivos where conta_id = $1 and revisao > $2 and revisao <= $3 order by revisao",
    )
    .bind(conta)
    .bind(desde)
    .bind(ate)
    .fetch_all(&mut *db)
    .await?;
    let lembretes: Vec<Linha<Lembrete>> = sqlx::query_as(
        "select * from lembretes where conta_id = $1 and revisao > $2 and revisao <= $3 order by revisao",
    )
    .bind(conta)
    .bind(desde)
    .bind(ate)
    .fetch_all(&mut *db)
    .await?;
    let dias: Vec<Linha<Dia>> = sqlx::query_as(
        "select * from dias where conta_id = $1 and revisao > $2 and revisao <= $3 order by revisao",
    )
    .bind(conta)
    .bind(desde)
    .bind(ate)
    .fetch_all(db)
    .await?;
    Ok(RespostaSincronizacao {
        revisao: ate,
        tem_mais: ate < atual,
        objetivos: objetivos.into_iter().map(|l| l.0).collect(),
        lembretes: lembretes.into_iter().map(|l| l.0).collect(),
        dias: dias.into_iter().map(|l| l.0).collect(),
    })
}
