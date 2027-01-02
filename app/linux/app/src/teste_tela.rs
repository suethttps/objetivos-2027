//! Usa a janela de verdade, em uma tela virtual: `mise run linux:tela`.

use crate::{
    Opcoes,
    caderno::{Caderno, Msg},
    textos,
};
use chrono::Datelike;
use objetivos_nucleo::sincronizador::Situacao;
use relm4::{
    Component, ComponentController, Controller, adw,
    adw::prelude::*,
    gtk::{
        self, gdk,
        glib::{self, translate::IntoGlib},
    },
};
use std::time::{Duration, Instant};

struct Tela {
    c: Controller<Caderno>,
    fotos: Option<std::path::PathBuf>,
}

impl Tela {
    fn esperar(&self, ms: u64) {
        let fim = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < fim {
            if !glib::MainContext::default().iteration(false) {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    fn pedir(&self, m: Msg) {
        self.c.emit(m);
        self.esperar(200);
    }

    fn foco(&self) -> gtk::TextView {
        let f = gtk::prelude::RootExt::focus(self.c.widget()).expect("nada com foco");
        f.downcast()
            .unwrap_or_else(|f| panic!("foco fora do texto: {f:?}"))
    }

    fn escrito(&self) -> String {
        let b = self.foco().buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).into()
    }

    fn digitar(&self, t: &str) {
        self.foco().buffer().insert_interactive_at_cursor(t, true);
        self.esperar(100);
    }

    /// Passa a tecla pelos controladores, da janela até o texto, como o GTK faria.
    fn tecla(&self, k: gdk::Key, m: gdk::ModifierType) {
        let texto = gtk::prelude::RootExt::focus(self.c.widget()).expect("nada com foco");
        let parou = [self.c.widget().upcast_ref::<gtk::Widget>(), &texto]
            .into_iter()
            .any(|w| {
                let lista = w.observe_controllers();
                (0..lista.n_items())
                    .filter_map(|i| lista.item(i)?.downcast::<gtk::EventControllerKey>().ok())
                    .filter(|c| c.propagation_phase() == gtk::PropagationPhase::Capture)
                    .any(|c| c.emit_by_name::<bool>("key-pressed", &[&k.into_glib(), &0u32, &m]))
            });
        if !parou && k == gdk::Key::Return {
            self.digitar("\n");
        }
        self.esperar(200);
    }

    fn objetivos(&self, mes: i32) -> Vec<String> {
        let m = self.c.model();
        let lista = m.banco().objetivos().unwrap();
        let feito = |s: &str| if s == "concluido" { "*" } else { "" };
        lista
            .iter()
            .filter(|o| o.mes == mes)
            .map(|o| {
                let d = if o.descricao.is_empty() {
                    String::new()
                } else {
                    format!("{{{}}}", o.descricao.replace('\n', "/"))
                };
                format!("{}{d}{}", o.titulo, feito(o.status.as_str()))
            })
            .collect()
    }

    fn dias(&self) -> Vec<(u32, String)> {
        self.c
            .model()
            .banco()
            .dias()
            .unwrap()
            .into_iter()
            .map(|d| (d.data.day(), d.texto))
            .collect()
    }

    fn colar(&self, t: &str) {
        let chave = self.c.model().chave_com_foco().expect("nenhuma linha com foco");
        self.pedir(Msg::Linha(chave, crate::linha::NaLinha::Colar(t.into())));
    }

    /// Escreve no campo que recebeu o foco, na janela aberta por cima do caderno.
    fn preencher(&self, valor: &str) {
        let d = self.c.widget().visible_dialog().expect("nenhuma janela aberta");
        let foco = gtk::prelude::GtkWindowExt::focus(self.c.widget()).expect("nada com foco");
        assert!(foco.is_ancestor(&d), "o foco não foi para a janela");
        let campo = foco
            .ancestor(gtk::Entry::static_type())
            .expect("foco fora de um campo");
        campo.downcast::<gtk::Entry>().unwrap().set_text(valor);
    }

    /// Entra com o código do Mailpit, vê a conta e a exclui.
    fn conta_de_verdade(&self, mailpit: &str) {
        let email = format!("teste-{}@example.com", uuid::Uuid::now_v7().simple());
        self.pedir(Msg::AbrirConta);
        self.preencher(&email);
        self.clicar("Receber código");
        self.esperar(1500);
        let busca = format!("{mailpit}/api/v1/search?query=to:{email}&limit=1");
        let r: serde_json::Value = ureq::get(busca).call().unwrap().body_mut().read_json().unwrap();
        self.preencher(&r["messages"][0]["Subject"].as_str().unwrap()[..6]);
        self.clicar("Entrar");
        self.esperar(2000);
        self.foto("conta-aberta");
        let sinc = self.c.model().sincronizador();
        assert_eq!((sinc.email(), sinc.situacao()), (Some(email), Situacao::EmDia));
        sinc.excluir_conta().unwrap();
        self.c.widget().visible_dialog().unwrap().force_close();
        self.esperar(400);
    }

    /// Clica no botão com este texto, na janela por cima do caderno se houver uma.
    fn clicar(&self, texto: &str) {
        fn achar(w: &gtk::Widget, texto: &str) -> Option<gtk::Button> {
            if let Some(b) = w.downcast_ref::<gtk::Button>()
                && b.label().is_some_and(|l| l == texto)
                && b.is_mapped()
            {
                return Some(b.clone());
            }
            let mut filho = w.first_child();
            while let Some(f) = filho {
                if let Some(b) = achar(&f, texto) {
                    return Some(b);
                }
                filho = f.next_sibling();
            }
            None
        }
        let j = self.c.widget();
        let onde = j
            .visible_dialog()
            .map_or_else(|| j.clone().upcast(), |d| d.upcast::<gtk::Widget>());
        let b = achar(&onde, texto).unwrap_or_else(|| panic!("sem botão {texto}"));
        assert!(b.is_sensitive(), "botão {texto} desligado");
        b.emit_clicked();
        self.esperar(300);
    }

    fn foto(&self, nome: &str) {
        let Some(pasta) = &self.fotos else { return };
        self.esperar(400);
        let j = self.c.widget();
        let (l, a) = (j.width(), j.height());
        let p = gtk::WidgetPaintable::new(Some(j));
        let s = gtk::Snapshot::new();
        p.snapshot(&s, l.into(), a.into());
        let (no, r) = (
            s.to_node().expect("janela vazia"),
            j.native().unwrap().renderer().unwrap(),
        );
        r.render_texture(no, None)
            .save_to_png(pasta.join(format!("{nome}.png")))
            .unwrap();
    }
}

#[test]
fn escreve_cola_e_troca_de_pagina() {
    if std::env::var_os("OBJETIVOS_TELA").is_none() {
        return;
    }
    const SEM: gdk::ModifierType = gdk::ModifierType::empty();
    const CTRL: gdk::ModifierType = gdk::ModifierType::CONTROL_MASK;
    const SHIFT: gdk::ModifierType = gdk::ModifierType::SHIFT_MASK;
    adw::init().unwrap();
    let pasta = std::env::temp_dir().join(format!("objetivos-tela-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let opcoes = Opcoes {
        pasta: pasta.clone(),
        perfil: "objetivos2027-teste".into(),
        dados_proprios: true,
        agendar: false,
    };
    let c = Caderno::builder().launch(opcoes).detach();
    let app = relm4::main_application();
    app.register(gtk::gio::Cancellable::NONE).unwrap();
    c.widget().set_application(Some(&app));
    c.widget().present();
    let t = Tela {
        c,
        fotos: std::env::var_os("OBJETIVOS_FOTOS").map(Into::into),
    };
    t.esperar(600);
    t.pedir(Msg::AbrirMes(1));
    let hoje = textos::agora().date();

    // colar e desfazer
    let lista = "- Ler 2 livros, todo domingo às 18h\n   - um por quinzena\n   - sem pressa\n- [x] Doar roupas\n3. Voltar a correr\n";
    let colados = [
        "Ler 2 livros, todo domingo às 18h{um por quinzena/sem pressa}",
        "Doar roupas*",
        "Voltar a correr",
    ];
    t.tecla(gdk::Key::n, CTRL);
    t.colar(lista);
    assert_eq!(t.objetivos(1), colados);
    assert_eq!(t.c.model().banco().lembretes().unwrap().len(), 1);
    t.clicar("Desfazer");
    assert!(t.objetivos(1).is_empty());
    t.tecla(gdk::Key::n, CTRL);
    t.colar(lista);

    // no meio: Enter abre uma linha, e colar cria ali
    t.pedir(Msg::EscreverNoFim);
    for _ in 0..3 {
        t.tecla(gdk::Key::Up, SEM);
    }
    assert!(t.escrito().starts_with("Ler 2 livros"));
    t.tecla(gdk::Key::Return, SEM);
    t.colar("meio 1\nmeio 2");
    assert_eq!(t.objetivos(1)[1..3], ["meio 1", "meio 2"]);
    t.clicar("Desfazer");
    assert_eq!(t.objetivos(1), colados);

    // escrever, com o salvamento sozinho no meio da palavra
    t.tecla(gdk::Key::n, CTRL);
    t.digitar("Nad");
    t.esperar(1300);
    assert_eq!(t.objetivos(1)[3], "Nad");
    t.digitar("ar");
    t.tecla(gdk::Key::Return, SEM);
    assert_eq!((t.objetivos(1)[3].as_str(), t.escrito().as_str()), ("Nadar", ""));
    // Tab em linha vazia escreve detalhe; Enter em detalhe vazio volta aos objetivos
    t.tecla(gdk::Key::Tab, SEM);
    t.digitar("3x por semana");
    t.tecla(gdk::Key::Return, SEM);
    t.tecla(gdk::Key::Return, SEM);
    assert_eq!(
        (t.objetivos(1)[3].as_str(), t.escrito().as_str()),
        ("Nadar{3x por semana}", "")
    );

    // riscar, virar detalhe e apagar, com desfazer
    t.tecla(gdk::Key::Up, SEM);
    assert_eq!(t.escrito(), "Nadar");
    t.tecla(gdk::Key::Return, CTRL);
    assert!(t.objetivos(1)[3].ends_with('*'));
    t.tecla(gdk::Key::Return, CTRL);
    t.tecla(gdk::Key::Tab, SEM);
    assert_eq!(t.objetivos(1)[2], "Voltar a correr{Nadar/3x por semana}");
    t.clicar("Desfazer");
    assert_eq!(t.objetivos(1)[2..], ["Voltar a correr", "Nadar{3x por semana}"]);
    t.pedir(Msg::EscreverNoFim);
    t.tecla(gdk::Key::Up, SEM);
    t.tecla(gdk::Key::Delete, CTRL | SHIFT);
    assert_eq!(
        (t.objetivos(1).len(), t.escrito().as_str()),
        (3, "Voltar a correr")
    );
    t.clicar("Desfazer");
    // apagar o texto letra por letra e sair também apaga, e desfazer devolve o texto inteiro
    t.foco().buffer().set_text("");
    t.tecla(gdk::Key::Down, SEM);
    assert_eq!(t.objetivos(1).len(), 3);
    t.clicar("Desfazer");
    assert_eq!(t.objetivos(1)[2], "Voltar a correr");

    // diário
    if hoje.year() == 2027 && hoje.month() == 1 && hoje.day() < 31 {
        t.tecla(gdk::Key::d, CTRL);
        t.digitar("Corri 3 km");
        t.tecla(gdk::Key::Return, SEM);
        t.digitar("Li um");
        t.esperar(1300);
        assert_eq!(t.dias(), [(hoje.day(), "Corri 3 km\nLi um".into())]);
        // mudanças que chegam não trocam o que se está escrevendo
        t.digitar(" cap");
        t.pedir(Msg::Mudou(false));
        assert!(t.escrito().ends_with("Li um cap"));
        t.tecla(gdk::Key::Down, SEM);
        t.digitar("Descansei");
        t.tecla(gdk::Key::Up, SEM);
        assert!(t.escrito().ends_with("Li um cap"));
        t.digitar("ítulo!");
        t.tecla(gdk::Key::Page_Down, CTRL);
        assert!(t.dias()[0].1.ends_with("capítulo!"));
        t.pedir(Msg::AbrirMes(1));
    }

    // no fim da página, o cursor continua à vista
    t.c.model().focar_dia(30);
    t.esperar(200);
    for n in 0..8 {
        t.digitar(&format!("linha {n}\n"));
    }
    t.esperar(300);
    let (y, altura) = t.c.model().cursor_no_diario(30);
    assert!(y > 0.0 && y <= altura, "cursor em {y} de {altura}");
    t.foco().buffer().set_text("");
    t.tecla(gdk::Key::Up, SEM);
    assert!(t.dias().iter().all(|d| d.0 != 31));
    t.pedir(Msg::AbrirMes(2));
    t.pedir(Msg::AbrirMes(1));
    assert_eq!(
        t.c.model().detalhes_na_tela(),
        ["um por quinzena\nsem pressa", "3x por semana"]
    );
    t.foto("claro");

    // janela do objetivo: um lembrete a mais, além do da frase
    t.pedir(Msg::EscreverNoFim);
    t.tecla(gdk::Key::Up, SEM);
    t.tecla(gdk::Key::e, CTRL);
    t.clicar("Adicionar lembrete");
    t.foto("objetivo");
    t.clicar("Salvar");
    assert_eq!(t.c.model().banco().lembretes().unwrap().len(), 2);
    if let Ok(mailpit) = std::env::var("MAILPIT_TESTE") {
        t.conta_de_verdade(&mailpit);
    } else {
        // sem servidor, a janela da conta explica o erro e continua aberta
        t.pedir(Msg::AbrirConta);
        t.clicar("Receber código");
        t.esperar(500);
        t.foto("conta");
        t.c.widget().visible_dialog().unwrap().force_close();
        t.esperar(400);
    }

    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    t.foto("escuro");

    // janela estreita: uma página por vez
    t.pedir(Msg::AbrirPagina(false));
    t.pedir(Msg::Largura(600));
    assert_eq!(t.c.model().paginas_abertas(), (true, false));
    t.pedir(Msg::AbrirPagina(true));
    assert_eq!(t.c.model().paginas_abertas(), (false, true));
    t.foto("estreita");
    t.pedir(Msg::EscreverNoFim);
    assert_eq!(
        (t.c.model().paginas_abertas(), t.escrito().as_str()),
        ((true, false), "")
    );

    t.c.widget().close();
    t.esperar(200);
    std::fs::remove_dir_all(pasta).unwrap();
}
