//! A cor e o desenho da folha de cada mês, de contracts/folhas.json. Os traços são caminhos de
//! SVG numa área de 260 por 148.

use relm4::gtk::{self, cairo, gdk, gsk, prelude::*};
use serde::Deserialize;
use std::{cell::Cell, rc::Rc, sync::LazyLock};

pub const CANETA: &str = "#211E1A";
pub const TAMANHO: (i32, i32) = (260, 148);

#[derive(Deserialize)]
pub struct Folha {
    pub nome: String,
    pub cor: String,
    tracos: Vec<Traco>,
}

#[derive(Deserialize)]
struct Traco {
    d: String,
    cheio: bool,
    /// Graus e o centro do giro.
    giro: [f64; 3],
}

static FOLHAS: LazyLock<Vec<Folha>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../contracts/folhas.json")).expect("folhas válidas")
});

pub fn folha(mes: i32) -> &'static Folha {
    &FOLHAS[(mes.clamp(1, 12) - 1) as usize]
}

pub fn nomes() -> Vec<&'static str> {
    FOLHAS.iter().map(|f| f.nome.as_str()).collect()
}

pub fn cor(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLACK)
}

pub fn pintar(c: &cairo::Context, cor: &gdk::RGBA) {
    c.set_source_rgba(
        cor.red().into(),
        cor.green().into(),
        cor.blue().into(),
        cor.alpha().into(),
    );
}

/// Uma área que mostra o desenho do mês guardado em `mes`.
pub fn desenho(mes: Rc<Cell<i32>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(TAMANHO.0)
        .content_height(TAMANHO.1)
        .build();
    area.set_draw_func(move |_, c, _, _| {
        c.set_line_width(3.0);
        c.set_line_cap(cairo::LineCap::Round);
        c.set_line_join(cairo::LineJoin::Round);
        for t in &folha(mes.get()).tracos {
            let Ok(caminho) = gsk::Path::parse(&t.d) else {
                continue;
            };
            let [graus, x, y] = t.giro;
            let _ = c.save();
            c.translate(x, y);
            c.rotate(graus.to_radians());
            c.translate(-x, -y);
            c.new_path();
            caminho.to_cairo(c);
            if t.cheio {
                c.set_source_rgba(1.0, 1.0, 1.0, 0.53);
                let _ = c.fill_preserve();
            }
            pintar(c, &cor(CANETA));
            let _ = c.stroke();
            let _ = c.restore();
        }
    });
    area
}
