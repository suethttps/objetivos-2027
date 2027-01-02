//! Objetivos 2027 para Linux.

mod avisos;
mod caderno;
mod cofre;
mod dia;
mod dialogos;
mod folhas;
mod linha;
mod pecas;
mod tema;
#[cfg(test)]
mod teste_tela;
mod textos;

use relm4::{
    RelmApp, adw,
    gtk::{
        self,
        gio::{self, prelude::*},
        glib::{self, variant::ToVariant},
    },
};
use std::path::PathBuf;

const AJUDA: &str = "Uso: objetivos2027 [opções]

  --mes N         Abre no mês N
  --dados PASTA   Usa outra pasta de dados e outra conta, para testes
  --remind        Mostra os avisos que venceram (chamado pelo systemd)
  --desinstalar   Cancela os avisos agendados e sai

OBJETIVOS_API define o endereço da API.";

/// A versão de desenvolvimento usa a API desta máquina.
pub const API: &str = if cfg!(debug_assertions) {
    "http://localhost:8080"
} else {
    "https://api-objetivos.customshop.com.br"
};

#[derive(Debug, Clone)]
pub struct Opcoes {
    pub pasta: PathBuf,
    /// Separa a janela, a conta e os avisos de cada pasta de dados.
    pub perfil: String,
    pub dados_proprios: bool,
    /// Falso nos testes, para não mexer no systemd da pessoa.
    pub agendar: bool,
}

impl Opcoes {
    fn nova(dados: Option<PathBuf>) -> Self {
        match dados {
            None => Self {
                pasta: glib::user_data_dir().join("objetivos2027"),
                perfil: "objetivos2027".into(),
                dados_proprios: false,
                agendar: true,
            },
            Some(p) => {
                let pasta = std::path::absolute(&p).unwrap_or(p);
                let id = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, pasta.as_os_str().as_encoded_bytes())
                    .simple()
                    .to_string();
                Self {
                    pasta,
                    perfil: format!("objetivos2027-{}", &id[..8]),
                    dados_proprios: true,
                    agendar: true,
                }
            }
        }
    }

    pub fn banco(&self) -> PathBuf {
        self.pasta.join("objetivos.db")
    }
}

enum Modo {
    Janela,
    Lembrar,
    Desinstalar,
}

fn ler_argumentos(
    args: impl Iterator<Item = String>,
) -> Result<(Modo, Option<i32>, Option<PathBuf>), String> {
    let (mut modo, mut mes, mut dados) = (Modo::Janela, None, None);
    let mut args = args.skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--remind" => modo = Modo::Lembrar,
            "--desinstalar" => modo = Modo::Desinstalar,
            "--dados" => dados = Some(args.next().ok_or("--dados precisa de uma pasta")?.into()),
            "--mes" => {
                let n = args
                    .next()
                    .and_then(|m| m.parse().ok())
                    .filter(|m| (1..=12).contains(m));
                mes = Some(n.ok_or("--mes precisa de um número de 1 a 12")?);
            }
            "--help" | "-h" => return Err(String::new()),
            _ => return Err(format!("opção desconhecida: {a}")),
        }
    }
    Ok((modo, mes, dados))
}

fn main() -> glib::ExitCode {
    let (modo, mes, dados) = match ler_argumentos(std::env::args()) {
        Ok(x) => x,
        Err(e) if e.is_empty() => {
            println!("{AJUDA}");
            return glib::ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{AJUDA}");
            return glib::ExitCode::FAILURE;
        }
    };
    let opcoes = Opcoes::nova(dados);
    let feito = match modo {
        Modo::Lembrar => avisos::lembrar(&opcoes),
        Modo::Desinstalar => avisos::desinstalar(&opcoes),
        Modo::Janela => abrir_janela(opcoes, mes),
    };
    match feito {
        Ok(()) => glib::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            glib::ExitCode::FAILURE
        }
    }
}

fn abrir_janela(opcoes: Opcoes, mes: Option<i32>) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&opcoes.pasta)?;
    glib::set_application_name("Objetivos 2027");
    // uma janela por pasta de dados: abrir de novo traz a que já existe
    let id = format!("io.github.suethttps.{}", opcoes.perfil.replace('-', ".p"));
    let app = adw::Application::new(Some(&id), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    app.connect_command_line(|app, linha| {
        app.activate();
        if let Some(janela) = gtk::prelude::GtkApplicationExt::active_window(app) {
            gtk::prelude::GtkWindowExt::present(&janela);
        }
        let args = linha
            .arguments()
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned());
        if let Ok((_, Some(mes), _)) = ler_argumentos(args) {
            app.activate_action("mes", Some(&mes.to_variant()));
        }
        glib::ExitCode::SUCCESS
    });
    let mut args = vec!["objetivos2027".to_string()];
    if let Some(m) = mes {
        args.extend(["--mes".into(), m.to_string()]);
    }
    RelmApp::from_app(app)
        .with_args(args)
        .run::<caderno::Caderno>(opcoes);
    Ok(())
}
