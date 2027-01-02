//! Os avisos com o app fechado: um temporizador do systemd chama este programa com `--remind`
//! nos horários marcados.

use crate::{Opcoes, folhas::folha, textos::agora};
use chrono::{NaiveDateTime, TimeDelta};
use objetivos_nucleo::{
    agenda::{self, Aviso},
    banco::Banco,
};
use relm4::gtk::{
    gio,
    glib::{self, variant::ToVariant},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    error::Error,
    fs,
    path::PathBuf,
    process::Command,
    rc::Rc,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

const FORMATO: &str = "%Y-%m-%dT%H:%M:%S";
/// Até quando vale atender um clique na notificação.
const ESPERA_CLIQUE: u32 = 30 * 60;

static FUNCIONA: AtomicBool = AtomicBool::new(true);
static AGENDADOS: Mutex<Option<Vec<NaiveDateTime>>> = Mutex::new(None);

/// Falso se não deu para agendar, como em um Linux sem systemd.
pub fn funcionam() -> bool {
    FUNCIONA.load(Ordering::Relaxed)
}

pub fn proximos(banco: &Banco, desde: NaiveDateTime) -> Result<Vec<Aviso>, Box<dyn Error>> {
    Ok(agenda::proximos(&banco.objetivos()?, &banco.lembretes()?, desde))
}

/// Deixa o temporizador igual aos avisos. Chama outros programas: use fora da thread da tela.
pub fn reagendar(opcoes: &Opcoes, avisos: &[Aviso]) {
    if !opcoes.agendar {
        return;
    }
    let mut horas: Vec<NaiveDateTime> = avisos.iter().map(|a| a.quando).collect();
    horas.dedup();
    let mut ultimos = AGENDADOS.lock().unwrap_or_else(PoisonError::into_inner);
    if ultimos.as_ref() == Some(&horas) {
        return;
    }
    let r = gravar(opcoes, &horas);
    if let Err(e) = &r {
        eprintln!("avisos: {e}");
    }
    FUNCIONA.store(r.is_ok(), Ordering::Relaxed);
    *ultimos = r.is_ok().then_some(horas);
}

fn pasta_systemd() -> PathBuf {
    glib::user_config_dir().join("systemd/user")
}

fn unidade(opcoes: &Opcoes) -> String {
    format!("{}-avisos", opcoes.perfil)
}

fn gravar(opcoes: &Opcoes, horas: &[NaiveDateTime]) -> Result<(), Box<dyn Error>> {
    let (pasta, nome) = (pasta_systemd(), unidade(opcoes));
    if horas.is_empty() {
        return desinstalar(opcoes);
    }
    // o systemd trata % e " de um jeito próprio
    let citar = |s: &str| {
        format!(
            "\"{}\"",
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('%', "%%")
                .replace('$', "$$")
        )
    };
    let programa = std::env::current_exe()?;
    let mut comando = format!("{} --remind", citar(&programa.to_string_lossy()));
    if opcoes.dados_proprios {
        comando += &format!(" --dados {}", citar(&opcoes.pasta.to_string_lossy()));
    }
    let quando: String = horas
        .iter()
        .map(|h| format!("OnCalendar={}\n", h.format("%Y-%m-%d %H:%M:%S")))
        .collect();
    fs::create_dir_all(&pasta)?;
    fs::write(
        pasta.join(format!("{nome}.service")),
        format!("[Unit]\nDescription=Avisos do Objetivos 2027\n\n[Service]\nExecStart={comando}\n"),
    )?;
    // Persistent: com o computador desligado na hora, avisa ao ligar
    fs::write(
        pasta.join(format!("{nome}.timer")),
        format!(
            "[Unit]\nDescription=Horários dos avisos do Objetivos 2027\n\n[Timer]\n{quando}AccuracySec=1s\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n"
        ),
    )?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", &format!("{nome}.timer")])?;
    systemctl(&["restart", &format!("{nome}.timer")])
}

pub fn desinstalar(opcoes: &Opcoes) -> Result<(), Box<dyn Error>> {
    let (pasta, nome) = (pasta_systemd(), unidade(opcoes));
    let timer = pasta.join(format!("{nome}.timer"));
    if timer.exists() {
        systemctl(&["disable", "--now", &format!("{nome}.timer")])?;
        fs::remove_file(timer)?;
        let _ = fs::remove_file(pasta.join(format!("{nome}.service")));
        systemctl(&["daemon-reload"])?;
    }
    Ok(())
}

fn systemctl(args: &[&str]) -> Result<(), Box<dyn Error>> {
    let r = Command::new("systemctl").arg("--user").args(args).output()?;
    if r.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&r.stderr).trim().into())
    }
}

