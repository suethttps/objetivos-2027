//! Um dia do diário: a data na margem e o que a pessoa fez, em quantas linhas quiser.

use crate::{
    caderno::Msg,
    linha::rotulo,
    pecas::{ALTURA, Campo},
    textos,
};
use chrono::{Datelike, NaiveDate};
use objetivos_core::MAX_TEXTO_DIA;
use relm4::{
    Sender,
    gtk::{self, gdk, glib, prelude::*},
};

/// Onde fica o risco da margem do diário.
pub const MARGEM: i32 = 82;

#[derive(Debug)]
pub enum NoDia {
    Escreveu,
    Entrou,
    Saiu,
    Andar(isize),
}

pub struct LinhaDia {
    pub data: NaiveDate,
    pub raiz: gtk::Box,
    pub campo: Campo,
    etiqueta: gtk::Box,
    guardado: String,
}

impl LinhaDia {
    pub fn nova(data: NaiveDate, enviar: &Sender<Msg>) -> Self {
        let campo = Campo::novo("texto-dia", &textos::dia(data));
        campo.raiz.set_margin_start(12);
        campo.raiz.set_margin_end(16);
        let numero = rotulo(&data.day().to_string(), &["numero"]);
        numero.set_width_request(24);
        numero.set_xalign(1.0);
        let etiqueta = gtk::Box::builder()
            .spacing(6)
            .halign(gtk::Align::Center)
            .css_classes(["etiqueta"])
            .build();
        etiqueta.append(&numero);
        etiqueta.append(&rotulo(&textos::semana_curta(data), &["semana"]));
        etiqueta.set_size_request(MARGEM - 16, ALTURA - 7);
        etiqueta.set_margin_top(6);
        etiqueta.set_margin_bottom(1);
        etiqueta.set_margin_start(8);
        etiqueta.set_margin_end(8);
        etiqueta.set_valign(gtk::Align::Start);
        let raiz = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        raiz.append(&etiqueta);
        raiz.append(&campo.raiz);

        // clicar na data também começa a escrever
        let clique = gtk::GestureClick::new();
        let c = campo.clone();
        clique.connect_pressed(move |_, _, _, _| c.focar());
        etiqueta.add_controller(clique);

        let enviar = enviar.clone();
        let dizer = move |o| enviar.emit(Msg::Dia(data, o));
        let d = dizer.clone();
        campo.texto.buffer().connect_changed(move |_| d(NoDia::Escreveu));
        let foco = gtk::EventControllerFocus::new();
        let (d, e) = (dizer.clone(), dizer.clone());
        foco.connect_enter(move |_| d(NoDia::Entrou));
        foco.connect_leave(move |_| e(NoDia::Saiu));
        campo.texto.add_controller(foco);
        let teclas = gtk::EventControllerKey::builder()
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        let c = campo.clone();
        teclas.connect_key_pressed(move |_, t, _, m| {
            let solto = !m.intersects(
                gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::ALT_MASK,
            );
            dizer(match t {
                gdk::Key::Up if solto && c.na_primeira_linha() => NoDia::Andar(-1),
                gdk::Key::Down if solto && c.na_ultima_linha() => NoDia::Andar(1),
                _ => return glib::Propagation::Proceed,
            });
            glib::Propagation::Stop
        });
        campo.texto.add_controller(teclas);
        Self {
            data,
            raiz,
            campo,
            etiqueta,
            guardado: String::new(),
        }
    }

    /// O que está escrito, sem linhas vazias no fim.
    fn limpo(&self) -> String {
        self.campo.ler().replace('\0', "").trim_end().into()
    }

    pub fn mostrar(&mut self, texto: &str, hoje: NaiveDate) {
        // o que a pessoa está escrevendo não é trocado
        let escrevendo = self.limpo() != self.guardado;
        self.guardado = texto.into();
        if !escrevendo && self.limpo() != texto {
            self.campo.por(texto);
        }
        let classe = |nome, tem| {
            if tem {
                self.etiqueta.add_css_class(nome)
            } else {
                self.etiqueta.remove_css_class(nome)
            }
        };
        classe("hoje", self.data == hoje);
        classe("depois", self.data > hoje);
        self.campo.convidar(if self.data == hoje {
            "O que você fez hoje?"
        } else {
            ""
        });
    }

    /// O texto a gravar, se mudou.
    pub fn a_guardar(&mut self) -> Option<String> {
        let t = self.limpo();
        if t == self.guardado {
            return None;
        }
        self.guardado = t.clone();
        Some(t)
    }

    pub fn escreveu(&self) {
        self.campo.limitar(MAX_TEXTO_DIA);
    }

    pub fn dica(&self) -> String {
        format!(
            "{}  ·  Enter: outra linha  ·  setas: mudar de dia  ·  Ctrl+D: hoje",
            textos::dia(self.data)
        )
    }
}
