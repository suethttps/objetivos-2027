//! Login com código por e-mail e a sessão de cada aparelho. Regras em docs/login.md.

use std::net::{IpAddr, SocketAddr};

use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};
use base64ct::{Base64UrlUnpadded, Encoding};
use hmac::{Hmac, KeyInit, Mac};
use lettre::Address;
use objetivos_core::{Plataforma, texto};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    erro::{Corpo, Falha, Resultado},
    rotas::Estado,
};

const MAX_TENTATIVAS: i32 = 5;
const PEDIDOS_POR_EMAIL: i64 = 5;
const PEDIDOS_POR_ORIGEM: i64 = 30;
/// Ao passar disso, os aparelhos usados há mais tempo saem da conta.
const MAX_APARELHOS: i64 = 100;

// ---------- pedir o código ----------

#[derive(Deserialize)]
pub struct PedidoCodigo {
    email: String,
}

pub async fn pedir_codigo(
    State(e): State<Estado>,
    Origem(origem): Origem,
    Corpo(p): Corpo<PedidoCodigo>,
) -> Resultado<StatusCode> {
    let email = normalizar_email(&p.email)?;
    let codigo = novo_codigo();

    let mut tx = e.banco.begin().await?;
    for (coluna, valor, limite) in [
        ("email", &email, PEDIDOS_POR_EMAIL),
        ("origem", &origem, PEDIDOS_POR_ORIGEM),
    ] {
        // a trava impede que pedidos simultâneos passem juntos do limite
        sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("{coluna}:{valor}"))
            .execute(&mut *tx)
            .await?;
        let (total, espera): (i64, Option<f64>) = sqlx::query_as(
            "select count(*), extract(epoch from min(criado_em) + interval '1 hour' - now())::float8
             from pedidos_codigo
             where case $1 when 'email' then email else origem end = $2
               and criado_em > now() - interval '1 hour'",
        )
        .bind(coluna)
        .bind(valor)
        .fetch_one(&mut *tx)
        .await?;
        if total >= limite {
            return Err(Falha::MuitosPedidos(espera.unwrap_or(0.0).ceil() as i64));
        }
    }
    sqlx::query("insert into pedidos_codigo (email, origem) values ($1, $2)")
        .bind(&email)
        .bind(&origem)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into codigos (email, hash, expira_em) values ($1, $2, now() + interval '10 minutes')
         on conflict (email) do update
         set hash = excluded.hash, expira_em = excluded.expira_em, tentativas = 0",
    )
    .bind(&email)
    .bind(&assinar(&e.segredo, &email, &codigo).finalize().into_bytes()[..])
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    limpar_vencidos(&e).await;
    if let Err(erro) = e.correio.enviar_codigo(&email, &codigo).await {
        tracing::error!(%erro, "não foi possível enviar o código");
        return Err(Falha::Indisponivel);
    }
    Ok(StatusCode::ACCEPTED)
}

async fn limpar_vencidos(e: &Estado) {
    for sql in [
        "delete from pedidos_codigo where criado_em < now() - interval '1 hour'",
        "delete from codigos where expira_em < now()",
    ] {
        if let Err(erro) = sqlx::query(sql).execute(&e.banco).await {
            tracing::warn!(%erro, "falha ao limpar códigos vencidos");
        }
    }
}

// ---------- entrar e sair ----------

#[derive(Deserialize)]
pub struct PedidoSessao {
    email: String,
    codigo: String,
    aparelho: NovoAparelho,
}

#[derive(Deserialize)]
struct NovoAparelho {
    nome: String,
    plataforma: Plataforma,
}

#[derive(Serialize)]
pub struct NovaSessao {
    token: String,
    conta_criada: bool,
    aparelho_id: Uuid,
}

