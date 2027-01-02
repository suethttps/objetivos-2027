//! Dados deste computador, em SQLite. Cada mudança local ganha uma versão em `pendente`; zero
//! quer dizer que a API já tem o item. Se a pessoa edita durante um envio, a versão muda e o
//! item continua pendente.

use crate::{Dia, Lembrete, Objetivo, StatusObjetivo, sincronizador::travar};
use chrono::{NaiveDate, NaiveDateTime};
use objetivos_core::{MAX_ITENS, MAX_TEXTO_DIA, PedidoSincronizacao, RespostaSincronizacao};
use rusqlite::{
    Connection, OptionalExtension, Params, Result, Row, TransactionBehavior, params, types::Type,
};
use std::{collections::HashMap, path::Path, sync::Mutex, time::Duration};
use uuid::Uuid;

const DATA_HORA: &str = "%Y-%m-%dT%H:%M";

/// Itens a enviar e a versão local de cada um no momento em que foram lidos.
pub struct Envio {
    pub pedido: PedidoSincronizacao,
    versoes: HashMap<Uuid, i64>,
    versoes_dias: HashMap<NaiveDate, i64>,
}

pub struct Banco {
    conexao: Mutex<Connection>,
    /// Recebe verdadeiro se foi a pessoa que mudou os dados; falso se veio da API.
    ao_mudar: Box<dyn Fn(bool) + Send + Sync>,
}

