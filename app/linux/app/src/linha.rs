//! Uma linha da folha: o objetivo e os detalhes dele, escritos no próprio lugar. Sem objetivo,
//! é uma linha em branco à espera de texto.

use crate::{
    avisos,
    caderno::Msg,
    folhas::{self, pintar},
    pecas::{ALTURA, Campo, CoresVivas, nomear},
    textos,
};
use objetivos_core::{MAX_DESCRICAO, MAX_TITULO};
use objetivos_nucleo::{Lembrete, Objetivo, Repeticao, StatusObjetivo, agenda, frase};
use relm4::{
    Sender,
    gtk::{self, cairo, gdk, gio, glib, gsk, pango, prelude::*},
};
use std::{cell::Cell, rc::Rc};
use uuid::Uuid;

/// O que a pessoa fez em uma linha.
#[derive(Debug)]
pub enum NaLinha {
    Escreveu,
    Entrou,
    Saiu,
    AbrirDepois,
    Recuar,
    VirarObjetivo,
    /// Apaga e leva o cursor para a linha de cima.
    ApagarEVoltar,
    Apagar,
    Editar,
    Andar(isize),
    IrAoTitulo,
    IrAosDetalhes,
    Alternar,
    Comecar,
    Mover(isize),
    Colar(String),
}

pub struct Linha {
    pub chave: u64,
    pub raiz: gtk::Grid,
    pub titulo: Campo,
    pub detalhes: Campo,
    pub objetivo: Option<Objetivo>,
    pub lembretes: Vec<Lembrete>,
    /// Como estava quando a pessoa começou a mexer, para desfazer.
    pub antes: Option<(Objetivo, Vec<Lembrete>)>,
    /// Onde uma linha em branco entra; sem ele, no fim da folha.
    pub depois_de: Option<Uuid>,
    mes: i32,
    marca: gtk::Button,
    status: Rc<Cell<StatusObjetivo>>,
    sino: gtk::Label,
    mais: gtk::MenuButton,
    comecei: gio::SimpleAction,
    grifo: gtk::TextTag,
    risco: gtk::TextTag,
    cores: CoresVivas,
}

impl Linha {
    pub fn nova(chave: u64, mes: i32, cores: CoresVivas, enviar: &Sender<Msg>) -> Self {
        let titulo = Campo::novo("titulo-linha", "Objetivo");
        let detalhes = Campo::novo("detalhe", "Detalhes");
        let tags = titulo.texto.buffer().tag_table();
        let (grifo, risco) = (gtk::TextTag::new(Some("grifo")), gtk::TextTag::new(Some("risco")));
        risco.set_strikethrough(true);
        tags.add(&grifo);
        tags.add(&risco);

        let status = Rc::new(Cell::new(StatusObjetivo::Pendente));
        let marca = gtk::Button::builder()
            .child(&bolinha(status.clone(), cores.clone()))
            .css_classes(["bolinha"])
            .tooltip_text("Riscar (Ctrl+Enter)")
            .width_request(48)
            .height_request(ALTURA)
            .valign(gtk::Align::Start)
            .build();

        let sino = gtk::Label::builder().css_classes(["miudo", "suave"]).build();
        let mais = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .css_classes(["discreto"])
            .tooltip_text("Mais opções")
            .valign(gtk::Align::Center)
            .build();
        nomear(&mais, "Mais opções");
        let lado = gtk::Box::builder()
            .height_request(ALTURA)
            .valign(gtk::Align::Start)
            .spacing(4)
            .margin_start(6)
            .margin_end(10)
            .build();
        lado.append(&sino);
        lado.append(&mais);

        let raiz = gtk::Grid::new();
        titulo.raiz.set_margin_start(14);
        detalhes.raiz.set_margin_start(34);
        raiz.attach(&marca, 0, 0, 1, 1);
        raiz.attach(&titulo.raiz, 1, 0, 1, 1);
        raiz.attach(&lado, 2, 0, 1, 1);
        raiz.attach(&detalhes.raiz, 1, 1, 2, 1);

        let comecei = gio::SimpleAction::new("comecei", None);
        let linha = Self {
            chave,
            raiz,
            titulo,
            detalhes,
            objetivo: None,
            lembretes: vec![],
            antes: None,
            depois_de: None,
            mes,
            marca,
            status,
            sino,
            mais,
            comecei,
            grifo,
            risco,
            cores,
        };
        linha.ligar(enviar);
        linha.pintar();
        linha
    }

