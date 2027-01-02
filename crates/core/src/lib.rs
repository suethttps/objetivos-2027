//! Modelos e regras comuns à API e ao app Linux. Os nomes e limites seguem
//! `contracts/openapi.yaml`.

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_TITULO: usize = 200;
pub const MAX_DESCRICAO: usize = 5000;
pub const MAX_TEXTO_DIA: usize = 20_000;
/// Limite de cada lista em um envio de sincronização.
pub const MAX_ITENS: usize = 500;

/// Enum gravado como texto, igual no JSON e no banco.
macro_rules! enum_texto {
    ($(#[$doc:meta])* $nome:ident { $($var:ident = $txt:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $nome { $(#[serde(rename = $txt)] $var),+ }

        impl $nome {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$var => $txt),+ }
            }
        }

        impl std::str::FromStr for $nome {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                match s { $($txt => Ok(Self::$var),)+ _ => Err(format!("valor desconhecido: {s}")) }
            }
        }
    };
}

enum_texto!(StatusObjetivo { Pendente = "pendente", EmAndamento = "em_andamento", Concluido = "concluido" });
enum_texto!(Repeticao { Nenhuma = "nenhuma", Diaria = "diaria", Semanal = "semanal", Mensal = "mensal" });
enum_texto!(Plataforma { Android = "android", Windows = "windows", Linux = "linux" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Objetivo {
    pub id: Uuid,
    pub titulo: String,
    pub descricao: String,
    pub mes: i32,
    pub status: StatusObjetivo,
    pub ordem: i32,
    pub excluido: bool,
    /// Só vem nas respostas da API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisao: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lembrete {
    pub id: Uuid,
    pub objetivo_id: Uuid,
    /// Hora local, sem fuso.
    #[serde(with = "data_hora")]
    pub data_hora: NaiveDateTime,
    pub repeticao: Repeticao,
    pub ativo: bool,
    pub excluido: bool,
    /// Só vem nas respostas da API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisao: Option<i64>,
}

/// O que a pessoa fez em um dia de 2027. A data é a identidade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dia {
    #[serde(with = "data")]
    pub data: NaiveDate,
    pub texto: String,
    /// Só vem nas respostas da API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revisao: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PedidoSincronizacao {
    /// Última revisão que o aparelho recebeu.
    pub desde: i64,
    pub objetivos: Vec<Objetivo>,
    pub lembretes: Vec<Lembrete>,
    pub dias: Vec<Dia>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespostaSincronizacao {
    pub revisao: i64,
    pub tem_mais: bool,
    pub objetivos: Vec<Objetivo>,
    pub lembretes: Vec<Lembrete>,
    pub dias: Vec<Dia>,
}

impl Objetivo {
    pub fn validar(&self) -> Result<(), String> {
        texto("o título", &self.titulo, MAX_TITULO)?;
        if self.titulo.trim().is_empty() {
            return Err("o título é obrigatório".into());
        }
        texto("a descrição", &self.descricao, MAX_DESCRICAO)?;
        if !(1..=12).contains(&self.mes) {
            return Err("o mês deve ser de 1 a 12".into());
        }
        if self.ordem < 0 {
            return Err("a ordem não pode ser negativa".into());
        }
        Ok(())
    }
}

impl Dia {
    pub fn validar(&self) -> Result<(), String> {
        if self.data.year() != 2027 {
            return Err("a data deve ser de 2027".into());
        }
        texto("o texto", &self.texto, MAX_TEXTO_DIA)
    }
}

impl PedidoSincronizacao {
    pub fn validar(&self) -> Result<(), String> {
        if self.desde < 0 {
            return Err("`desde` não pode ser negativo".into());
        }
        if [self.objetivos.len(), self.lembretes.len(), self.dias.len()]
            .iter()
            .any(|n| *n > MAX_ITENS)
        {
            return Err(format!("envie no máximo {MAX_ITENS} itens de cada tipo"));
        }
        for o in &self.objetivos {
            o.validar().map_err(|e| format!("objetivo {}: {e}", o.id))?;
        }
        for d in &self.dias {
            d.validar().map_err(|e| format!("dia {}: {e}", d.data))?;
        }
        Ok(())
    }
}

/// Confere o tamanho e recusa o caractere nulo, que o Postgres não grava.
pub fn texto(nome: &str, valor: &str, max: usize) -> Result<(), String> {
    if valor.contains('\0') {
        return Err(format!("{nome} tem um caractere inválido"));
    }
    if valor.chars().count() > max {
        return Err(format!("{nome} pode ter até {max} caracteres"));
    }
    Ok(())
}

mod data_hora {
    use chrono::NaiveDateTime;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    const FORMATO: &str = "%Y-%m-%dT%H:%M";

    pub fn serialize<S: Serializer>(v: &NaiveDateTime, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&v.format(FORMATO))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDateTime, D::Error> {
        let txt = String::deserialize(d)?;
        NaiveDateTime::parse_from_str(&txt, FORMATO)
            .ok()
            // o chrono aceita "2027-3-1"; o contrato, não
            .filter(|v| v.format(FORMATO).to_string() == txt)
            .ok_or_else(|| D::Error::custom("data e hora devem ser como 2027-03-10T09:00"))
    }
}

mod data {
    use chrono::NaiveDate;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    const FORMATO: &str = "%Y-%m-%d";

    pub fn serialize<S: Serializer>(v: &NaiveDate, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&v.format(FORMATO))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
        let txt = String::deserialize(d)?;
        NaiveDate::parse_from_str(&txt, FORMATO)
            .ok()
            .filter(|v| v.format(FORMATO).to_string() == txt)
            .ok_or_else(|| D::Error::custom("a data deve ser como 2027-03-10"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn objetivo() -> Objetivo {
        Objetivo {
            id: Uuid::now_v7(),
            titulo: "Ler 2 livros".into(),
            descricao: String::new(),
            mes: 3,
            status: StatusObjetivo::Pendente,
            ordem: 0,
            excluido: false,
            revisao: None,
        }
    }

    #[test]
    fn valida_objetivo() {
        assert!(objetivo().validar().is_ok());
        // o limite conta caracteres, não bytes
        assert!(
            Objetivo {
                titulo: "é".repeat(MAX_TITULO),
                ..objetivo()
            }
            .validar()
            .is_ok()
        );
        for ruim in [
            Objetivo {
                titulo: "  ".into(),
                ..objetivo()
            },
            Objetivo {
                titulo: "a".repeat(MAX_TITULO + 1),
                ..objetivo()
            },
            Objetivo {
                titulo: "a\0".into(),
                ..objetivo()
            },
            Objetivo {
                descricao: "a".repeat(MAX_DESCRICAO + 1),
                ..objetivo()
            },
            Objetivo { mes: 0, ..objetivo() },
            Objetivo {
                mes: 13,
                ..objetivo()
            },
            Objetivo {
                ordem: -1,
                ..objetivo()
            },
        ] {
            assert!(ruim.validar().is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn valida_dia() {
        let ler = |d: &str| serde_json::from_value::<Dia>(json!({ "data": d, "texto": "corri" }));
        let dia = ler("2027-03-10").unwrap();
        assert!(dia.validar().is_ok());
        assert_eq!(
            serde_json::to_value(&dia).unwrap(),
            json!({ "data": "2027-03-10", "texto": "corri" })
        );
        for ruim in ["2027-3-10", "2027-02-30", "2027-03-10T09:00", ""] {
            assert!(ler(ruim).is_err(), "{ruim}");
        }
        assert!(ler("2026-12-31").unwrap().validar().is_err());
        let longo = "a".repeat(MAX_TEXTO_DIA + 1);
        assert!(Dia { texto: longo, ..dia }.validar().is_err());
    }

    #[test]
    fn data_hora_segue_o_contrato() {
        let ler = |d: &str| {
            serde_json::from_value::<Lembrete>(json!({
                "id": Uuid::now_v7(), "objetivo_id": Uuid::now_v7(), "data_hora": d,
                "repeticao": "mensal", "ativo": true, "excluido": false
            }))
        };
        let l = ler("2027-03-10T09:00").unwrap();
        assert_eq!(serde_json::to_value(&l).unwrap()["data_hora"], "2027-03-10T09:00");
        for ruim in [
            "2027-3-10T09:00",
            "2027-02-30T09:00",
            "2027-03-10T25:00",
            "2027-03-10T09:00Z",
            "",
        ] {
            assert!(ler(ruim).is_err(), "{ruim}");
        }
    }
}
