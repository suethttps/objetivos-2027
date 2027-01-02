//! Dados do app Linux, sem tela: banco local, sincronização, agenda de avisos, listas coladas
//! e datas escritas no texto. As regras são as mesmas dos outros apps; os casos comuns ficam
//! em `contracts/casos`.

pub mod agenda;
pub mod api;
pub mod banco;
pub mod colagem;
pub mod frase;
pub mod sincronizador;

pub use objetivos_core::{Dia, Lembrete, Objetivo, Repeticao, StatusObjetivo};
