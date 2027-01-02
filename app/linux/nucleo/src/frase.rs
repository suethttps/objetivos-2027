//! A data escrita no texto do objetivo, como "Ler 2 livros, todo domingo às 18h". Regras em
//! docs/lembretes.md.

use crate::{Lembrete, Objetivo, Repeticao};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime};
use fancy_regex::{Captures, Regex};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use uuid::Uuid;

const HORA_PADRAO: u32 = 9;

// "dia 10h" e "todo dia 7:30" trazem uma hora, não um dia do mês
static PADRAO: LazyLock<Regex> = LazyLock::new(|| {
    let quando = concat!(
        r"(?<toda>tod[oa]s? (?:[oa]s )?)(?:",
        r"(?<semana>domingo|segunda|ter[çc]a|quarta|quinta|sexta|s[áa]bado)(?:-feira)?s?(?!\p{L})",
        r"|dias?(?!\p{L})(?: (?<todo_dia>[0-9]{1,2})º?(?![0-9:h]))?)",
        r"|(?<amanha>amanh[ãa])(?!\p{L})",
        r"|(?<hoje>hoje)(?!\p{L})",
        r"|dia (?<dia>[0-9]{1,2})º?(?![0-9:h])",
    );
    let hora = concat!(
        r",? [àa]s (?<h1>[0-9]{1,2})(?:h(?<m1>[0-9]{2})?|:(?<m2>[0-9]{2}))?(?![\p{N}\p{L}])",
        r"|,? (?<h2>[0-9]{1,2})(?:h(?<m3>[0-9]{2})?|:(?<m4>[0-9]{2}))(?![\p{N}\p{L}])",
    );
    Regex::new(&format!(r"(?i)(?<![\p{{L}}\p{{N}}-])(?:{quando})(?:{hora})?")).expect("padrão válido")
});

#[derive(Debug, Clone, PartialEq)]
pub struct Frase {
    /// Posição do trecho no texto, em bytes.
    pub inicio: usize,
    pub texto: String,
    pub quando: NaiveDateTime,
    pub repeticao: Repeticao,
    /// "hoje" e "amanhã" valem para o dia em que foram escritas.
    pub relativa: bool,
}

fn achar(texto: &str) -> Option<Captures<'_>> {
    PADRAO.captures(texto).ok().flatten()
}

/// Nada se o texto não tem data ou se ela não existe, como dia 30 em fevereiro.
pub fn ler(texto: &str, mes: i32, agora: NaiveDateTime) -> Option<Frase> {
    let x = achar(texto)?;
    let tudo = x.get(0)?;
    let numero = |grupos: &[&str]| {
        grupos
            .iter()
            .find_map(|g| x.name(g))
            .map(|m| m.as_str().parse::<u32>().unwrap_or(u32::MAX))
    };
    let dia = numero(&["todo_dia", "dia"]);
    if dia.is_some_and(|d| !(1..=31).contains(&d)) {
        return None;
    }
    let hora = NaiveTime::from_hms_opt(
        numero(&["h1", "h2"]).unwrap_or(HORA_PADRAO),
        numero(&["m1", "m2", "m3", "m4"]).unwrap_or(0),
        0,
    )?;
    let em = |data: NaiveDate, repeticao, relativa| {
        Some(Frase {
            inicio: tudo.start(),
            texto: tudo.as_str().into(),
            quando: data.and_time(hora),
            repeticao,
            relativa,
        })
    };
    let hoje = agora.date();
    if x.name("hoje").is_some() {
        return em(hoje, Repeticao::Nenhuma, true);
    }
    if x.name("amanha").is_some() {
        return em(hoje + Days::new(1), Repeticao::Nenhuma, true);
    }
    let mes = u32::try_from(mes).ok()?;
    if x.name("toda").is_none() {
        return em(
            NaiveDate::from_ymd_opt(2027, mes, dia?)?,
            Repeticao::Nenhuma,
            false,
        );
    }

    // o que se repete começa no mês do objetivo ou, se ele já chegou, na próxima vez
    let mut data = NaiveDate::from_ymd_opt(2027, mes, 1)?.max(hoje);
    if data.and_time(hora) <= agora {
        data = data + Days::new(1);
    }
    let avancar = |mut data: NaiveDate, serve: &dyn Fn(NaiveDate) -> bool| {
        while !serve(data) {
            data = data + Days::new(1);
        }
        data
    };
    if let Some(nome) = x.name("semana") {
        let nome = nome.as_str().to_lowercase();
        let n = ["do", "se", "te", "qua", "qui", "sex", "s"]
            .iter()
            .enumerate()
            .filter(|(_, p)| nome.starts_with(**p))
            .max_by_key(|(_, p)| p.len())?
            .0 as u32;
        return em(
            avancar(data, &|d| d.weekday().num_days_from_sunday() == n),
            Repeticao::Semanal,
            false,
        );
    }
    match dia {
        None => em(data, Repeticao::Diaria, false),
        Some(dia) => em(avancar(data, &|d| d.day() == dia), Repeticao::Mensal, false),
    }
}

/// O lembrete criado pela frase tem sempre o mesmo id, em qualquer aparelho.
pub fn id_do_lembrete(objetivo: Uuid) -> Uuid {
    let hash = Sha256::new()
        .chain_update(objetivo.as_bytes())
        .chain_update(b"frase")
        .finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&hash[..16]);
    uuid::Builder::from_custom_bytes(b).into_uuid()
}

/// Os lembretes do objetivo depois de uma mudança no texto ou no mês. Se a data escrita
/// continua a mesma nada muda, nem se a pessoa apagou o lembrete.
pub fn aplicar(
    antes: Option<&Objetivo>,
    depois: &Objetivo,
    mut lembretes: Vec<Lembrete>,
    agora: NaiveDateTime,
) -> Vec<Lembrete> {
    let velha = antes.and_then(|o| ler(&o.titulo, o.mes, agora));
    let nova = ler(&depois.titulo, depois.mes, agora);
    let mesmo_mes = antes.is_some_and(|o| o.mes == depois.mes) || nova.as_ref().is_some_and(|f| f.relativa);
    let trecho = |f: &Option<Frase>| f.as_ref().map(|f| f.texto.to_lowercase());
    if trecho(&velha) == trecho(&nova) && mesmo_mes {
        return lembretes;
    }
    let id = id_do_lembrete(depois.id);
    lembretes.retain(|l| l.id != id);
    if let Some(f) = nova.filter(|f| f.quando > agora) {
        lembretes.push(Lembrete {
            id,
            objetivo_id: depois.id,
            data_hora: f.quando,
            repeticao: f.repeticao,
            ativo: true,
            excluido: false,
            revisao: None,
        });
    }
    lembretes
}

/// "Ler 2 livros, todo domingo às 18h" vira "Ler 2 livros".
pub fn sem_data(texto: &str) -> String {
    let Some(m) = achar(texto).and_then(|x| x.get(0)) else {
        return texto.into();
    };
    let antes = texto[..m.start()].trim_end_matches([' ', ',', '-', '–', '(']);
    let resto = texto[m.end()..].trim_start_matches([' ', ')']);
    let espaco = !antes.is_empty() && !resto.is_empty() && !resto.starts_with(['.', ',', ';', '!', '?']);
    let junto = format!("{antes}{}{resto}", if espaco { " " } else { "" });
    let limpo = junto.trim_matches([' ', ',']);
    if limpo.is_empty() {
        texto.into()
    } else {
        limpo.into()
    }
}
