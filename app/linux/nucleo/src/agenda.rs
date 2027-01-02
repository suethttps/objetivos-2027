//! Calcula os avisos a deixar agendados no systemd.

use crate::{Lembrete, Objetivo, Repeticao, StatusObjetivo, frase};
use chrono::{Days, Months, NaiveDateTime};
use std::collections::HashMap;
use uuid::Uuid;

/// Os que se repetem são agendados só até aqui; cada abertura do app renova o prazo.
pub const PRAZO_DIAS: u64 = 60;
const MAXIMO: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Aviso {
    pub objetivo_id: Uuid,
    pub titulo: String,
    pub mes: i32,
    pub quando: NaiveDateTime,
}

/// Os avisos depois de `desde`, em ordem.
pub fn proximos(objetivos: &[Objetivo], lembretes: &[Lembrete], desde: NaiveDateTime) -> Vec<Aviso> {
    let abertos: HashMap<Uuid, &Objetivo> = objetivos
        .iter()
        .filter(|o| !o.excluido && o.status != StatusObjetivo::Concluido)
        .map(|o| (o.id, o))
        .collect();
    let mut avisos = Vec::new();
    for l in lembretes.iter().filter(|l| l.ativo && !l.excluido) {
        let Some(o) = abertos.get(&l.objetivo_id) else {
            continue;
        };
        // a data já foi dita pelo aviso: repeti-la não ajuda
        let titulo = if l.id == frase::id_do_lembrete(o.id) {
            frase::sem_data(&o.titulo)
        } else {
            o.titulo.clone()
        };
        avisos.extend(ocorrencias(l, desde).into_iter().map(|quando| Aviso {
            objetivo_id: o.id,
            titulo: titulo.clone(),
            mes: o.mes,
            quando,
        }));
    }
    avisos.sort_by_key(|a| a.quando);
    avisos.truncate(MAXIMO);
    avisos
}

pub fn ocorrencias(l: &Lembrete, desde: NaiveDateTime) -> Vec<NaiveDateTime> {
    if l.repeticao == Repeticao::Nenhuma {
        return if l.data_hora > desde {
            vec![l.data_hora]
        } else {
            vec![]
        };
    }
    let fim = desde + Days::new(PRAZO_DIAS);
    // sempre a partir da data original: dia 31 vira 28 em fevereiro e volta a 31 em março
    (0u32..)
        .map_while(|n| match l.repeticao {
            Repeticao::Diaria => l.data_hora.checked_add_days(Days::new(n.into())),
            Repeticao::Semanal => l.data_hora.checked_add_days(Days::new(7 * u64::from(n))),
            _ => l.data_hora.checked_add_months(Months::new(n)),
        })
        .take_while(|q| *q <= fim)
        .filter(|q| *q > desde)
        .collect()
}
