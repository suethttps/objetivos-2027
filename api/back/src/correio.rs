//! Envio do código por e-mail.

use std::{future::Future, pin::Pin, time::Duration};

use anyhow::Context;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};

use crate::config::{Smtp, Tls};

pub type Envio<'a> = Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send + 'a>>;

/// Quem entrega o código. Os testes usam um que só guarda as mensagens.
pub trait Correio: Send + Sync {
    fn enviar_codigo<'a>(&'a self, email: &'a str, codigo: &'a str) -> Envio<'a>;
}

pub struct CorreioSmtp {
    transporte: AsyncSmtpTransport<Tokio1Executor>,
    remetente: Mailbox,
}

impl CorreioSmtp {
    pub fn new(c: &Smtp) -> anyhow::Result<Self> {
        type T = AsyncSmtpTransport<Tokio1Executor>;
        let mut b = match c.tls {
            Tls::Nenhum => T::builder_dangerous(&c.host),
            Tls::StartTls => T::starttls_relay(&c.host)?,
            Tls::Direto => T::relay(&c.host)?,
        }
        .port(c.porta)
        .timeout(Some(Duration::from_secs(10)));
        if let (Some(u), Some(s)) = (&c.usuario, &c.senha) {
            b = b.credentials(Credentials::new(u.clone(), s.clone()));
        }
        Ok(Self {
            transporte: b.build(),
            remetente: c.remetente.parse().context("MAIL_FROM inválido")?,
        })
    }
}

impl Correio for CorreioSmtp {
    fn enviar_codigo<'a>(&'a self, email: &'a str, codigo: &'a str) -> Envio<'a> {
        Box::pin(async move {
            let msg = Message::builder()
                .from(self.remetente.clone())
                .to(email.parse()?)
                .subject(format!("{codigo} é o seu código do Objetivos 2027"))
                .header(ContentType::TEXT_PLAIN)
                .body(format!(
                    "Seu código para entrar no Objetivos 2027 é {codigo}.\n\n\
                     Ele vale por 10 minutos e só pode ser usado uma vez. Não o passe a ninguém.\n\
                     Se você não pediu o código, ignore este e-mail.\n"
                ))?;
            self.transporte.send(msg).await?;
            Ok(())
        })
    }
}