impl Banco {
    pub fn abrir(arquivo: &Path, ao_mudar: impl Fn(bool) + Send + Sync + 'static) -> Result<Self> {
        let c = Connection::open(arquivo)?;
        // o aviso do systemd abre o mesmo banco em outro processo
        c.busy_timeout(Duration::from_secs(5))?;
        c.execute_batch(
            "create table if not exists objetivos (
                 id text primary key, titulo text not null, descricao text not null, mes int not null,
                 status text not null, ordem int not null, excluido int not null, pendente int not null);
             create table if not exists lembretes (
                 id text primary key, objetivo_id text not null, data_hora text not null,
                 repeticao text not null, ativo int not null, excluido int not null, pendente int not null);
             create index if not exists lembretes_objetivo on lembretes (objetivo_id);
             -- somar: escrito antes de entrar na conta, espera o texto dela para juntar os dois
             create table if not exists dias (data text primary key, texto text not null, somar int not null, pendente int not null);
             create table if not exists ajustes (chave text primary key, valor text not null);",
        )?;
        Ok(Self {
            conexao: Mutex::new(c),
            ao_mudar: Box::new(ao_mudar),
        })
    }

    /// Faz tudo numa transação: ou grava tudo, ou nada.
    fn usar<T>(&self, acao: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut c = travar(&self.conexao);
        let t = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let r = acao(&t)?;
        t.commit()?;
        Ok(r)
    }

    fn mudar<T>(&self, acao: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let r = self.usar(acao)?;
        (self.ao_mudar)(true);
        Ok(r)
    }

    // ---------- leitura ----------

    pub fn objetivos(&self) -> Result<Vec<Objetivo>> {
        self.usar(|c| objetivos(c, "where not excluido order by mes, ordem, id", []))
    }

    /// Lembretes que valem, de objetivos que existem.
    pub fn lembretes(&self) -> Result<Vec<Lembrete>> {
        let filtro = "where not excluido and objetivo_id in (select id from objetivos where not excluido) order by data_hora, id";
        self.usar(|c| lembretes(c, filtro, []))
    }

    pub fn lembretes_de(&self, objetivo: Uuid) -> Result<Vec<Lembrete>> {
        self.usar(|c| {
            lembretes(
                c,
                "where not excluido and objetivo_id = ?1 order by data_hora, id",
                [objetivo.to_string()],
            )
        })
    }

    /// Os dias com algo escrito, em ordem.
    pub fn dias(&self) -> Result<Vec<Dia>> {
        self.usar(|c| dias(c, "where texto <> '' order by data", []))
    }

    pub fn ajuste(&self, chave: &str) -> Result<Option<String>> {
        self.usar(|c| ajuste(c, chave))
    }

    /// Valor só deste computador; não conta como mudança dos dados.
    pub fn ajustar(&self, chave: &str, valor: &str) -> Result<()> {
        self.usar(|c| ajustar(c, chave, valor))
    }

    // ---------- mudanças da pessoa ----------

    pub fn escrever(&self, data: NaiveDate, texto: &str) -> Result<()> {
        self.mudar(|c| {
            let antes = dias(c, "where data = ?1", [data.to_string()])?;
            if antes.first().map_or("", |d| &d.texto) == texto {
                return Ok(());
            }
            c.execute(
                "insert into dias values (?1, ?2, 0, ?3)
                 on conflict do update set texto = excluded.texto, pendente = excluded.pendente",
                params![data.to_string(), texto, proxima_versao(c)?],
            )?;
            Ok(())
        })
    }

    /// Grava o objetivo e a lista completa dos lembretes dele. Os que saíram da lista são
    /// excluídos. Um objetivo novo fica logo depois de `depois_de` ou, sem ele, no fim do mês.
    pub fn salvar(&self, mut o: Objetivo, lista: &[Lembrete], depois_de: Option<Uuid>) -> Result<Objetivo> {
        self.mudar(|c| {
            o.revisao = None;
            let antes = objetivos(c, "where id = ?1", [o.id.to_string()])?.pop();
            // novo no mês: vai para o fim da lista
            if antes.as_ref().is_none_or(|a| a.mes != o.mes) {
                let sql = "select coalesce(max(ordem) + 1, 0) from objetivos where mes = ?1 and not excluido";
                o.ordem = c.query_row(sql, [o.mes], |r| r.get(0))?;
            }
            gravar_objetivo(c, &o)?;
            if let (None, Some(vizinho)) = (&antes, depois_de) {
                let mut mes = do_mes(c, o.mes)?;
                mes.retain(|x| x.id != o.id);
                if let Some(i) = mes.iter().position(|x| x.id == vizinho) {
                    mes.insert(i + 1, o.clone());
                    o.ordem = i as i32 + 1;
                    renumerar(c, mes)?;
                }
            }
            for l in lista {
                gravar_lembrete(
                    c,
                    &Lembrete {
                        objetivo_id: o.id,
                        ..l.clone()
                    },
                )?;
            }
            for l in lembretes(c, "where objetivo_id = ?1 and not excluido", [o.id.to_string()])? {
                if !lista.iter().any(|x| x.id == l.id) {
                    gravar_lembrete(c, &Lembrete { excluido: true, ..l })?;
                }
            }
            Ok(o)
        })
    }

    pub fn mudar_status(&self, o: &Objetivo, status: StatusObjetivo) -> Result<()> {
        self.mudar(|c| gravar_objetivo(c, &Objetivo { status, ..o.clone() }))
    }

    pub fn excluir(&self, id: Uuid) -> Result<()> {
        self.mudar(|c| {
            for o in objetivos(c, "where id = ?1", [id.to_string()])? {
                gravar_objetivo(c, &Objetivo { excluido: true, ..o })?;
            }
            for l in lembretes(c, "where objetivo_id = ?1 and not excluido", [id.to_string()])? {
                gravar_lembrete(c, &Lembrete { excluido: true, ..l })?;
            }
            Ok(())
        })
    }

    /// Troca o objetivo de lugar com o vizinho: -1 sobe, 1 desce.
    pub fn mover(&self, o: &Objetivo, passo: isize) -> Result<()> {
        self.mudar(|c| {
            let mut mes = do_mes(c, o.mes)?;
            let de = mes.iter().position(|x| x.id == o.id);
            let para = de
                .and_then(|d| d.checked_add_signed(passo))
                .filter(|p| *p < mes.len());
            if let (Some(de), Some(para)) = (de, para) {
                mes.swap(de, para);
                renumerar(c, mes)?;
            }
            Ok(())
        })
    }

    // ---------- sincronização ----------

    pub fn tem_pendentes(&self) -> Result<bool> {
        self.usar(|c| {
            c.query_row(
                "select exists(select 1 from objetivos where pendente > 0) or exists(select 1 from lembretes where pendente > 0)
                     or exists(select 1 from dias where pendente > 0)",
                [],
                |r| r.get(0),
            )
        })
    }

    pub fn ler_pendentes(&self) -> Result<Envio> {
        self.usar(|c| {
            let fila = format!("where pendente > 0 order by pendente limit {MAX_ITENS}");
            let objetivos = objetivos(c, &fila, [])?;
            // um lembrete só pode ir depois do objetivo dele: com muitos objetivos, espera a próxima volta
            let lembretes = if objetivos.len() == MAX_ITENS {
                vec![]
            } else {
                lembretes(c, &fila, [])?
            };
            let dias = dias(
                c,
                &format!("where pendente > 0 and not somar order by pendente limit {MAX_ITENS}"),
                [],
            )?;
            let versao = |tabela: &str, coluna: &str, chave: String| {
                c.query_row(
                    &format!("select pendente from {tabela} where {coluna} = ?1"),
                    [chave],
                    |r| r.get::<_, i64>(0),
                )
            };
            let mut versoes = HashMap::new();
            for o in &objetivos {
                versoes.insert(o.id, versao("objetivos", "id", o.id.to_string())?);
            }
            for l in &lembretes {
                versoes.insert(l.id, versao("lembretes", "id", l.id.to_string())?);
            }
            let mut versoes_dias = HashMap::new();
            for d in &dias {
                versoes_dias.insert(d.data, versao("dias", "data", d.data.to_string())?);
            }
            let desde = ajuste(c, "revisao")?.and_then(|v| v.parse().ok()).unwrap_or(0);
            Ok(Envio {
                pedido: PedidoSincronizacao {
                    desde,
                    objetivos,
                    lembretes,
                    dias,
                },
                versoes,
                versoes_dias,
            })
        })
    }

    pub fn aplicar(&self, r: RespostaSincronizacao, enviado: &Envio) -> Result<()> {
        let mudou = !(r.objetivos.is_empty() && r.lembretes.is_empty() && r.dias.is_empty());
        self.usar(|c| {
            for tabela in ["objetivos", "lembretes"] {
                let mut sql = c.prepare(&format!(
                    "update {tabela} set pendente = 0 where id = ?1 and pendente = ?2"
                ))?;
                for (id, versao) in &enviado.versoes {
                    sql.execute(params![id.to_string(), versao])?;
                }
            }
            for (data, versao) in &enviado.versoes_dias {
                c.execute(
                    "update dias set pendente = 0 where data = ?1 and pendente = ?2",
                    params![data.to_string(), versao],
                )?;
            }
            // o que a pessoa mudou enquanto isso ainda vai ser enviado, então não é substituído
            for o in &r.objetivos {
                if !pendente(c, "objetivos", o.id)? {
                    por_objetivo(c, o, 0)?;
                }
            }
            for l in &r.lembretes {
                if !pendente(c, "lembretes", l.id)? {
                    por_lembrete(c, l, 0)?;
                }
            }
            for d in &r.dias {
                receber(c, d)?;
            }
            // recebeu tudo: o que não tinha par na conta já pode ir
            if !r.tem_mais {
                c.execute("update dias set somar = 0 where somar", [])?;
            }
            ajustar(c, "revisao", &r.revisao.to_string())
        })?;
        if mudou {
            (self.ao_mudar)(false);
        }
        Ok(())
    }

    /// Liga os dados a uma conta. De volta à mesma conta, continua de onde parou; em outra, os
    /// objetivos e o diário deste computador são somados aos dela.
    pub fn entrar_na_conta(&self, email: &str, conta_criada: bool) -> Result<()> {
        self.usar(|c| {
            let mesma = !conta_criada && ajuste(c, "email")?.as_deref() == Some(email);
            ajustar(c, "email", email)?;
            if mesma { Ok(()) } else { recomecar(c) }
        })
    }

    /// A API não conhece a revisão daqui: reenvia tudo e recebe tudo.
    pub fn recomecar_do_zero(&self) -> Result<()> {
        self.usar(recomecar)
    }
}