    fn ligar(&self, enviar: &Sender<Msg>) {
        let (chave, enviar) = (self.chave, enviar.clone());
        let dizer = move |o: NaLinha| enviar.emit(Msg::Linha(chave, o));

        let d = dizer.clone();
        self.marca.connect_clicked(move |_| d(NaLinha::Alternar));

        for campo in [&self.titulo, &self.detalhes] {
            let d = dizer.clone();
            campo
                .texto
                .buffer()
                .connect_changed(move |_| d(NaLinha::Escreveu));
            let foco = gtk::EventControllerFocus::new();
            let (d, e) = (dizer.clone(), dizer.clone());
            foco.connect_enter(move |_| d(NaLinha::Entrou));
            foco.connect_leave(move |_| e(NaLinha::Saiu));
            campo.texto.add_controller(foco);
        }
        let (d, campo) = (dizer.clone(), self.titulo.clone());
        let detalhes = self.detalhes.raiz.clone();
        ao_teclar(&self.titulo, move |t, ctrl, shift| {
            d(match t {
                gdk::Key::Return | gdk::Key::KP_Enter if ctrl => NaLinha::Alternar,
                gdk::Key::Return | gdk::Key::KP_Enter => NaLinha::AbrirDepois,
                gdk::Key::Tab if !ctrl && !shift => NaLinha::Recuar,
                gdk::Key::BackSpace if campo.texto.buffer().char_count() == 0 => NaLinha::ApagarEVoltar,
                gdk::Key::Delete if ctrl && shift => NaLinha::ApagarEVoltar,
                gdk::Key::e if ctrl => NaLinha::Editar,
                gdk::Key::Up if !ctrl && !shift && campo.na_primeira_linha() => NaLinha::Andar(-1),
                gdk::Key::Down if !ctrl && !shift && campo.na_ultima_linha() => {
                    if detalhes.is_visible() {
                        NaLinha::IrAosDetalhes
                    } else {
                        NaLinha::Andar(1)
                    }
                }
                _ => return false,
            });
            true
        });
        let (d, campo) = (dizer.clone(), self.detalhes.clone());
        ao_teclar(&self.detalhes, move |t, ctrl, shift| {
            let texto = campo.ler();
            let ultima_vazia = texto.rsplit('\n').next().is_none_or(|l| l.trim().is_empty());
            d(match t {
                gdk::Key::Return | gdk::Key::KP_Enter if ctrl => NaLinha::Alternar,
                gdk::Key::Return | gdk::Key::KP_Enter
                    if ultima_vazia && campo.linha_do_cursor() == texto.matches('\n').count() =>
                {
                    campo.por(texto.trim_end());
                    NaLinha::AbrirDepois
                }
                gdk::Key::BackSpace if texto.is_empty() => NaLinha::IrAoTitulo,
                gdk::Key::ISO_Left_Tab | gdk::Key::Tab if shift => NaLinha::VirarObjetivo,
                gdk::Key::e if ctrl => NaLinha::Editar,
                gdk::Key::Up if !ctrl && !shift && campo.na_primeira_linha() => NaLinha::IrAoTitulo,
                gdk::Key::Down if !ctrl && !shift && campo.na_ultima_linha() => NaLinha::Andar(1),
                _ => return false,
            });
            true
        });

        // colar várias linhas cria um objetivo para cada uma
        let (d, campo) = (dizer.clone(), self.titulo.clone());
        self.titulo.texto.connect_paste_clipboard(move |t| {
            t.stop_signal_emission_by_name("paste-clipboard");
            let (d, campo) = (d.clone(), campo.clone());
            glib::spawn_future_local(async move {
                if let Ok(Some(texto)) = campo.texto.clipboard().read_text_future().await {
                    d(NaLinha::Colar(texto.into()));
                }
            });
        });

        let acoes = gio::SimpleActionGroup::new();
        let d = dizer.clone();
        self.comecei.connect_activate(move |_, _| d(NaLinha::Comecar));
        acoes.add_action(&self.comecei);
        let acao = |nome: &str, o: fn() -> NaLinha| {
            let (a, d) = (gio::SimpleAction::new(nome, None), dizer.clone());
            a.connect_activate(move |_, _| d(o()));
            acoes.add_action(&a);
        };
        acao("editar", || NaLinha::Editar);
        acao("subir", || NaLinha::Mover(-1));
        acao("descer", || NaLinha::Mover(1));
        acao("apagar", || NaLinha::Apagar);
        self.raiz.insert_action_group("linha", Some(&acoes));

        // o botão só aparece por perto, mas continua ao alcance do teclado
        let perto = Rc::new(Cell::new((false, false)));
        let mostrar = {
            let (mais, perto) = (self.mais.clone(), perto.clone());
            move || mais.set_opacity(if perto.get().0 || perto.get().1 { 1.0 } else { 0.0 })
        };
        mostrar();
        let mouse = gtk::EventControllerMotion::new();
        let foco = gtk::EventControllerFocus::new();
        for (em_cima, no_mouse) in [(true, true), (false, true), (true, false), (false, false)] {
            let (perto, mostrar) = (perto.clone(), mostrar.clone());
            let mudar = move || {
                let (m, f) = perto.get();
                perto.set(if no_mouse { (em_cima, f) } else { (m, em_cima) });
                mostrar();
            };
            match (no_mouse, em_cima) {
                (true, true) => drop(mouse.connect_enter(move |_, _, _| mudar())),
                (true, false) => drop(mouse.connect_leave(move |_| mudar())),
                (false, true) => drop(foco.connect_enter(move |_| mudar())),
                (false, false) => drop(foco.connect_leave(move |_| mudar())),
            }
        }
        self.raiz.add_controller(mouse);
        self.raiz.add_controller(foco);
    }