pub async fn entrar(State(e): State<Estado>, Corpo(p): Corpo<PedidoSessao>) -> Resultado<Json<NovaSessao>> {
    let email = normalizar_email(&p.email)?;
    if p.codigo.len() != 6 || !p.codigo.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Falha::Invalido("o código tem 6 dígitos".into()));
    }
    let nome = p.aparelho.nome.trim();
    texto("o nome do aparelho", nome, 60).map_err(Falha::Invalido)?;
    if nome.is_empty() {
        return Err(Falha::Invalido("o nome do aparelho é obrigatório".into()));
    }

    let mut tx = e.banco.begin().await?;
    // `for update`: tentativas simultâneas contam uma por vez
    let (hash, tentativas): (Vec<u8>, i32) = sqlx::query_as(
        "select hash, tentativas from codigos where email = $1 and expira_em > now() for update",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Falha::CodigoInvalido)?;
    if tentativas >= MAX_TENTATIVAS {
        return Err(Falha::CodigoInvalido);
    }
    if assinar(&e.segredo, &email, &p.codigo)
        .verify_slice(&hash)
        .is_err()
    {
        sqlx::query("update codigos set tentativas = tentativas + 1 where email = $1")
            .bind(&email)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Err(Falha::CodigoInvalido);
    }

    sqlx::query("delete from codigos where email = $1")
        .bind(&email)
        .execute(&mut *tx)
        .await?;
    let conta_criada = sqlx::query("insert into contas (id, email) values ($1, $2) on conflict do nothing")
        .bind(Uuid::now_v7())
        .bind(&email)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 1;
    let conta_id: Uuid = sqlx::query_scalar("select id from contas where email = $1")
        .bind(&email)
        .fetch_one(&mut *tx)
        .await?;

    let token = novo_token();
    let aparelho_id = Uuid::now_v7();
    sqlx::query(
        "insert into sessoes (id, conta_id, token_hash, nome, plataforma) values ($1, $2, $3, $4, $5)",
    )
    .bind(aparelho_id)
    .bind(conta_id)
    .bind(hash_token(&token))
    .bind(nome)
    .bind(p.aparelho.plataforma.as_str())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "delete from sessoes where id in
         (select id from sessoes where conta_id = $1 and id <> $2 order by usada_em desc offset $3)",
    )
    .bind(conta_id)
    .bind(aparelho_id)
    .bind(MAX_APARELHOS - 1)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(NovaSessao {
        token,
        conta_criada,
        aparelho_id,
    }))
}

pub async fn sair(s: Sessao, State(e): State<Estado>) -> Resultado<StatusCode> {
    sqlx::query("delete from sessoes where id = $1")
        .bind(s.id)
        .execute(&e.banco)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sessão do aparelho que fez a chamada. Exigir este parâmetro exige o login.
pub struct Sessao {
    pub id: Uuid,
    pub conta_id: Uuid,
}

impl FromRequestParts<Estado> for Sessao {
    type Rejection = Falha;

    async fn from_request_parts(p: &mut Parts, e: &Estado) -> Result<Self, Falha> {
        let token = p
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split_once(' '))
            .filter(|(tipo, _)| tipo.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim())
            .ok_or(Falha::SemSessao)?;
        let (id, conta_id) = sqlx::query_as(
            "update sessoes set usada_em = now() where token_hash = $1 returning id, conta_id",
        )
        .bind(hash_token(token))
        .fetch_optional(&e.banco)
        .await?
        .ok_or(Falha::SemSessao)?;
        Ok(Self { id, conta_id })
    }
}

// ---------- origem do pedido ----------

/// IP de quem chamou, para limitar os envios. No IPv6 vale a rede /64, que é o que
/// uma conexão doméstica recebe.
pub struct Origem(String);

impl FromRequestParts<Estado> for Origem {
    type Rejection = Falha;

    async fn from_request_parts(p: &mut Parts, e: &Estado) -> Result<Self, Falha> {
        let conexao = p.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
        // o último endereço é o que o nosso proxy acrescentou; os anteriores podem ser forjados
        let do_proxy = || {
            let ultimo = p.headers.get_all("x-forwarded-for").iter().next_back()?;
            ultimo.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
        };
        let ip = if e.proxy_confiavel {
            do_proxy().or(conexao)
        } else {
            conexao
        };
        Ok(Origem(ip.map(rede).unwrap_or_else(|| "desconhecida".into())))
    }
}

fn rede(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
    }
}

// ---------- códigos e tokens ----------

fn normalizar_email(email: &str) -> Resultado<String> {
    let email = email.trim().to_lowercase();
    if email.len() > 254 || email.parse::<Address>().is_err() {
        return Err(Falha::Invalido("e-mail inválido".into()));
    }
    Ok(email)
}

fn novo_codigo() -> String {
    loop {
        let mut b = [0u8; 4];
        getrandom::fill(&mut b).expect("gerador aleatório do sistema");
        let n = u32::from_le_bytes(b);
        // descarta a sobra para todos os códigos terem a mesma chance
        if n < 4_294_000_000 {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

fn novo_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("gerador aleatório do sistema");
    Base64UrlUnpadded::encode_string(&b)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn assinar(segredo: &str, email: &str, codigo: &str) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(segredo.as_bytes()).expect("HMAC aceita qualquer chave");
    m.update(email.as_bytes());
    m.update(b"\0");
    m.update(codigo.as_bytes());
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_normalizado() {
        assert_eq!(
            normalizar_email(" Pessoa@Example.com ").unwrap(),
            "pessoa@example.com"
        );
        for ruim in ["", "pessoa", "a@", "a@b\r\nBcc: c@d.com", "Nome <a@b.com>"] {
            assert!(normalizar_email(ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn origem_agrupa_ipv6() {
        assert_eq!(rede("192.0.2.1".parse().unwrap()), "192.0.2.1");
        assert_eq!(rede("::ffff:192.0.2.1".parse().unwrap()), "192.0.2.1");
        assert_eq!(
            rede("2001:db8:1:2:3:4:5:6".parse().unwrap()),
            rede("2001:db8:1:2::9".parse().unwrap())
        );
    }
}
