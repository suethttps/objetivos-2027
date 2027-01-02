//! Chamadas descritas em contracts/openapi.yaml.

use objetivos_core::{PedidoSincronizacao, RespostaSincronizacao};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fmt, time::Duration};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum Erro {
    /// `codigo` é o identificador estável do contrato.
    Api {
        codigo: String,
        mensagem: String,
    },
    SemConexao,
    Resposta(String),
    Banco(String),
}

impl Erro {
    pub fn codigo(&self) -> &str {
        match self {
            Self::Api { codigo, .. } => codigo,
            _ => "",
        }
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { mensagem, .. } => f.write_str(mensagem),
            Self::SemConexao => f.write_str("Sem conexão com a API"),
            Self::Resposta(e) => write!(f, "A API respondeu algo inesperado: {e}"),
            Self::Banco(e) => write!(f, "Não foi possível gravar neste computador: {e}"),
        }
    }
}

impl std::error::Error for Erro {}

impl From<rusqlite::Error> for Erro {
    fn from(e: rusqlite::Error) -> Self {
        Self::Banco(e.to_string())
    }
}

impl From<ureq::Error> for Erro {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::Json(e) => Self::Resposta(e.to_string()),
            _ => Self::SemConexao,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NovaSessao {
    pub token: String,
    pub conta_criada: bool,
    pub aparelho_id: Uuid,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Aparelho {
    pub id: Uuid,
    pub nome: String,
    pub plataforma: String,
    pub atual: bool,
    pub usado_em: chrono::DateTime<chrono::Utc>,
}

/// As chamadas esperam a resposta: use fora da thread da tela.
pub trait Api: Send + Sync {
    fn pedir_codigo(&self, email: &str) -> Result<(), Erro>;
    fn entrar(&self, email: &str, codigo: &str, nome_aparelho: &str) -> Result<NovaSessao, Erro>;
    fn sair(&self, token: &str) -> Result<(), Erro>;
    fn excluir_conta(&self, token: &str) -> Result<(), Erro>;
    fn aparelhos(&self, token: &str) -> Result<Vec<Aparelho>, Erro>;
    fn desconectar(&self, token: &str, aparelho: Uuid) -> Result<(), Erro>;
    fn sincronizar(&self, token: &str, pedido: &PedidoSincronizacao) -> Result<RespostaSincronizacao, Erro>;
}

pub struct ClienteApi {
    http: ureq::Agent,
    endereco: String,
}

type Resposta = ureq::http::Response<ureq::Body>;

impl ClienteApi {
    pub fn new(endereco: &str) -> Self {
        let http = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            http,
            endereco: endereco.trim_end_matches('/').into(),
        }
    }

    fn post(&self, rota: &str, token: Option<&str>, corpo: &impl Serialize) -> Result<Resposta, Erro> {
        let mut p = self.http.post(format!("{}/api/{rota}", self.endereco));
        if let Some(t) = token {
            p = p.header("Authorization", format!("Bearer {t}"));
        }
        conferir(p.send_json(corpo)?)
    }

    fn delete(&self, rota: &str, token: &str) -> Result<(), Erro> {
        let p = self.http.delete(format!("{}/api/{rota}", self.endereco));
        conferir(p.header("Authorization", format!("Bearer {token}")).call()?).map(|_| ())
    }
}

fn conferir(mut r: Resposta) -> Result<Resposta, Erro> {
    #[derive(Deserialize)]
    struct Corpo {
        codigo: String,
        mensagem: String,
    }
    if r.status().is_success() {
        return Ok(r);
    }
    let status = r.status().as_u16();
    // pode não ser da API, como a resposta de um proxy
    Err(match r.body_mut().read_json::<Corpo>() {
        Ok(c) => Erro::Api {
            codigo: c.codigo,
            mensagem: c.mensagem,
        },
        Err(_) => Erro::Api {
            codigo: "desconhecido".into(),
            mensagem: format!("A API respondeu {status}"),
        },
    })
}

fn json<T: DeserializeOwned>(mut r: Resposta) -> Result<T, Erro> {
    // uma página cheia de textos longos passa do limite padrão de 10 MB
    Ok(r.body_mut().with_config().limit(100 * 1024 * 1024).read_json()?)
}

impl Api for ClienteApi {
    fn pedir_codigo(&self, email: &str) -> Result<(), Erro> {
        self.post("auth/codigo", None, &serde_json::json!({ "email": email }))
            .map(|_| ())
    }

    fn entrar(&self, email: &str, codigo: &str, nome: &str) -> Result<NovaSessao, Erro> {
        let corpo = serde_json::json!({
            "email": email, "codigo": codigo, "aparelho": { "nome": nome, "plataforma": "linux" }
        });
        json(self.post("auth/sessao", None, &corpo)?)
    }

    fn sair(&self, token: &str) -> Result<(), Erro> {
        self.delete("auth/sessao", token)
    }

    fn excluir_conta(&self, token: &str) -> Result<(), Erro> {
        self.delete("conta", token)
    }

    fn aparelhos(&self, token: &str) -> Result<Vec<Aparelho>, Erro> {
        #[derive(Deserialize)]
        struct Lista {
            aparelhos: Vec<Aparelho>,
        }
        let p = self.http.get(format!("{}/api/conta/aparelhos", self.endereco));
        let r = conferir(p.header("Authorization", format!("Bearer {token}")).call()?)?;
        Ok(json::<Lista>(r)?.aparelhos)
    }

    fn desconectar(&self, token: &str, aparelho: Uuid) -> Result<(), Erro> {
        self.delete(&format!("conta/aparelhos/{aparelho}"), token)
    }

    fn sincronizar(&self, token: &str, pedido: &PedidoSincronizacao) -> Result<RespostaSincronizacao, Erro> {
        json(self.post("sincronizacao", Some(token), pedido)?)
    }
}
