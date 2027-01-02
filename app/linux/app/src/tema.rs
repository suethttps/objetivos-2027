//! As cores do caderno: papel, tinta e a cor da folha aberta, no tema claro e no escuro.

use crate::folhas::{CANETA, cor, folha};
use relm4::{
    adw,
    gtk::{self, gdk},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Cores {
    pub mes: gdk::RGBA,
    pub papel: gdk::RGBA,
    pub lateral: gdk::RGBA,
    pub tinta: gdk::RGBA,
    pub suave: gdk::RGBA,
    pub linha: gdk::RGBA,
    pub grifo: gdk::RGBA,
}

impl Cores {
    pub fn do_mes(mes: i32) -> Self {
        let estilo = adw::StyleManager::default();
        let escuro = estilo.is_dark();
        let um = |claro: &str, no_escuro: &str| cor(if escuro { no_escuro } else { claro });
        let (da_folha, papel) = (cor(&folha(mes).cor), um("#FFFFFF", "#232225"));
        let forte = estilo.is_high_contrast();
        let tinta = um("#211E1A", "#F3F0EA");
        Self {
            mes: da_folha,
            papel,
            lateral: um("#F1EFEA", "#1A191C"),
            tinta,
            suave: if forte { tinta } else { um("#6A645B", "#AAA49A") },
            linha: if forte { tinta } else { um("#E4ECF3", "#323036") },
            grifo: misturar(da_folha, papel, if escuro { 0.38 } else { 0.62 }),
        }
    }

    pub fn css(&self) -> String {
        let Self {
            mes,
            papel,
            lateral,
            tinta,
            suave,
            linha,
            ..
        } = self;
        format!(
            r#"
window.caderno, .caderno headerbar {{ background: {lateral}; color: {tinta}; box-shadow: none; }}
window.caderno, dialog {{ --accent-bg-color: {mes}; --accent-fg-color: {CANETA}; }}
.mao {{ font-family: "Shantell Sans", "Segoe Print", "Comic Neue", "Comic Sans MS", "Cantarell", sans-serif; font-weight: bold; }}
.meses, .meses row {{ background: none; }}
.meses row {{ padding: 0; min-height: 45px; border-radius: 9px 0 0 9px; color: {tinta}; font-size: 16px; }}
.meses row:selected {{ background: {mes}; color: {CANETA}; font-weight: 600; }}
.conta {{ padding: 7px 10px; font-weight: normal; font-size: 12.5px; }}
.suave {{ color: {suave}; }}
.papel {{ background: {papel}; color: {tinta}; }}
.capa {{ background: {mes}; color: {CANETA}; }}
.capa .titulo {{ font-size: 46px; }}
.capa .resumo {{ font-size: 14px; }}
.pagina {{ background: none; box-shadow: none; padding: 0; min-height: 42px; font-size: 18px; color: {tinta}; border-radius: 0; }}
.pagina.fechada {{ opacity: 0.5; }}
textview.escrita, textview.escrita text {{ background: none; color: {tinta}; caret-color: {tinta}; }}
textview.escrita.detalhe, textview.escrita.detalhe text {{ color: {suave}; }}
textview.escrita text selection {{ background: {mes}; color: {CANETA}; }}
.titulo-linha {{ font-size: 17px; }}
.texto-dia {{ font-size: 16px; }}
.detalhe {{ font-size: 15px; }}
.bolinha, .discreto > button {{ background: none; box-shadow: none; padding: 0; min-height: 0; min-width: 0; border-radius: 6px; }}
.discreto > button {{ padding: 3px 7px; color: {suave}; }}
.discreto > button:hover {{ background: {linha}; color: {tinta}; }}
.miudo {{ font-size: 13px; }}
.etiqueta {{ border-radius: 6px; color: {tinta}; }}
.etiqueta.hoje {{ background: {mes}; color: {CANETA}; }}
.etiqueta.depois .numero, .etiqueta:not(.hoje) .semana {{ color: {suave}; }}
.etiqueta .numero {{ font-size: 16px; font-weight: 600; }}
.etiqueta .semana {{ font-size: 12.5px; }}
.dica {{ font-size: 13px; padding: 4px 10px; border-radius: 6px; color: {suave}; }}
.dica.destaque {{ background: {mes}; color: {CANETA}; font-weight: 600; }}
.post-it {{ background: #FFE66B; color: {CANETA}; border-radius: 1px 1px 24px 1px; padding: 14px 16px 16px; font-weight: normal;
    box-shadow: 0 5px 12px rgba(0, 0, 0, 0.3); transform: rotate(-2.2deg); transition: transform 150ms; }}
.post-it:hover {{ transform: none; }}
.post-it .quando {{ font-size: 13px; }}
.post-it .mao {{ font-size: 15px; }}
"#
        )
    }
}

fn misturar(a: gdk::RGBA, b: gdk::RGBA, quanto: f32) -> gdk::RGBA {
    let m = |x: f32, y: f32| x * quanto + y * (1.0 - quanto);
    gdk::RGBA::new(
        m(a.red(), b.red()),
        m(a.green(), b.green()),
        m(a.blue(), b.blue()),
        1.0,
    )
}

/// Aplica as cores ao app todo, no lugar das anteriores.
pub fn aplicar(provedor: &gtk::CssProvider, cores: &Cores) {
    provedor.load_from_string(&cores.css());
}
