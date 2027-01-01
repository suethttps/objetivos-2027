//! Configuração lida das variáveis de ambiente. Veja docs/desenvolvimento.md.

use std::{env, net::SocketAddr};

use anyhow::{Context, bail, ensure};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tls {
    Nenhum,
    StartTls,
    Direto,
}

pub struct Config {
    pub endereco: SocketAddr,
    pub database_url: String,
    pub segredo_codigos: String,
    pub proxy_confiavel: bool,
    pub smtp: Smtp,
}

pub struct Smtp {
    pub host: String,
    pub porta: u16,
    pub tls: Tls,
    pub usuario: Option<String>,
    pub senha: Option<String>,
    pub remetente: String,
}

fn obrigatoria(nome: &str) -> anyhow::Result<String> {
    opcional(nome).with_context(|| format!("defina a variável {nome}"))
}

fn opcional(nome: &str) -> Option<String> {
    env::var(nome).ok().filter(|v| !v.is_empty())
}

impl Config {
    pub fn do_ambiente() -> anyhow::Result<Self> {
        let segredo_codigos = obrigatoria("SEGREDO_CODIGOS")?;
        ensure!(
            segredo_codigos.len() >= 32,
            "SEGREDO_CODIGOS precisa de 32 caracteres ou mais"
        );
        Ok(Self {
            endereco: opcional("API_ENDERECO")
                .unwrap_or_else(|| "127.0.0.1:8080".into())
                .parse()
                .context("API_ENDERECO deve ser como 127.0.0.1:8080")?,
            database_url: obrigatoria("DATABASE_URL")?,
            segredo_codigos,
            proxy_confiavel: match opcional("PROXY_CONFIAVEL").as_deref() {
                None | Some("off") => false,
                Some("on") => true,
                Some(v) => bail!("PROXY_CONFIAVEL deve ser on ou off, e não {v}"),
            },
            smtp: Smtp {
                host: obrigatoria("SMTP_HOST")?,
                porta: obrigatoria("SMTP_PORT")?.parse().context("SMTP_PORT inválida")?,
                // sem valor, exige TLS: só o desenvolvimento desliga
                tls: match opcional("SMTP_TLS").as_deref() {
                    None | Some("starttls") => Tls::StartTls,
                    Some("tls") => Tls::Direto,
                    Some("off") => Tls::Nenhum,
                    Some(v) => bail!("SMTP_TLS deve ser starttls, tls ou off, e não {v}"),
                },
                usuario: opcional("SMTP_USER"),
                senha: opcional("SMTP_PASSWORD"),
                remetente: obrigatoria("MAIL_FROM")?,
            },
        })
    }
}
