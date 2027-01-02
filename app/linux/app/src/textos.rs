//! Datas e recados em português, sem depender do idioma do sistema.

use crate::folhas::folha;
use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use objetivos_nucleo::{Repeticao, StatusObjetivo, sincronizador::Situacao};

const SEMANA: [&str; 7] = [
    "domingo",
    "segunda-feira",
    "terça-feira",
    "quarta-feira",
    "quinta-feira",
    "sexta-feira",
    "sábado",
];

pub const REPETICOES: [(Repeticao, &str); 4] = [
    (Repeticao::Nenhuma, "Não repetir"),
    (Repeticao::Diaria, "Todo dia"),
    (Repeticao::Semanal, "Toda semana"),
    (Repeticao::Mensal, "Todo mês"),
];

pub const SITUACOES: [(StatusObjetivo, &str); 3] = [
    (StatusObjetivo::Pendente, "Pendente"),
    (StatusObjetivo::EmAndamento, "Em andamento"),
    (StatusObjetivo::Concluido, "Concluído"),
];

pub fn agora() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

pub fn mes_minusculo(mes: i32) -> String {
    folha(mes).nome.to_lowercase()
}

pub fn semana(d: NaiveDate) -> &'static str {
    SEMANA[d.weekday().num_days_from_sunday() as usize]
}

/// "sáb", "seg": as três primeiras letras.
pub fn semana_curta(d: NaiveDate) -> String {
    semana(d).chars().take(3).collect()
}

pub fn dia(d: NaiveDate) -> String {
    format!(
        "{}, {} de {}",
        semana(d),
        d.day(),
        mes_minusculo(d.month() as i32)
    )
}

pub fn quando(q: NaiveDateTime) -> String {
    format!("{} às {:02}:{:02}", dia(q.date()), q.hour(), q.minute())
}

pub fn quando_curto(q: NaiveDateTime) -> String {
    let mes: String = mes_minusculo(q.month() as i32).chars().take(3).collect();
    format!("{} de {mes}, {:02}:{:02}", q.day(), q.hour(), q.minute())
}

pub fn repete(r: Repeticao) -> String {
    match REPETICOES.iter().find(|x| x.0 == r) {
        Some((Repeticao::Nenhuma, _)) | None => String::new(),
        Some((_, nome)) => format!(", {}", nome.to_lowercase()),
    }
}

pub fn resumo(total: usize, feitos: usize, dias: usize) -> String {
    let objetivos = match (total, feitos) {
        (0, _) => "Folha em branco".into(),
        (t, f) if t == f => "Tudo riscado. Folha completa!".into(),
        (1, 0) => "1 coisa para fazer acontecer".into(),
        (t, 0) => format!("{t} coisas para fazer acontecer"),
        (t, 1) => format!("1 de {t} riscado"),
        (t, f) => format!("{f} de {t} riscados"),
    };
    match dias {
        0 => objetivos,
        1 => format!("{objetivos}  ·  1 dia escrito"),
        n => format!("{objetivos}  ·  {n} dias escritos"),
    }
}

pub fn situacao(s: &Situacao, ultima_vez: Option<NaiveDateTime>) -> String {
    match s {
        Situacao::SemConta => "Entrar para sincronizar".into(),
        Situacao::Sincronizando => "Sincronizando…".into(),
        Situacao::SemConexao => "Sem conexão; tenta de novo sozinho".into(),
        Situacao::SessaoEncerrada => "A sessão terminou. Entre de novo".into(),
        Situacao::Erro(e) => e.clone(),
        Situacao::EmDia => match ultima_vez {
            Some(v) => format!("Sincronizado às {}", v.format("%H:%M")),
            None => "Conectado".into(),
        },
    }
}
