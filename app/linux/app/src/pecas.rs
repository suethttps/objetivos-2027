//! Peças do caderno: a folha pautada e o campo de escrita alinhado a ela.

use crate::{folhas::pintar, tema::Cores};
use relm4::gtk::{self, glib, graphene, pango, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Cada linha de texto ocupa uma linha da pauta.
pub const ALTURA: i32 = 34;

pub type CoresVivas = Rc<RefCell<Cores>>;

/// A folha pautada, com o risco da margem, e o conteúdo por cima dela.
pub fn pauta(conteudo: &impl IsA<gtk::Widget>, margem: f64, cores: CoresVivas) -> gtk::Overlay {
    let linhas = gtk::DrawingArea::new();
    linhas.set_draw_func(move |area, c, largura, altura| {
        let cores = cores.borrow();
        // um pixel do monitor por linha, sem borrar em telas com escala
        let pixel = 1.0 / f64::from(area.scale_factor().max(1));
        pintar(c, &cores.linha);
        for y in (ALTURA..altura).step_by(ALTURA as usize) {
            c.rectangle(0.0, f64::from(y) - pixel, largura.into(), pixel.max(1.0));
        }
        let _ = c.fill();
        pintar(c, &cores.mes.with_alpha(0.7));
        c.rectangle(margem, 0.0, 2.0, altura.into());
        let _ = c.fill();
    });
    let folha = gtk::Overlay::builder().child(&linhas).build();
    folha.add_overlay(conteudo);
    folha.set_measure_overlay(conteudo, true);
    folha
}

/// Um campo sem moldura que cresce com o texto, e o convite que aparece quando está vazio.
#[derive(Clone)]
pub struct Campo {
    pub raiz: gtk::Overlay,
    pub texto: gtk::TextView,
    convite: gtk::Label,
}

impl Campo {
    pub fn novo(classe: &str, nome: &str) -> Self {
        let texto = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .hexpand(true)
            // sem altura, o GTK não chega a medir o texto
            .height_request(ALTURA)
            .css_classes(["escrita", classe])
            .build();
        nomear(&texto, nome);
        let convite = gtk::Label::builder()
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .height_request(ALTURA)
            .margin_top(2)
            .ellipsize(pango::EllipsizeMode::End)
            .can_target(false)
            .css_classes(["suave", classe])
            .build();
        let raiz = gtk::Overlay::builder().child(&texto).build();
        raiz.add_overlay(&convite);
        texto.connect_realize(alinhar);
        let c = convite.clone();
        texto
            .buffer()
            .connect_changed(move |b| c.set_visible(b.char_count() == 0));
        Self { raiz, texto, convite }
    }

    pub fn convidar(&self, texto: &str) {
        self.convite.set_text(texto);
    }

    pub fn ler(&self) -> String {
        let b = self.texto.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).into()
    }

    /// Troca o texto sem tirar o cursor do lugar.
    pub fn por(&self, novo: &str) {
        if self.ler() == novo {
            return;
        }
        let b = self.texto.buffer();
        let cursor = b.cursor_position();
        b.set_text(novo);
        b.place_cursor(&b.iter_at_offset(cursor.min(b.char_count())));
    }

    /// Corta o que passa do limite da API, como ao colar um texto enorme.
    pub fn limitar(&self, max: usize) {
        let b = self.texto.buffer();
        if b.char_count() as usize > max {
            b.delete(&mut b.iter_at_offset(max as i32), &mut b.end_iter());
        }
    }

    pub fn vazio(&self) -> bool {
        self.ler().trim().is_empty()
    }

    /// O cursor está aqui, mesmo que a pessoa esteja em outro programa.
    pub fn com_foco(&self) -> bool {
        self.texto.is_focus()
    }

    pub fn focar(&self) {
        let b = self.texto.buffer();
        b.place_cursor(&b.end_iter());
        self.texto.grab_focus();
    }

    fn altura_de(&self, i: &gtk::TextIter) -> i32 {
        self.texto.iter_location(i).y()
    }

    fn cursor(&self) -> gtk::TextIter {
        let b = self.texto.buffer();
        b.iter_at_mark(&b.get_insert())
    }

    pub fn na_primeira_linha(&self) -> bool {
        self.altura_de(&self.cursor()) <= self.altura_de(&self.texto.buffer().start_iter())
    }

    pub fn na_ultima_linha(&self) -> bool {
        self.altura_de(&self.cursor()) >= self.altura_de(&self.texto.buffer().end_iter())
    }

    /// Número da linha do cursor, contando só as quebras escritas.
    pub fn linha_do_cursor(&self) -> usize {
        self.cursor().line().max(0) as usize
    }

    /// Rola a página até o cursor aparecer, com uma linha de folga.
    pub fn mostrar_cursor(&self, rolagem: &gtk::ScrolledWindow) {
        let Some(conteudo) = rolagem.child() else { return };
        let r = self.texto.iter_location(&self.cursor());
        let (_, y) = self
            .texto
            .buffer_to_window_coords(gtk::TextWindowType::Widget, r.x(), r.y());
        let Some(p) = self
            .texto
            .compute_point(&conteudo, &graphene::Point::new(0.0, y as f32))
        else {
            return;
        };
        // o conteúdo já vem deslocado pela rolagem quando é um Viewport
        let ajuste = rolagem.vadjustment();
        let (y, folga) = (f64::from(p.y()), f64::from(ALTURA));
        let topo = if conteudo.is::<gtk::Viewport>() {
            y + ajuste.value()
        } else {
            y
        };
        if topo + folga * 1.5 > ajuste.value() + ajuste.page_size() {
            ajuste.set_value(topo + folga * 1.5 - ajuste.page_size());
        } else if topo - folga * 0.5 < ajuste.value() {
            ajuste.set_value(topo - folga * 0.5);
        }
    }
}

pub fn nomear(w: &impl IsA<gtk::Accessible>, nome: &str) {
    w.update_property(&[gtk::accessible::Property::Label(nome)]);
}

/// Distribui o espaço em volta do texto para cada linha ter a altura da pauta.
fn alinhar(t: &gtk::TextView) {
    let m = t.pango_context().metrics(None, None);
    let sobra = (ALTURA - (m.ascent() + m.descent() + pango::SCALE / 2) / pango::SCALE).max(0);
    // a base do texto fica perto da linha, como na escrita à mão
    t.set_pixels_above_lines(sobra * 2 / 3);
    t.set_pixels_below_lines(sobra - sobra * 2 / 3);
    t.set_pixels_inside_wrap(sobra);
}

/// Espera a tela se ajustar às mudanças antes de medir ou rolar.
pub fn depois_do_ajuste(w: &impl IsA<gtk::Widget>, acao: impl FnOnce() + 'static) {
    let (acao, quadros) = (Cell::new(Some(acao)), Cell::new(0));
    w.add_tick_callback(move |_, _| {
        quadros.set(quadros.get() + 1);
        if quadros.get() < 3 {
            return glib::ControlFlow::Continue;
        }
        if let Some(a) = acao.take() {
            a();
        }
        glib::ControlFlow::Break
    });
}