fn recomecar(c: &Connection) -> Result<()> {
    c.execute_batch(
        "delete from lembretes where excluido; delete from objetivos where excluido;
         delete from lembretes where objetivo_id not in (select id from objetivos);
         delete from dias where texto = '';",
    )?;
    ajustar(c, "revisao", "0")?;
    c.execute("update objetivos set pendente = ?1", [proxima_versao(c)?])?;
    c.execute("update lembretes set pendente = ?1", [proxima_versao(c)?])?;
    c.execute("update dias set somar = 1, pendente = ?1", [proxima_versao(c)?])?;
    Ok(())
}

// ---------- SQL ----------

fn ajuste(c: &Connection, chave: &str) -> Result<Option<String>> {
    c.query_row("select valor from ajustes where chave = ?1", [chave], |r| {
        r.get(0)
    })
    .optional()
}

fn ajustar(c: &Connection, chave: &str, valor: &str) -> Result<()> {
    c.execute(
        "insert into ajustes values (?1, ?2) on conflict do update set valor = excluded.valor",
        [chave, valor],
    )?;
    Ok(())
}

fn proxima_versao(c: &Connection) -> Result<i64> {
    let v = ajuste(c, "versao")?
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0)
        + 1;
    ajustar(c, "versao", &v.to_string())?;
    Ok(v)
}

fn pendente(c: &Connection, tabela: &str, id: Uuid) -> Result<bool> {
    c.query_row(
        &format!("select exists(select 1 from {tabela} where id = ?1 and pendente > 0)"),
        [id.to_string()],
        |r| r.get(0),
    )
}

fn do_mes(c: &Connection, mes: i32) -> Result<Vec<Objetivo>> {
    objetivos(c, "where mes = ?1 and not excluido order by ordem, id", [mes])
}

fn renumerar(c: &Connection, mes: Vec<Objetivo>) -> Result<()> {
    for (i, o) in mes.into_iter().enumerate() {
        gravar_objetivo(c, &Objetivo { ordem: i as i32, ..o })?;
    }
    Ok(())
}