    // ---------- mostrar ----------

    /// Recebe o que está no banco. O texto que a pessoa está escrevendo não é trocado.
    pub fn mostrar(&mut self, o: Objetivo, lembretes: Vec<Lembrete>) {
        let riscou_agora = o.status == StatusObjetivo::Concluido
            && self
                .objetivo
                .as_ref()
                .is_some_and(|a| a.status != StatusObjetivo::Concluido);
        let escrevendo = self.mudou();
        self.objetivo = Some(o);
        self.lembretes = lembretes;
        self.depois_de = None;
        // um espaço ou uma linha vazia no fim ainda não é mudança: fica como está enquanto se escreve
        if !escrevendo && (!self.com_foco() || self.mudou()) {
            let o = self.objetivo.clone().expect("acabou de entrar");
            self.titulo.por(&o.titulo);
            self.detalhes.por(&o.descricao);
        }
        self.pintar();
        if riscou_agora {
            self.animar_risco();
        }
    }

    pub fn com_foco(&self) -> bool {
        self.titulo.com_foco() || self.detalhes.com_foco()
    }

    /// O foco está na linha ou no menu dela.
    pub fn em_uso(&self, janela: &impl IsA<gtk::Root>) -> bool {
        janela.focus().is_some_and(|f| f.is_ancestor(&self.raiz))
    }

    pub fn em_branco(&self) -> bool {
        self.objetivo.is_none() && self.titulo.vazio()
    }

    fn da_frase(&self) -> Option<&Lembrete> {
        let id = frase::id_do_lembrete(self.objetivo.as_ref()?.id);
        self.lembretes.iter().find(|l| l.id == id)
    }

