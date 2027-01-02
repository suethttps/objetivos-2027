//! Casos comuns aos três apps, em contracts/casos, e a agenda.

use chrono::NaiveDateTime;
use objetivos_nucleo::{
    Lembrete, Objetivo, Repeticao, StatusObjetivo, agenda,
    colagem::{self, ItemColado},
    frase,
};
use serde::Deserialize;
use uuid::Uuid;

fn hora(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").unwrap()
}

fn objetivo(titulo: &str, mes: i32) -> Objetivo {
    Objetivo {
        id: Uuid::now_v7(),
        titulo: titulo.into(),
        descricao: String::new(),
        mes,
        status: StatusObjetivo::Pendente,
        ordem: 0,
        excluido: false,
        revisao: None,
    }
}

fn lembrete(objetivo_id: Uuid, quando: &str, repeticao: Repeticao) -> Lembrete {
    let id = Uuid::now_v7();
    Lembrete {
        id,
        objetivo_id,
        data_hora: hora(quando),
        repeticao,
        ativo: true,
        excluido: false,
        revisao: None,
    }
}

#[derive(Deserialize)]
struct Frases {
    agora: String,
    entende: Vec<Entende>,
    ignora: Ignora,
    sem_data: Vec<SemData>,
    id_do_lembrete: Id,
}
#[derive(Deserialize)]
struct Entende {
    texto: String,
    mes: i32,
    trecho: String,
    quando: String,
    repeticao: Repeticao,
}
#[derive(Deserialize)]
struct Ignora {
    mes: i32,
    textos: Vec<String>,
}
#[derive(Deserialize)]
struct SemData {
    texto: String,
    limpo: String,
}
#[derive(Deserialize)]
struct Id {
    objetivo: Uuid,
    lembrete: Uuid,
}

#[test]
fn frases() {
    let casos: Frases =
        serde_json::from_str(include_str!("../../../../contracts/casos/frases.json")).unwrap();
    let agora = hora(&casos.agora);
    for c in casos.entende {
        let f = frase::ler(&c.texto, c.mes, agora).unwrap_or_else(|| panic!("não entendeu: {}", c.texto));
        assert_eq!(
            (&f.texto, f.quando, f.repeticao),
            (&c.trecho, hora(&c.quando), c.repeticao),
            "{}",
            c.texto
        );
        assert_eq!(c.texto[f.inicio..][..f.texto.len()], c.trecho);
    }
    for t in casos.ignora.textos {
        assert_eq!(frase::ler(&t, casos.ignora.mes, agora), None, "{t}");
    }
    for c in casos.sem_data {
        assert_eq!(frase::sem_data(&c.texto), c.limpo);
    }
    assert_eq!(
        frase::id_do_lembrete(casos.id_do_lembrete.objetivo),
        casos.id_do_lembrete.lembrete
    );
}

#[test]
fn colagens() {
    #[derive(Deserialize)]
    struct Caso {
        texto: String,
        itens: Vec<ItemColado>,
    }
    let casos: Vec<Caso> =
        serde_json::from_str(include_str!("../../../../contracts/casos/colagem.json")).unwrap();
    for c in casos {
        assert_eq!(colagem::ler(&c.texto), c.itens, "{}", c.texto);
    }
}

#[test]
fn o_lembrete_acompanha_o_texto() {
    let agora = hora("2027-01-01T16:00");
    let o = objetivo("Ligar amanhã 9h", 1);
    let com = |titulo: &str| Objetivo {
        titulo: titulo.into(),
        ..o.clone()
    };
    let outro = lembrete(o.id, "2027-01-09T09:00", Repeticao::Nenhuma);
    let criados = frase::aplicar(None, &o, vec![outro.clone()], agora);
    assert_eq!(criados.len(), 2);
    assert_eq!(
        (criados[1].id, criados[1].data_hora),
        (frase::id_do_lembrete(o.id), hora("2027-01-02T09:00"))
    );

    // dias depois, corrigir outra parte do texto não empurra o "amanhã"; mudar a data, sim
    let depois = hora("2027-01-06T16:00");
    assert_eq!(
        frase::aplicar(
            Some(&o),
            &com("Ligar para a vó amanhã 9h"),
            criados.clone(),
            depois
        ),
        criados
    );
    let mudou = frase::aplicar(Some(&o), &com("Ligar amanhã 10h"), criados.clone(), depois);
    assert_eq!(mudou[1].data_hora, hora("2027-01-07T10:00"));
    // apagado pela pessoa, não volta sozinho
    let so_outro = vec![outro];
    assert_eq!(
        frase::aplicar(Some(&o), &com("Ligar já, amanhã 9h"), so_outro.clone(), agora),
        so_outro
    );
    assert_eq!(frase::aplicar(Some(&o), &com("Ligar"), criados, agora), so_outro);
    // data que já passou não cria lembrete
    assert!(frase::aplicar(None, &com("Ligar hoje 8h"), vec![], agora).is_empty());

    let dia = com("Pagar dia 12");
    let em_janeiro = frase::aplicar(None, &dia, vec![], agora);
    let em_marco = frase::aplicar(
        Some(&dia),
        &Objetivo {
            mes: 3,
            ..dia.clone()
        },
        em_janeiro,
        agora,
    );
    assert_eq!(
        em_marco.iter().map(|l| l.data_hora).collect::<Vec<_>>(),
        [hora("2027-03-12T09:00")]
    );
}

#[test]
fn calcula_as_repeticoes() {
    let agora = hora("2027-01-15T12:00");
    let dias = |quando, r| -> Vec<String> {
        let l = lembrete(Uuid::nil(), quando, r);
        agenda::ocorrencias(&l, agora)
            .iter()
            .map(|d| d.format("%d/%m").to_string())
            .collect()
    };
    assert_eq!(dias("2027-12-31T09:00", Repeticao::Nenhuma), ["31/12"]);
    assert!(dias("2027-01-15T09:00", Repeticao::Nenhuma).is_empty());
    assert_eq!(dias("2026-12-31T09:00", Repeticao::Mensal), ["31/01", "28/02"]);
    assert_eq!(
        dias("2027-01-01T09:00", Repeticao::Semanal)[..2],
        ["22/01", "29/01"]
    );
    assert_eq!(dias("2027-01-01T09:00", Repeticao::Diaria).len(), 60);
}

#[test]
fn so_avisa_objetivos_abertos_e_lembretes_ativos() {
    let aberto = objetivo("Ler, dia 1", 2);
    let feito = Objetivo {
        status: StatusObjetivo::Concluido,
        ..objetivo("f", 2)
    };
    let l = |o| lembrete(o, "2027-02-01T09:00", Repeticao::Nenhuma);
    let da_frase = Lembrete {
        id: frase::id_do_lembrete(aberto.id),
        ..l(aberto.id)
    };
    let inativo = Lembrete {
        ativo: false,
        ..l(aberto.id)
    };
    let lista = [da_frase, inativo, l(feito.id), l(Uuid::nil())];
    let avisos = agenda::proximos(&[aberto, feito], &lista, hora("2027-01-15T12:00"));
    assert_eq!(
        avisos.iter().map(|a| a.titulo.as_str()).collect::<Vec<_>>(),
        ["Ler"]
    );
}
