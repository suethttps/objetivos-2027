//! Separa uma lista colada em objetivos: um por linha, sem o marcador da frente. Uma linha
//! mais para dentro vira detalhe da de cima.

use fancy_regex::Regex;
use objetivos_core::{MAX_DESCRICAO, MAX_TITULO};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemColado {
    pub titulo: String,
    pub descricao: String,
    pub feito: bool,
}

static LINHA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?<recuo>\s*)(?:[-*+•‣◦▪●–—·]\s+|[0-9]{1,3}[.)]\s+)?",
        r"(?:\[(?<caixa>[ xX]?)\]\s*|(?<feito>[☑✅✔])\x{FE0F}?\s*|[☐⬜]\x{FE0F}?\s*)?(?<texto>.*?)\s*$",
    ))
    .expect("padrão válido")
});

pub fn ler(texto: &str) -> Vec<ItemColado> {
    let texto = texto.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "");
    let linhas: Vec<(usize, String, bool)> = texto
        .split('\n')
        .filter_map(|l| {
            let m = LINHA.captures(l).ok().flatten()?;
            let grupo = |n| m.name(n).map_or("", |g| g.as_str());
            let feito = !grupo("feito").is_empty() || grupo("caixa").eq_ignore_ascii_case("x");
            let recuo = grupo("recuo")
                .chars()
                .map(|c| if c == '\t' { 4 } else { 1 })
                .sum();
            (!grupo("texto").is_empty()).then(|| (recuo, grupo("texto").to_string(), feito))
        })
        .collect();
    let margem = linhas.iter().map(|l| l.0).min().unwrap_or(0);
    let mut itens: Vec<ItemColado> = Vec::new();
    for (recuo, linha, feito) in linhas {
        if let Some(dono) = itens.last_mut()
            && recuo > margem
            && dono.descricao.chars().count() + linha.chars().count() < MAX_DESCRICAO
        {
            if !dono.descricao.is_empty() {
                dono.descricao.push('\n');
            }
            dono.descricao.push_str(&linha);
            continue;
        }
        // o que não cabe no título continua no detalhe
        let (titulo, descricao) = match linha.char_indices().nth(MAX_TITULO) {
            None => (linha, String::new()),
            Some((limite, c)) => {
                let fim = limite + if c == ' ' { 1 } else { 0 };
                let corte = linha[..fim].rfind(' ').filter(|c| *c > 0).unwrap_or(limite);
                (
                    linha[..corte].to_string(),
                    linha[corte..].trim().chars().take(MAX_DESCRICAO).collect(),
                )
            }
        };
        itens.push(ItemColado {
            titulo,
            descricao,
            feito,
        });
    }
    itens
}