    pub fn pintar(&self) {
        let status = self
            .objetivo
            .as_ref()
            .map_or(StatusObjetivo::Pendente, |o| o.status);
        let feito = status == StatusObjetivo::Concluido;
        let texto = self.titulo.ler();
        {
            let cores = self.cores.borrow();
            self.grifo.set_background_rgba(Some(&cores.grifo));
            self.risco.set_foreground_rgba(Some(&cores.suave));
            self.risco.set_strikethrough_rgba(Some(&cores.tinta));
        }
        let b = self.titulo.texto.buffer();
        b.remove_all_tags(&b.start_iter(), &b.end_iter());
        if feito {
            b.apply_tag(&self.risco, &b.start_iter(), &b.end_iter());
        } else if (self.objetivo.is_none() || self.da_frase().is_some_and(|l| l.ativo) || self.mudou())
            && let Some(f) = frase::ler(&texto, self.mes, textos::agora())
        {
            let i = texto[..f.inicio].chars().count() as i32;
            let fim = i + f.texto.chars().count() as i32;
            b.apply_tag(&self.grifo, &b.iter_at_offset(i), &b.iter_at_offset(fim));
        }

        self.status.set(status);
        if let Some(c) = self.marca.child() {
            c.queue_draw();
        }
        // invisível, e não escondida, para o texto não sair do lugar
        self.marca
            .set_opacity(if self.objetivo.is_some() { 1.0 } else { 0.0 });
        self.marca.set_sensitive(self.objetivo.is_some());
        let situacao = textos::SITUACOES
            .iter()
            .find(|s| s.0 == status)
            .map_or("", |s| s.1);
        nomear(&self.marca, &format!("{texto}: {}", situacao.to_lowercase()));
        self.detalhes
            .raiz
            .set_visible(self.detalhes.texto.buffer().char_count() > 0 || self.detalhes.com_foco());
        self.mais.set_visible(self.objetivo.is_some());
        self.mais.set_menu_model(Some(&menu(status)));
        self.comecei.set_enabled(!feito);

        // a data escrita já aparece grifada; aqui vão os outros lembretes
        let da_frase = self.da_frase().map(|l| l.id);
        let agora = textos::agora();
        let outro = self
            .lembretes
            .iter()
            .filter(|l| !feito && l.ativo && Some(l.id) != da_frase)
            .filter_map(|l| agenda::ocorrencias(l, agora).first().copied())
            .min();
        self.sino
            .set_text(&outro.map(textos::quando_curto).unwrap_or_default());
        self.sino.set_tooltip_text(
            outro
                .map(|q| format!("Vou lembrar {}", textos::quando(q)))
                .as_deref(),
        );
    }

