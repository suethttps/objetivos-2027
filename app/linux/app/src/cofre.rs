//! Guarda a sessão no Secret Service (GNOME Keyring, KWallet). Sem ele, como no WSL, usa um
//! arquivo que só esta pessoa pode ler.

use objetivos_nucleo::{api::Erro, sincronizador::Cofre};
use secret_service::{EncryptionType, blocking::SecretService};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

pub struct CofreLinux {
    perfil: String,
    arquivo: PathBuf,
    /// Lido uma vez só: a tela pergunta pela conta a toda hora.
    lido: Mutex<Option<String>>,
}

type Falha = secret_service::Error;

impl CofreLinux {
    pub fn abrir(perfil: &str, arquivo: PathBuf) -> Self {
        let c = Self {
            perfil: perfil.into(),
            arquivo,
            lido: Mutex::new(None),
        };
        let token = c
            .ler_servico()
            .ok()
            .flatten()
            .or_else(|| fs::read_to_string(&c.arquivo).ok());
        *c.trava() = token.filter(|t| !t.is_empty());
        c
    }

    fn trava(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.lido.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn atributos(&self) -> HashMap<&str, &str> {
        HashMap::from([("aplicativo", "objetivos2027"), ("perfil", self.perfil.as_str())])
    }

    fn ler_servico(&self) -> Result<Option<String>, Falha> {
        let s = SecretService::connect(EncryptionType::Dh)?;
        let c = s.get_default_collection()?;
        c.ensure_unlocked().or_else(|_| c.unlock())?;
        let itens = c.search_items(self.atributos())?;
        let Some(item) = itens.first() else {
            return Ok(None);
        };
        Ok(String::from_utf8(item.get_secret()?).ok())
    }

    fn gravar_servico(&self, token: &str) -> Result<(), Falha> {
        let s = SecretService::connect(EncryptionType::Dh)?;
        let c = s.get_default_collection()?;
        c.ensure_unlocked().or_else(|_| c.unlock())?;
        c.create_item(
            "Objetivos 2027",
            self.atributos(),
            token.as_bytes(),
            true,
            "text/plain",
        )?;
        Ok(())
    }

    fn apagar_servico(&self) -> Result<(), Falha> {
        let s = SecretService::connect(EncryptionType::Dh)?;
        for item in s.get_default_collection()?.search_items(self.atributos())? {
            item.delete()?;
        }
        Ok(())
    }

    fn gravar_arquivo(&self, token: &str) -> std::io::Result<()> {
        // recriado para valer a permissão
        let _ = fs::remove_file(&self.arquivo);
        let mut a = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&self.arquivo)?;
        a.write_all(token.as_bytes())
    }
}

impl Cofre for CofreLinux {
    fn ler(&self) -> Option<String> {
        self.trava().clone()
    }

    fn gravar(&self, token: &str) -> Result<(), Erro> {
        if self.gravar_servico(token).is_ok() {
            let _ = fs::remove_file(&self.arquivo);
        } else {
            self.gravar_arquivo(token)
                .map_err(|e| Erro::Banco(e.to_string()))?;
        }
        *self.trava() = Some(token.into());
        Ok(())
    }

    fn apagar(&self) {
        *self.trava() = None;
        let _ = self.apagar_servico();
        let _ = fs::remove_file(&self.arquivo);
    }
}