/// A pessoa mudou algo: o que já passou não deve avisar atrasado.
pub fn marcar(banco: &Banco, quando: NaiveDateTime) {
    let _ = banco.ajustar("ultimo_aviso", &quando.format(FORMATO).to_string());
}

/// Os avisos que venceram desde a última vez.
pub fn vencidos(banco: &Banco, agora: NaiveDateTime) -> Result<Vec<Aviso>, Box<dyn Error>> {
    let desde = banco
        .ajuste("ultimo_aviso")?
        .and_then(|v| NaiveDateTime::parse_from_str(&v, FORMATO).ok())
        .unwrap_or(agora - TimeDelta::minutes(1));
    let mut avisos = proximos(banco, desde)?;
    avisos.retain(|a| a.quando <= agora);
    // depois de dias desligado, um aviso por objetivo basta
    avisos.reverse();
    let mut vistos = std::collections::HashSet::new();
    avisos.retain(|a| vistos.insert(a.objetivo_id));
    avisos.reverse();
    Ok(avisos)
}

/// O modo `--remind`: mostra o que venceu, renova os horários e espera cliques.
pub fn lembrar(opcoes: &Opcoes) -> Result<(), Box<dyn Error>> {
    let banco = Banco::abrir(&opcoes.banco(), |_| ())?;
    let agora = agora();
    let avisos = vencidos(&banco, agora)?;
    let mostrados = if avisos.is_empty() {
        None
    } else {
        Some(mostrar(&avisos)?)
    };
    marcar(&banco, agora);
    // os que se repetem têm prazo: cada aviso renova
    reagendar(opcoes, &proximos(&banco, agora)?);
    drop(banco);
    if let Some((conexao, ids)) = mostrados {
        esperar_clique(opcoes, &conexao, ids);
    }
    Ok(())
}

type Mostrados = (gio::DBusConnection, HashMap<u32, i32>);
const SERVICO: &str = "org.freedesktop.Notifications";
const CAMINHO: &str = "/org/freedesktop/Notifications";

fn mostrar(avisos: &[Aviso]) -> Result<Mostrados, Box<dyn Error>> {
    let c = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let mut ids = HashMap::new();
    for a in avisos {
        let texto = format!("Objetivo de {}", folha(a.mes).nome.to_lowercase());
        let extras: HashMap<String, glib::Variant> =
            HashMap::from([("desktop-entry".into(), "objetivos2027".to_variant())]);
        let corpo = (
            "Objetivos 2027",
            0u32,
            "objetivos2027",
            &a.titulo,
            &texto,
            vec!["default", "Abrir"],
            extras,
            -1i32,
        )
            .to_variant();
        let r = c.call_sync(
            Some(SERVICO),
            CAMINHO,
            SERVICO,
            "Notify",
            Some(&corpo),
            None,
            gio::DBusCallFlags::NONE,
            10_000,
            gio::Cancellable::NONE,
        )?;
        if let Some((id,)) = r.get::<(u32,)>() {
            ids.insert(id, a.mes);
        }
    }
    Ok((c, ids))
}

fn esperar_clique(opcoes: &Opcoes, c: &gio::DBusConnection, ids: HashMap<u32, i32>) {
    let laco = glib::MainLoop::new(None, false);
    let ids = Rc::new(RefCell::new(ids));
    let (l, op) = (laco.clone(), opcoes.clone());
    #[allow(deprecated)]
    let _escuta = c.signal_subscribe(
        Some(SERVICO),
        Some(SERVICO),
        None,
        Some(CAMINHO),
        None,
        gio::DBusSignalFlags::NONE,
        move |_, _, _, _, sinal, v| {
            let id = v.child_value(0).get::<u32>().unwrap_or(0);
            match (sinal, ids.borrow().get(&id)) {
                ("ActionInvoked", Some(mes)) => abrir(&op, *mes),
                ("NotificationClosed", Some(_)) => {}
                _ => return,
            }
            ids.borrow_mut().remove(&id);
            if ids.borrow().is_empty() {
                l.quit();
            }
        },
    );
    let l = laco.clone();
    glib::timeout_add_seconds_local_once(ESPERA_CLIQUE, move || l.quit());
    laco.run();
}

/// Abre o app fora deste serviço, que termina em seguida.
fn abrir(opcoes: &Opcoes, mes: i32) {
    let Ok(programa) = std::env::current_exe() else {
        return;
    };
    let mut c = Command::new("systemd-run");
    c.args(["--user", "--collect", "--quiet"])
        .arg(programa)
        .arg("--mes")
        .arg(mes.to_string());
    if opcoes.dados_proprios {
        c.arg("--dados").arg(&opcoes.pasta);
    }
    if let Err(e) = c.status() {
        eprintln!("avisos: {e}");
    }
}