/// Mudança da pessoa; um item que ficou igual não é reenviado.
fn gravar_objetivo(c: &Connection, o: &Objetivo) -> Result<()> {
    if objetivos(c, "where id = ?1", [o.id.to_string()])?.first() == Some(o) {
        return Ok(());
    }
    por_objetivo(c, o, proxima_versao(c)?)
}

fn gravar_lembrete(c: &Connection, l: &Lembrete) -> Result<()> {
    if lembretes(c, "where id = ?1", [l.id.to_string()])?.first() == Some(l) {
        return Ok(());
    }
    por_lembrete(c, l, proxima_versao(c)?)
}

fn por_objetivo(c: &Connection, o: &Objetivo, pendente: i64) -> Result<()> {
    c.execute(
        "insert or replace into objetivos values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            o.id.to_string(),
            o.titulo,
            o.descricao,
            o.mes,
            o.status.as_str(),
            o.ordem,
            o.excluido,
            pendente
        ],
    )?;
    Ok(())
}

fn por_lembrete(c: &Connection, l: &Lembrete, pendente: i64) -> Result<()> {
    let quando = l.data_hora.format(DATA_HORA).to_string();
    c.execute(
        "insert or replace into lembretes values (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            l.id.to_string(),
            l.objetivo_id.to_string(),
            quando,
            l.repeticao.as_str(),
            l.ativo,
            l.excluido,
            pendente
        ],
    )?;
    Ok(())
}

fn receber(c: &Connection, d: &Dia) -> Result<()> {
    let data = d.data.to_string();
    let sql = "select texto, somar, pendente from dias where data = ?1";
    let daqui: Option<(String, bool, i64)> = c
        .query_row(sql, [&data], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    match daqui {
        Some((texto, true, _)) => {
            let junto = somar(&d.texto, &texto);
            let versao = if junto == d.texto { 0 } else { proxima_versao(c)? };
            c.execute(
                "update dias set texto = ?2, somar = 0, pendente = ?3 where data = ?1",
                params![data, junto, versao],
            )?;
        }
        Some((_, _, 1..)) => {}
        _ => {
            c.execute(
                "insert or replace into dias values (?1, ?2, 0, 0)",
                [&data, &d.texto],
            )?;
        }
    }
    Ok(())
}

/// O texto da conta e, abaixo, as linhas daqui que ele ainda não tem.
fn somar(da_conta: &str, daqui: &str) -> String {
    let mut linhas: Vec<&str> = if da_conta.is_empty() {
        vec![]
    } else {
        da_conta.split('\n').collect()
    };
    let da_conta = linhas.clone();
    linhas.extend(daqui.split('\n').filter(|l| !da_conta.contains(l)));
    linhas.join("\n").chars().take(MAX_TEXTO_DIA).collect()
}

fn objetivos(c: &Connection, filtro: &str, valores: impl Params) -> Result<Vec<Objetivo>> {
    let mut sql = c.prepare(&format!(
        "select id, titulo, descricao, mes, status, ordem, excluido from objetivos {filtro}"
    ))?;
    sql.query_map(valores, |r| {
        Ok(Objetivo {
            id: ler(r, 0)?,
            titulo: r.get(1)?,
            descricao: r.get(2)?,
            mes: r.get(3)?,
            status: ler(r, 4)?,
            ordem: r.get(5)?,
            excluido: r.get(6)?,
            revisao: None,
        })
    })?
    .collect()
}

fn lembretes(c: &Connection, filtro: &str, valores: impl Params) -> Result<Vec<Lembrete>> {
    let mut sql = c.prepare(&format!(
        "select id, objetivo_id, data_hora, repeticao, ativo, excluido from lembretes {filtro}"
    ))?;
    sql.query_map(valores, |r| {
        let quando: String = r.get(2)?;
        Ok(Lembrete {
            id: ler(r, 0)?,
            objetivo_id: ler(r, 1)?,
            data_hora: NaiveDateTime::parse_from_str(&quando, DATA_HORA).map_err(|e| invalido(2, e))?,
            repeticao: ler(r, 3)?,
            ativo: r.get(4)?,
            excluido: r.get(5)?,
            revisao: None,
        })
    })?
    .collect()
}

fn dias(c: &Connection, filtro: &str, valores: impl Params) -> Result<Vec<Dia>> {
    let mut sql = c.prepare(&format!("select data, texto from dias {filtro}"))?;
    sql.query_map(valores, |r| {
        Ok(Dia {
            data: ler(r, 0)?,
            texto: r.get(1)?,
            revisao: None,
        })
    })?
    .collect()
}

fn ler<T: std::str::FromStr<Err: Into<Box<dyn std::error::Error + Send + Sync>>>>(
    r: &Row<'_>,
    i: usize,
) -> Result<T> {
    r.get::<_, String>(i)?.parse().map_err(|e| invalido(i, e))
}

fn invalido(i: usize, e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(i, Type::Text, e.into())
}
