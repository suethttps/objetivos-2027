//! Computadores com banco próprio trocando mudanças por uma API em memória ou pela real.

use chrono::{NaiveDate, NaiveDateTime};
use objetivos_core::{PedidoSincronizacao, RespostaSincronizacao};
use objetivos_nucleo::{
    Dia, Lembrete, Objetivo, Repeticao, StatusObjetivo,
    api::{Aparelho, Api, ClienteApi, Erro, NovaSessao},
    banco::Banco,
    sincronizador::{Cofre, Sincronizador, Situacao},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

#[derive(Default)]
struct CofreFalso(Mutex<Option<String>>);

impl Cofre for CofreFalso {
    fn ler(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
    fn gravar(&self, token: &str) -> Result<(), Erro> {
        *self.0.lock().unwrap() = Some(token.into());
        Ok(())
    }
    fn apagar(&self) {
        *self.0.lock().unwrap() = None;
    }
}

/// Regras de docs/dados-e-sincronizacao.md.
#[derive(Default)]
struct Estado {
    objetivos: HashMap<Uuid, Objetivo>,
    lembretes: HashMap<Uuid, Lembrete>,
    dias: HashMap<NaiveDate, Dia>,
    revisao: i64,
    conta_existe: bool,
    falha: Option<Erro>,
    /// Roda no meio da chamada, como se a pessoa mexesse no app durante o envio.
    durante: Option<Box<dyn FnOnce() + Send>>,
    pedidos: Vec<PedidoSincronizacao>,
}

#[derive(Clone, Default)]
struct ApiFalsa(Arc<Mutex<Estado>>);

impl ApiFalsa {
    fn falhar(&self, e: Option<Erro>) {
        self.0.lock().unwrap().falha = e;
    }
    fn durante(&self, f: impl FnOnce() + Send + 'static) {
        self.0.lock().unwrap().durante = Some(Box::new(f));
    }
    fn ultimo_pedido(&self) -> PedidoSincronizacao {
        self.0.lock().unwrap().pedidos.last().unwrap().clone()
    }
}

macro_rules! guardar {
    ($e:ident, $lista:ident, $chave:ident, $itens:expr) => {
        for item in $itens {
            let igual = $e.$lista.get(&item.$chave).is_some_and(|a| {
                let mut a = a.clone();
                a.revisao = None;
                a == item
            });
            if !igual {
                $e.revisao += 1;
                let mut item = item;
                item.revisao = Some($e.revisao);
                $e.$lista.insert(item.$chave, item);
            }
        }
    };
}

impl Api for ApiFalsa {
    fn pedir_codigo(&self, _: &str) -> Result<(), Erro> {
        Ok(())
    }
    fn entrar(&self, _: &str, _: &str, _: &str) -> Result<NovaSessao, Erro> {
        let criada = !std::mem::replace(&mut self.0.lock().unwrap().conta_existe, true);
        Ok(NovaSessao {
            token: "token".into(),
            conta_criada: criada,
            aparelho_id: Uuid::nil(),
        })
    }
    fn sair(&self, _: &str) -> Result<(), Erro> {
        self.0.lock().unwrap().falha.clone().map_or(Ok(()), Err)
    }
    fn excluir_conta(&self, t: &str) -> Result<(), Erro> {
        self.sair(t)
    }
    fn aparelhos(&self, _: &str) -> Result<Vec<Aparelho>, Erro> {
        Ok(vec![])
    }
    fn desconectar(&self, _: &str, _: Uuid) -> Result<(), Erro> {
        Ok(())
    }
    fn sincronizar(&self, _: &str, p: &PedidoSincronizacao) -> Result<RespostaSincronizacao, Erro> {
        let mut e = self.0.lock().unwrap();
        if let Some(f) = e.falha.clone() {
            return Err(f);
        }
        if p.desde > e.revisao {
            return Err(erro_api("revisao_desconhecida"));
        }
        p.validar().unwrap();
        e.pedidos.push(p.clone());
        guardar!(e, objetivos, id, p.objetivos.clone());
        for l in &p.lembretes {
            assert!(
                e.objetivos.contains_key(&l.objetivo_id),
                "lembrete enviado antes do objetivo"
            );
        }
        guardar!(e, lembretes, id, p.lembretes.clone());
        guardar!(e, dias, data, p.dias.clone());
        if let Some(f) = e.durante.take() {
            f();
        }
        let mut novas: Vec<i64> = (e.objetivos.values().map(|o| o.revisao))
            .chain(e.lembretes.values().map(|l| l.revisao))
            .chain(e.dias.values().map(|d| d.revisao))
            .flatten()
            .filter(|r| *r > p.desde)
            .collect();
        novas.sort();
        let tem_mais = novas.len() > 500;
        let ate = if tem_mais { novas[499] } else { e.revisao };
        let vai = |r: Option<i64>| r.is_some_and(|r| r > p.desde && r <= ate);
        Ok(RespostaSincronizacao {
            revisao: ate,
            tem_mais,
            objetivos: e.objetivos.values().filter(|o| vai(o.revisao)).cloned().collect(),
            lembretes: e.lembretes.values().filter(|l| vai(l.revisao)).cloned().collect(),
            dias: e.dias.values().filter(|d| vai(d.revisao)).cloned().collect(),
        })
    }
}

fn erro_api(codigo: &str) -> Erro {
    Erro::Api {
        codigo: codigo.into(),
        mensagem: String::new(),
    }
}

struct Computador {
    banco: Arc<Banco>,
    sinc: Sincronizador,
    _pasta: tempfile::TempDir,
}

fn computador(api: impl Api + 'static) -> Computador {
    let pasta = tempfile::tempdir().unwrap();
    let banco = Arc::new(Banco::abrir(&pasta.path().join("dados.db"), |_| ()).unwrap());
    let sinc = Sincronizador::new(
        banco.clone(),
        Box::new(api),
        Box::<CofreFalso>::default(),
        "PC",
        |_| (),
    );
    Computador {
        banco,
        sinc,
        _pasta: pasta,
    }
}

impl Computador {
    fn criar(&self, titulo: &str, mes: i32, lembretes: &[Lembrete]) -> Objetivo {
        let o = Objetivo {
            id: Uuid::now_v7(),
            titulo: titulo.into(),
            descricao: String::new(),
            mes,
            status: StatusObjetivo::Pendente,
            ordem: 0,
            excluido: false,
            revisao: None,
        };
        self.banco.salvar(o, lembretes, None).unwrap()
    }
    fn renomear(&self, o: &Objetivo, titulo: &str) {
        self.banco
            .salvar(
                Objetivo {
                    titulo: titulo.into(),
                    ..o.clone()
                },
                &[],
                None,
            )
            .unwrap();
    }
    fn titulos(&self, mes: i32) -> Vec<String> {
        self.banco
            .objetivos()
            .unwrap()
            .into_iter()
            .filter(|o| o.mes == mes)
            .map(|o| o.titulo)
            .collect()
    }
    fn entrar(&self) {
        self.sinc.entrar(" A@Example.com ", "1").unwrap();
        assert_eq!(self.sinc.situacao(), Situacao::EmDia);
    }
    fn escrever(&self, dia: u32, texto: &str) {
        self.banco.escrever(data(dia), texto).unwrap();
    }
    fn dias(&self) -> Vec<(NaiveDate, String)> {
        self.banco
            .dias()
            .unwrap()
            .into_iter()
            .map(|d| (d.data, d.texto))
            .collect()
    }
    fn pendentes(&self) -> bool {
        self.banco.tem_pendentes().unwrap()
    }
}

fn data(dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, dia).unwrap()
}

fn lembrete(quando: &str) -> Lembrete {
    Lembrete {
        id: Uuid::now_v7(),
        objetivo_id: Uuid::nil(),
        data_hora: NaiveDateTime::parse_from_str(quando, "%Y-%m-%dT%H:%M").unwrap(),
        repeticao: Repeticao::Semanal,
        ativo: true,
        excluido: false,
        revisao: None,
    }
}

#[test]
fn guarda_ordena_e_move() {
    let pc = computador(ApiFalsa::default());
    let a = pc.criar("a", 3, &[]);
    pc.criar("b", 3, &[]);
    let c = pc.criar("c", 3, &[]);
    pc.criar("abril", 4, &[]);
    pc.banco.mover(&c, -1).unwrap();
    pc.banco.mover(&a, -1).unwrap(); // já é o primeiro
    assert_eq!(pc.titulos(3), ["a", "c", "b"]);
    pc.banco.salvar(Objetivo { mes: 4, ..a }, &[], None).unwrap();
    assert_eq!(pc.titulos(4), ["abril", "a"]);

    let novo = Objetivo {
        id: Uuid::now_v7(),
        titulo: "meio".into(),
        ..c.clone()
    };
    let novo = pc.banco.salvar(novo, &[], Some(c.id)).unwrap();
    assert_eq!(pc.titulos(3), ["c", "meio", "b"]);
    assert_eq!(pc.banco.objetivos().unwrap()[1], novo);
    // desfazer uma exclusão devolve ao lugar
    pc.banco.excluir(novo.id).unwrap();
    pc.banco.salvar(novo, &[], None).unwrap();
    assert_eq!(pc.titulos(3), ["c", "meio", "b"]);
}

#[test]
fn lembretes_fora_da_lista_e_de_objetivo_excluido_somem() {
    let pc = computador(ApiFalsa::default());
    let (l1, l2) = (lembrete("2027-03-10T09:00"), lembrete("2027-03-11T09:00"));
    let o = pc.criar("a", 3, &[l1, l2.clone()]);
    pc.banco
        .salvar(o.clone(), std::slice::from_ref(&l2), None)
        .unwrap();
    assert_eq!(
        pc.banco.lembretes().unwrap(),
        [Lembrete {
            objetivo_id: o.id,
            ..l2
        }]
    );
    pc.banco.excluir(o.id).unwrap();
    assert!(pc.banco.objetivos().unwrap().is_empty() && pc.banco.lembretes().unwrap().is_empty());
}

#[test]
fn dois_computadores_trocam_mudancas() {
    let api = ApiFalsa::default();
    let (a, b) = (computador(api.clone()), computador(api));
    let ler = a.criar("ler", 3, &[lembrete("2027-03-01T09:00")]);
    b.criar("correr", 3, &[]);
    a.entrar();
    b.entrar(); // soma os dois
    a.sinc.sincronizar();
    for pc in [&a, &b] {
        let mut t = pc.titulos(3);
        t.sort();
        assert_eq!(t, ["correr", "ler"]);
    }
    assert_eq!(a.banco.lembretes(), b.banco.lembretes());
    assert_eq!(a.sinc.email().as_deref(), Some("a@example.com"));

    b.banco.excluir(ler.id).unwrap();
    b.sinc.sincronizar();
    a.sinc.sincronizar();
    assert_eq!(a.titulos(3), ["correr"]);
    assert!(!a.pendentes());
}

#[test]
fn mudanca_durante_o_envio_nao_se_perde() {
    let api = ApiFalsa::default();
    let (a, b) = (computador(api.clone()), computador(api.clone()));
    let o = a.criar("v1", 3, &[]);
    a.escrever(1, "v1");
    let banco = a.banco.clone();
    api.durante(move || {
        banco
            .salvar(
                Objetivo {
                    titulo: "v2".into(),
                    ..o
                },
                &[],
                None,
            )
            .unwrap();
        banco.escrever(data(1), "v2").unwrap();
    });
    a.entrar();
    b.entrar();
    for pc in [&a, &b] {
        assert_eq!(pc.titulos(3), ["v2"]);
        assert_eq!(pc.dias(), [(data(1), "v2".into())]);
    }
}

#[test]
fn sem_conexao_guarda_e_envia_depois() {
    let api = ApiFalsa::default();
    let a = computador(api.clone());
    a.entrar();
    api.falhar(Some(Erro::SemConexao));
    a.criar("offline", 3, &[]);
    a.sinc.sincronizar();
    assert_eq!((a.sinc.situacao(), a.pendentes()), (Situacao::SemConexao, true));
    api.falhar(None);
    a.sinc.sincronizar();
    assert_eq!((a.sinc.situacao(), a.pendentes()), (Situacao::EmDia, false));
    // nada mudou: nada é reenviado
    a.sinc.sincronizar();
    assert!(api.ultimo_pedido().objetivos.is_empty());
}

#[test]
fn voltar_a_mesma_conta_nao_desfaz_mudancas_de_outro_aparelho() {
    let api = ApiFalsa::default();
    let (a, b) = (computador(api.clone()), computador(api));
    let o = a.criar("antigo", 3, &[]);
    a.entrar();
    b.entrar();
    a.sinc.sair().unwrap();
    assert_eq!((a.sinc.situacao(), a.sinc.email()), (Situacao::SemConta, None));
    assert_eq!(a.titulos(3), ["antigo"]); // continua no computador
    b.renomear(&o, "novo");
    b.sinc.sincronizar();
    a.entrar();
    assert_eq!(a.titulos(3), ["novo"]);
}

#[test]
fn sessao_encerrada_e_conta_recriada() {
    let api = ApiFalsa::default();
    let a = computador(api.clone());
    a.criar("meu", 3, &[]);
    a.entrar();
    api.falhar(Some(erro_api("sem_sessao")));
    a.sinc.sincronizar();
    assert_eq!(
        (a.sinc.situacao(), a.sinc.tem_conta()),
        (Situacao::SessaoEncerrada, false)
    );
    // a conta foi apagada e recriada: a revisão daqui não existe mais
    *api.0.lock().unwrap() = Estado {
        conta_existe: true,
        ..Default::default()
    };
    a.entrar();
    assert_eq!(api.ultimo_pedido().objetivos[0].titulo, "meu");
}

#[test]
fn muitos_itens_vao_em_partes() {
    let api = ApiFalsa::default();
    let (a, b) = (computador(api.clone()), computador(api));
    for n in 0..600 {
        a.criar(&n.to_string(), 3, &[lembrete("2027-03-01T09:00")]);
    }
    a.entrar();
    b.entrar();
    assert_eq!(
        (
            b.banco.objetivos().unwrap().len(),
            b.banco.lembretes().unwrap().len()
        ),
        (600, 600)
    );
}

#[test]
fn sair_sem_conexao_vale_mas_excluir_a_conta_nao() {
    let api = ApiFalsa::default();
    let a = computador(api.clone());
    a.entrar();
    api.falhar(Some(Erro::SemConexao));
    assert_eq!(a.sinc.excluir_conta(), Err(Erro::SemConexao));
    assert!(a.sinc.tem_conta());
    a.sinc.sair().unwrap();
    assert!(!a.sinc.tem_conta());
}

#[test]
fn diario_vai_volta_e_soma_ao_entrar_na_conta() {
    let api = ApiFalsa::default();
    let (a, b) = (computador(api.clone()), computador(api));
    a.escrever(1, "corri\nli");
    b.escrever(1, "li\nnadei");
    b.escrever(3, "só aqui");
    a.entrar();
    b.entrar();
    a.sinc.sincronizar();
    for pc in [&a, &b] {
        assert_eq!(
            pc.dias(),
            [(data(1), "corri\nli\nnadei".into()), (data(3), "só aqui".into())]
        );
        assert!(!pc.pendentes());
    }
    b.escrever(3, "");
    b.sinc.sincronizar();
    a.sinc.sincronizar();
    assert_eq!(a.dias().len(), 1);
    // escrever o mesmo não gera envio
    a.escrever(1, "corri\nli\nnadei");
    a.escrever(9, "");
    assert!(!a.pendentes());
}

/// Roda quando OBJETIVOS_API_TESTE e MAILPIT_TESTE estão definidas.
#[test]
fn com_a_api_real() {
    let Ok(url) = std::env::var("OBJETIVOS_API_TESTE") else {
        return;
    };
    let mailpit = std::env::var("MAILPIT_TESTE").unwrap();
    let email = format!("teste-{}@example.com", Uuid::now_v7().simple());
    let (a, b) = (
        computador(ClienteApi::new(&url)),
        computador(ClienteApi::new(&url)),
    );
    let o = a.criar("Ler 2 livros", 3, &[lembrete("2027-03-01T09:00")]);
    a.banco.mudar_status(&o, StatusObjetivo::EmAndamento).unwrap();
    a.escrever(1, "corri");
    b.escrever(1, "li\nnadei");
    for pc in [&a, &b] {
        pc.sinc.pedir_codigo(&email).unwrap();
        let busca = format!("{mailpit}/api/v1/search?query=to:{email}&limit=1");
        let r: serde_json::Value = ureq::get(busca).call().unwrap().body_mut().read_json().unwrap();
        let assunto = r["messages"][0]["Subject"].as_str().unwrap();
        pc.sinc.entrar(&email, &assunto[..6]).unwrap();
        assert_eq!(pc.sinc.situacao(), Situacao::EmDia);
    }
    a.sinc.sincronizar();
    assert_eq!(a.banco.objetivos(), b.banco.objetivos());
    assert_eq!(a.banco.lembretes(), b.banco.lembretes());
    assert_eq!(a.dias(), [(data(1), "corri\nli\nnadei".into())]);
    assert_eq!(a.dias(), b.dias());
    let aparelhos = a.sinc.aparelhos().unwrap();
    assert_eq!(aparelhos.len(), 2);
    a.sinc
        .desconectar(aparelhos.iter().find(|x| !x.atual).unwrap().id)
        .unwrap();
    b.sinc.sincronizar();
    assert_eq!(b.sinc.situacao(), Situacao::SessaoEncerrada);
    assert_eq!(
        b.sinc.entrar(&email, "000000").unwrap_err().codigo(),
        "codigo_invalido"
    );
    a.sinc.excluir_conta().unwrap();
    assert!(!a.sinc.tem_conta());
}
