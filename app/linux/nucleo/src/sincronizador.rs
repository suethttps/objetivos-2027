//! Cuida da conta e troca as mudanças com a API, uma operação por vez.

use crate::{
    api::{Aparelho, Api, Erro},
    banco::Banco,
};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use uuid::Uuid;

/// Guarda a sessão.
pub trait Cofre: Send + Sync {
    fn ler(&self) -> Option<String>;
    fn gravar(&self, token: &str) -> Result<(), Erro>;
    fn apagar(&self);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Situacao {
    SemConta,
    Sincronizando,
    EmDia,
    SemConexao,
    SessaoEncerrada,
    Erro(String),
}

pub struct Sincronizador {
    banco: Arc<Banco>,
    api: Box<dyn Api>,
    cofre: Box<dyn Cofre>,
    nome_aparelho: String,
    trava: Mutex<()>,
    situacao: Mutex<Situacao>,
    ao_mudar: Box<dyn Fn(Situacao) + Send + Sync>,
}

pub(crate) fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sincronizador {
    pub fn new(
        banco: Arc<Banco>,
        api: Box<dyn Api>,
        cofre: Box<dyn Cofre>,
        nome_aparelho: &str,
        ao_mudar: impl Fn(Situacao) + Send + Sync + 'static,
    ) -> Self {
        let situacao = if cofre.ler().is_some() {
            Situacao::EmDia
        } else {
            Situacao::SemConta
        };
        Self {
            banco,
            api,
            cofre,
            nome_aparelho: nome_aparelho.into(),
            trava: Mutex::new(()),
            situacao: Mutex::new(situacao),
            ao_mudar: Box::new(ao_mudar),
        }
    }

    pub fn situacao(&self) -> Situacao {
        travar(&self.situacao).clone()
    }

    pub fn tem_conta(&self) -> bool {
        self.cofre.ler().is_some()
    }

    pub fn email(&self) -> Option<String> {
        self.cofre.ler()?;
        self.banco.ajuste("email").ok().flatten()
    }

    pub fn pedir_codigo(&self, email: &str) -> Result<(), Erro> {
        self.api.pedir_codigo(email.trim())
    }

    pub fn entrar(&self, email: &str, codigo: &str) -> Result<(), Erro> {
        let email = email.trim().to_lowercase();
        {
            let _uma = travar(&self.trava);
            let s = self.api.entrar(&email, codigo.trim(), &self.nome_aparelho)?;
            self.banco.entrar_na_conta(&email, s.conta_criada)?;
            self.cofre.gravar(&s.token)?;
        }
        self.sincronizar();
        Ok(())
    }

    /// Os objetivos continuam neste computador. Sem conexão, sai só daqui.
    pub fn sair(&self) -> Result<(), Erro> {
        self.encerrar(|t| match self.api.sair(t) {
            Err(Erro::SemConexao) => Ok(()),
            r => r,
        })
    }

    pub fn excluir_conta(&self) -> Result<(), Erro> {
        self.encerrar(|t| self.api.excluir_conta(t))
    }

    fn encerrar(&self, chamada: impl Fn(&str) -> Result<(), Erro>) -> Result<(), Erro> {
        let _uma = travar(&self.trava);
        let Some(token) = self.cofre.ler() else {
            return Ok(());
        };
        match chamada(&token) {
            Err(e) if e.codigo() != "sem_sessao" => return Err(e),
            _ => self.cofre.apagar(),
        }
        self.mudar(Situacao::SemConta);
        Ok(())
    }

    pub fn aparelhos(&self) -> Result<Vec<Aparelho>, Erro> {
        self.api.aparelhos(&self.cofre.ler().unwrap_or_default())
    }

    pub fn desconectar(&self, aparelho: Uuid) -> Result<(), Erro> {
        self.api
            .desconectar(&self.cofre.ler().unwrap_or_default(), aparelho)
    }

    /// O resultado fica na situação, inclusive os erros.
    pub fn sincronizar(&self) {
        let _uma = travar(&self.trava);
        let Some(token) = self.cofre.ler() else { return };
        self.mudar(Situacao::Sincronizando);
        self.mudar(match self.trocar(&token) {
            Ok(()) => Situacao::EmDia,
            Err(e) if e.codigo() == "sem_sessao" => {
                self.cofre.apagar();
                Situacao::SessaoEncerrada
            }
            Err(Erro::SemConexao) => Situacao::SemConexao,
            Err(e) => Situacao::Erro(e.to_string()),
        });
    }

    fn trocar(&self, token: &str) -> Result<(), Erro> {
        let mut recomecou = false;
        loop {
            let envio = self.banco.ler_pendentes()?;
            match self.api.sincronizar(token, &envio.pedido) {
                Ok(r) => {
                    let tem_mais = r.tem_mais;
                    self.banco.aplicar(r, &envio)?;
                    if !tem_mais && !self.banco.tem_pendentes()? {
                        return Ok(());
                    }
                }
                Err(e) if e.codigo() == "revisao_desconhecida" && !recomecou => {
                    recomecou = true;
                    self.banco.recomecar_do_zero()?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn mudar(&self, s: Situacao) {
        *travar(&self.situacao) = s.clone();
        (self.ao_mudar)(s);
    }
}