    /// O risco corre da esquerda para a direita, por cima do texto.
    fn animar_risco(&self) {
        if !self.raiz.settings().is_gtk_enable_animations() {
            return;
        }
        let (b, risco, inicio) = (self.titulo.texto.buffer(), self.risco.clone(), Cell::new(None));
        self.titulo.texto.add_tick_callback(move |_, relogio| {
            let agora = relogio.frame_time();
            let desde = inicio.get().unwrap_or(agora);
            inicio.set(Some(desde));
            let parte = ((agora - desde) as f64 / 320_000.0).min(1.0);
            let ate = (f64::from(b.char_count()) * parte).ceil() as i32;
            b.remove_tag(&risco, &b.start_iter(), &b.end_iter());
            b.apply_tag(&risco, &b.start_iter(), &b.iter_at_offset(ate));
            if parte < 1.0 {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    /// O recado do pé da folha; verdadeiro se é um lembrete.
    pub fn dica(&self) -> (String, bool) {
        if self.detalhes.com_foco() {
            return (
                "Enter em uma linha vazia: novo objetivo  ·  Shift+Tab: vira objetivo".into(),
                false,
            );
        }
        let agora = textos::agora();
        let novo = self.novo();
        let Some(f) = frase::ler(&novo.titulo, self.mes, agora) else {
            let d = "Enter: outra linha  ·  Tab: detalhe  ·  Ctrl+Enter: riscar  ·  “todo domingo 18h” vira lembrete";
            return (d.into(), false);
        };
        // o que já está guardado vale mais que a conta refeita: "amanhã" é do dia em que foi escrito
        let id = frase::id_do_lembrete(novo.id);
        let previstos = frase::aplicar(self.objetivo.as_ref(), &novo, self.lembretes.clone(), agora);
        let l = previstos.iter().find(|l| l.id == id);
        let quando = l.and_then(|l| {
            let guardado = (l.data_hora > agora).then_some(l.data_hora);
            agenda::ocorrencias(l, agora).first().copied().or(guardado)
        });
        match quando {
            Some(q) if avisos::funcionam() => {
                let repete = textos::repete(l.map_or(Repeticao::Nenhuma, |l| l.repeticao));
                (format!("Vou lembrar {}{repete}", textos::quando(q)), true)
            }
            Some(_) => (
                "Não consegui agendar o aviso: este Linux está sem os temporizadores do systemd".into(),
                false,
            ),
            None if f.quando <= agora => ("Essa data já passou, então não vou lembrar".into(), false),
            None => ("Sem lembrete para essa data".into(), false),
        }
    }

    // ---------- guardar ----------

    /// O objetivo como está escrito na tela.
    pub fn novo(&self) -> Objetivo {
        let base = self.objetivo.clone().unwrap_or(Objetivo {
            id: Uuid::nil(),
            titulo: String::new(),
            descricao: String::new(),
            mes: self.mes,
            status: StatusObjetivo::Pendente,
            ordem: 0,
            excluido: false,
            revisao: None,
        });
        let limpo = |t: String| t.replace('\0', "");
        Objetivo {
            titulo: limpo(self.titulo.ler()).trim().into(),
            descricao: limpo(self.detalhes.ler()).trim_end().into(),
            ..base
        }
    }

    pub fn mudou(&self) -> bool {
        let n = self.novo();
        let (titulo, descricao) = self
            .objetivo
            .as_ref()
            .map_or(("", ""), |o| (&o.titulo, o.descricao.trim_end()));
        (n.titulo.as_str(), n.descricao.as_str()) != (titulo, descricao)
    }

    pub fn escreveu(&self) {
        // o título é uma linha só, mesmo quando o texto chega arrastado
        let t = self.titulo.ler();
        if t.contains(['\n', '\r']) {
            self.titulo.por(&t.replace(['\n', '\r'], " "));
        }
        self.titulo.limitar(MAX_TITULO);
        self.detalhes.limitar(MAX_DESCRICAO);
        self.pintar();
    }

    /// Abre uma linha de detalhe no fim, pronta para escrever.
    pub fn escrever_detalhe(&self) {
        let t = self.detalhes.ler();
        if !t.is_empty() && !t.ends_with('\n') {
            self.detalhes.por(&format!("{t}\n"));
        }
        self.detalhes.raiz.set_visible(true);
        self.detalhes.focar();
    }

    /// Tira dos detalhes a linha onde está o cursor.
    pub fn tirar_detalhe(&self) -> Option<String> {
        let texto = self.detalhes.ler();
        let mut linhas: Vec<&str> = texto.split('\n').collect();
        let qual = self.detalhes.linha_do_cursor();
        let tirada = linhas.get(qual)?.trim().to_string();
        if tirada.chars().count() > MAX_TITULO {
            return None;
        }
        linhas.remove(qual);
        self.detalhes.por(&linhas.join("\n"));
        Some(tirada)
    }
}

fn ao_teclar(campo: &Campo, acao: impl Fn(gdk::Key, bool, bool) -> bool + 'static) {
    let teclas = gtk::EventControllerKey::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    teclas.connect_key_pressed(move |_, t, _, m| {
        let (ctrl, shift) = (
            m.contains(gdk::ModifierType::CONTROL_MASK),
            m.contains(gdk::ModifierType::SHIFT_MASK),
        );
        if acao(t, ctrl, shift) {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    campo.texto.add_controller(teclas);
}

fn menu(status: StatusObjetivo) -> gio::Menu {
    let secao = |itens: &[(&str, &str)]| {
        let m = gio::Menu::new();
        for (nome, acao) in itens {
            m.append(Some(nome), Some(&format!("linha.{acao}")));
        }
        m
    };
    let comecei = if status == StatusObjetivo::EmAndamento {
        "Ainda não comecei"
    } else {
        "Comecei"
    };
    let m = gio::Menu::new();
    m.append_section(
        None,
        &secao(&[(comecei, "comecei"), ("Lembretes, mês e situação…", "editar")]),
    );
    m.append_section(
        None,
        &secao(&[("Mover para cima", "subir"), ("Mover para baixo", "descer")]),
    );
    m.append_section(None, &secao(&[("Apagar", "apagar")]));
    m
}

/// A bolinha desenhada à mão: vazia, pela metade (em andamento) ou riscada (concluído).
fn bolinha(status: Rc<Cell<StatusObjetivo>>, cores: CoresVivas) -> gtk::DrawingArea {
    const VOLTA: &str = "M12.5 3.2C6.5 2.6 3 7 3.2 12.3 3.5 17.5 7.3 21 12.3 20.8 17.6 20.5 21 16.8 20.8 11.8 20.6 6.8 17 3 11 3.7";
    const MEIA: &str = "M12 3.5a8.5 8.5 0 0 0 0 17z";
    const VISTO: &str = "M7.5 12.5l3.5 4L20.5 4";
    let area = gtk::DrawingArea::builder()
        .content_width(48)
        .content_height(ALTURA)
        .build();
    area.set_draw_func(move |_, c, l, _| {
        let cores = cores.borrow();
        let por = |c: &cairo::Context, d: &str| {
            if let Ok(p) = gsk::Path::parse(d) {
                c.new_path();
                p.to_cairo(c);
            }
        };
        c.translate((f64::from(l) - 21.0) / 2.0, 11.0);
        c.scale(21.0 / 24.0, 21.0 / 24.0);
        c.set_line_cap(cairo::LineCap::Round);
        c.set_line_join(cairo::LineJoin::Round);
        if status.get() == StatusObjetivo::EmAndamento {
            por(c, MEIA);
            pintar(c, &cores.mes);
            let _ = c.fill();
        }
        por(c, VOLTA);
        c.set_line_width(2.0);
        pintar(c, &cores.suave);
        let _ = c.stroke();
        if status.get() == StatusObjetivo::Concluido {
            por(c, VISTO);
            c.set_line_width(3.0);
            pintar(c, &cores.tinta);
            let _ = c.stroke();
        }
    });
    area
}

/// Um risquinho por objetivo, na lateral: os concluídos aparecem primeiro, mais escuros.
pub fn riscos(conta: Rc<Cell<(usize, usize)>>) -> gtk::DrawingArea {
    const MAXIMO: usize = 9;
    let area = gtk::DrawingArea::builder()
        .content_height(16)
        .content_width(0)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(move |a, c, _, _| {
        let (total, feitos) = conta.get();
        let cor = a.color();
        c.set_line_width(2.0);
        c.set_line_cap(cairo::LineCap::Round);
        for i in 0..total.min(MAXIMO) {
            pintar(c, &cor.with_alpha(if i < feitos { 1.0 } else { 0.3 }));
            let x = 4.0 + 5.0 * i as f64;
            c.move_to(x + 1.0, 2.0);
            c.line_to(x - 1.0, 14.0);
            let _ = c.stroke();
        }
    });
    area
}

pub fn largura_dos_riscos(total: usize) -> i32 {
    if total == 0 {
        0
    } else {
        3 + 5 * total.min(9) as i32
    }
}

/// O ponto colorido do mês na lateral; fica da cor da caneta no mês aberto.
pub fn ponto(mes: i32, aberto: Rc<Cell<i32>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(10)
        .content_height(10)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(move |_, c, _, _| {
        let hex = if aberto.get() == mes {
            folhas::CANETA
        } else {
            &folhas::folha(mes).cor
        };
        pintar(c, &folhas::cor(hex));
        c.arc(5.0, 5.0, 5.0, 0.0, std::f64::consts::TAU);
        let _ = c.fill();
    });
    area
}

pub fn rotulo(texto: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(texto)
        .css_classes(classes.to_vec())
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .build()
}
