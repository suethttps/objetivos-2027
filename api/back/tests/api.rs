//! Testes das rotas contra um Postgres real. O `sqlx::test` cria um banco para cada teste.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{HeaderMap, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use objetivos_api::{
    correio::{Correio, Envio},
    rotas::{Estado, rotas},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Default)]
struct Caixa(Mutex<Vec<(String, String)>>);

impl Correio for Caixa {
    fn enviar_codigo<'a>(&'a self, email: &'a str, codigo: &'a str) -> Envio<'a> {
        Box::pin(async move {
            if email.starts_with("falha") {
                anyhow::bail!("servidor de e-mail fora do ar");
            }
            self.0.lock().unwrap().push((email.into(), codigo.into()));
            Ok(())
        })
    }
}

#[derive(Clone)]
struct App {
    rotas: Router,
    caixa: Arc<Caixa>,
}

struct Resposta {
    status: StatusCode,
    cabecalhos: HeaderMap,
    corpo: Value,
}

impl App {
    fn novo(banco: PgPool, proxy_confiavel: bool) -> Self {
        let caixa = Arc::new(Caixa::default());
        let estado = Estado {
            banco,
            correio: caixa.clone(),
            segredo: "segredo-de-teste".into(),
            proxy_confiavel,
        };
        Self {
            rotas: rotas(estado),
            caixa,
        }
    }

    async fn pedir(&self, metodo: Method, rota: &str, token: Option<&str>, corpo: Value) -> Resposta {
        self.pedir_de("192.0.2.1", metodo, rota, token, corpo).await
    }

    async fn pedir_de(
        &self,
        ip: &str,
        metodo: Method,
        rota: &str,
        token: Option<&str>,
        corpo: Value,
    ) -> Resposta {
        let mut r = Request::builder()
            .method(metodo)
            .uri(rota)
            .header("content-type", "application/json")
            .header("x-forwarded-for", format!("203.0.113.9, {ip}"))
            .extension(ConnectInfo(SocketAddr::from(([10, 0, 0, 1], 1234))));
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        let r = self
            .rotas
            .clone()
            .oneshot(r.body(Body::from(corpo.to_string())).unwrap())
            .await
            .unwrap();
        let (status, cabecalhos) = (r.status(), r.headers().clone());
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        let corpo = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        Resposta {
            status,
            cabecalhos,
            corpo,
        }
    }

    async fn pedir_codigo(&self, email: &str) -> Resposta {
        self.pedir(Method::POST, "/api/auth/codigo", None, json!({ "email": email }))
            .await
    }

    fn ultimo_codigo(&self) -> String {
        self.caixa.0.lock().unwrap().last().unwrap().1.clone()
    }

    async fn usar_codigo(&self, email: &str, codigo: &str) -> Resposta {
        let corpo = json!({ "email": email, "codigo": codigo,
                            "aparelho": { "nome": "Celular", "plataforma": "android" } });
        self.pedir(Method::POST, "/api/auth/sessao", None, corpo).await
    }

    async fn entrar(&self, email: &str) -> String {
        assert_eq!(self.pedir_codigo(email).await.status, 202);
        let r = self.usar_codigo(email, &self.ultimo_codigo()).await;
        assert_eq!(r.status, 200, "{}", r.corpo);
        r.corpo["token"].as_str().unwrap().into()
    }

    async fn sincronizar(&self, token: &str, desde: i64, objetivos: Value, lembretes: Value) -> Resposta {
        let corpo = json!({ "desde": desde, "objetivos": objetivos, "lembretes": lembretes, "dias": [] });
        self.pedir(Method::POST, "/api/sincronizacao", Some(token), corpo)
            .await
    }
}

fn outro_codigo(certo: &str) -> &'static str {
    if certo == "000000" { "111111" } else { "000000" }
}

fn objetivo(id: Uuid, titulo: &str) -> Value {
    json!({ "id": id, "titulo": titulo, "descricao": "", "mes": 3, "status": "pendente",
            "ordem": 0, "excluido": false })
}

fn lembrete(id: Uuid, objetivo: Uuid) -> Value {
    json!({ "id": id, "objetivo_id": objetivo, "data_hora": "2027-03-10T09:00",
            "repeticao": "semanal", "ativo": true, "excluido": false })
}

fn com(mut item: Value, campo: &str, valor: Value) -> Value {
    item[campo] = valor;
    item
}

// ---------- geral ----------

#[sqlx::test]
async fn saude_e_rota_desconhecida(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    let r = app.pedir(Method::GET, "/api/health", None, Value::Null).await;
    assert_eq!((r.status, r.corpo), (StatusCode::OK, json!({ "status": "ok" })));
    let r = app.pedir(Method::GET, "/api/nada", None, Value::Null).await;
    assert_eq!(
        (r.status.as_u16(), &r.corpo["codigo"]),
        (404, &json!("nao_encontrado"))
    );
    banco.close().await;
    assert_eq!(
        app.pedir(Method::GET, "/api/health", None, Value::Null)
            .await
            .status,
        503
    );
}

#[sqlx::test]
async fn rotas_da_conta_exigem_sessao(banco: PgPool) {
    let app = App::novo(banco, false);
    for (m, rota) in [
        (Method::DELETE, "/api/auth/sessao"),
        (Method::GET, "/api/conta"),
        (Method::DELETE, "/api/conta"),
        (Method::GET, "/api/conta/aparelhos"),
        (
            Method::DELETE,
            "/api/conta/aparelhos/0198f3a0-0000-7000-8000-000000000001",
        ),
        (Method::POST, "/api/sincronizacao"),
    ] {
        for token in [None, Some("inventado")] {
            let r = app.pedir(m.clone(), rota, token, json!({})).await;
            assert_eq!(
                (r.status.as_u16(), &r.corpo["codigo"]),
                (401, &json!("sem_sessao")),
                "{m} {rota}"
            );
        }
    }
}

// ---------- login ----------

#[sqlx::test]
async fn entra_com_o_codigo_e_cria_a_conta_uma_vez(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    assert_eq!(app.pedir_codigo(" Pessoa@Example.com ").await.status, 202);
    let codigo = app.ultimo_codigo();
    let r = app.usar_codigo("pessoa@example.com", &codigo).await;
    assert_eq!((r.status.as_u16(), &r.corpo["conta_criada"]), (200, &json!(true)));
    // serve uma vez
    assert_eq!(app.usar_codigo("pessoa@example.com", &codigo).await.status, 401);

    app.pedir_codigo("pessoa@example.com").await;
    let r = app.usar_codigo("pessoa@example.com", &app.ultimo_codigo()).await;
    assert_eq!(r.corpo["conta_criada"], false);

    // o banco não guarda o token
    let token = r.corpo["token"].as_str().unwrap();
    let hashes: Vec<Vec<u8>> = sqlx::query_scalar("select token_hash from sessoes")
        .fetch_all(&banco)
        .await
        .unwrap();
    assert!(hashes.len() == 2 && hashes.iter().all(|h| h != token.as_bytes()));
}

#[sqlx::test]
async fn cinco_erros_invalidam_o_codigo(banco: PgPool) {
    let app = App::novo(banco, false);
    app.pedir_codigo("a@example.com").await;
    let certo = app.ultimo_codigo();
    // simultâneas: todas precisam contar
    let erros: Vec<_> = (0..5)
        .map(|_| {
            let (app, errado) = (app.clone(), outro_codigo(&certo));
            tokio::spawn(async move { app.usar_codigo("a@example.com", errado).await.status })
        })
        .collect();
    for e in erros {
        assert_eq!(e.await.unwrap(), 401);
    }
    assert_eq!(app.usar_codigo("a@example.com", &certo).await.status, 401);
    // um código novo volta a funcionar
    app.entrar("a@example.com").await;
}

#[sqlx::test]
async fn codigo_antigo_vencido_ou_de_outro_email_nao_entra(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    app.pedir_codigo("a@example.com").await;
    let antigo = app.ultimo_codigo();
    while app.ultimo_codigo() == antigo {
        app.pedir_codigo("a@example.com").await;
    }
    assert_eq!(app.usar_codigo("a@example.com", &antigo).await.status, 401);
    assert_eq!(
        app.usar_codigo("b@example.com", &app.ultimo_codigo())
            .await
            .status,
        401
    );
    sqlx::query("update codigos set expira_em = now() - interval '1 second'")
        .execute(&banco)
        .await
        .unwrap();
    assert_eq!(
        app.usar_codigo("a@example.com", &app.ultimo_codigo())
            .await
            .status,
        401
    );
}

#[sqlx::test]
async fn limita_pedidos_por_email_mesmo_simultaneos(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    let pedidos: Vec<_> = (0..8)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move { app.pedir_codigo("a@example.com").await })
        })
        .collect();
    let mut aceitos = 0;
    for p in pedidos {
        let r = p.await.unwrap();
        if r.status == 202 {
            aceitos += 1;
        } else {
            assert_eq!(r.status, 429);
            let espera: i64 = r.cabecalhos["retry-after"].to_str().unwrap().parse().unwrap();
            assert!((3500..=3600).contains(&espera), "{espera}");
        }
    }
    assert_eq!(aceitos, 5);
    assert_eq!(app.pedir_codigo("b@example.com").await.status, 202);
    sqlx::query("update pedidos_codigo set criado_em = now() - interval '61 minutes'")
        .execute(&banco)
        .await
        .unwrap();
    assert_eq!(app.pedir_codigo("a@example.com").await.status, 202);
}

#[sqlx::test]
async fn limita_pedidos_por_origem(banco: PgPool) {
    for (proxy, outro_ip) in [(true, 202), (false, 429)] {
        sqlx::query("delete from pedidos_codigo")
            .execute(&banco)
            .await
            .unwrap();
        let app = App::novo(banco.clone(), proxy);
        let pedir = async |ip: &str, n: i32| {
            let corpo = json!({ "email": format!("p{n}@example.com") });
            app.pedir_de(ip, Method::POST, "/api/auth/codigo", None, corpo)
                .await
                .status
                .as_u16()
        };
        for n in 0..30 {
            assert_eq!(pedir("192.0.2.1", n).await, 202);
        }
        assert_eq!(pedir("192.0.2.1", 30).await, 429);
        // sem proxy confiável o cabeçalho é ignorado: não dá para fugir do limite com ele
        assert_eq!(pedir("192.0.2.2", 31).await, outro_ip);
    }
}

#[sqlx::test]
async fn recusa_dados_invalidos_e_avisa_falha_no_envio(banco: PgPool) {
    let app = App::novo(banco, false);
    assert_eq!(app.pedir_codigo("sem-arroba").await.status, 422);
    assert_eq!(app.pedir_codigo("falha@example.com").await.status, 503);
    assert_eq!(app.usar_codigo("a@example.com", "12345").await.status, 422);
    let r = app.pedir(Method::POST, "/api/auth/codigo", None, json!({})).await;
    assert_eq!(
        (r.status.as_u16(), &r.corpo["codigo"]),
        (422, &json!("dados_invalidos"))
    );
}

// ---------- conta ----------

#[sqlx::test]
async fn aparelhos_sair_e_desconectar(banco: PgPool) {
    let app = App::novo(banco, false);
    let (a, b) = (
        app.entrar("a@example.com").await,
        app.entrar("a@example.com").await,
    );
    let intruso = app.entrar("b@example.com").await;

    let conta = app.pedir(Method::GET, "/api/conta", Some(&a), Value::Null).await;
    assert_eq!(conta.corpo["email"], "a@example.com");
    let r = app
        .pedir(Method::GET, "/api/conta/aparelhos", Some(&a), Value::Null)
        .await;
    let lista = r.corpo["aparelhos"].as_array().unwrap();
    assert_eq!(lista.len(), 2);
    let do_b = lista.iter().find(|x| x["atual"] == false).unwrap()["id"]
        .as_str()
        .unwrap();
    let rota = format!("/api/conta/aparelhos/{do_b}");

    assert_eq!(
        app.pedir(Method::DELETE, &rota, Some(&intruso), Value::Null)
            .await
            .status,
        404
    );
    assert_eq!(
        app.pedir(Method::GET, "/api/conta", Some(&b), Value::Null)
            .await
            .status,
        200
    );
    assert_eq!(
        app.pedir(Method::DELETE, &rota, Some(&a), Value::Null)
            .await
            .status,
        204
    );
    assert_eq!(
        app.pedir(Method::GET, "/api/conta", Some(&b), Value::Null)
            .await
            .status,
        401
    );
    assert_eq!(
        app.pedir(Method::DELETE, "/api/conta/aparelhos/x", Some(&a), Value::Null)
            .await
            .status,
        404
    );

    assert_eq!(
        app.pedir(Method::DELETE, "/api/auth/sessao", Some(&a), Value::Null)
            .await
            .status,
        204
    );
    assert_eq!(
        app.pedir(Method::GET, "/api/conta", Some(&a), Value::Null)
            .await
            .status,
        401
    );
}

#[sqlx::test]
async fn o_centesimo_primeiro_aparelho_tira_o_mais_antigo(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    let antigo = app.entrar("a@example.com").await;
    sqlx::query(
        "insert into sessoes (id, conta_id, token_hash, nome, plataforma, usada_em)
         select gen_random_uuid(), conta_id, int4send(n), 'PC', 'linux', now() + interval '1 second'
         from sessoes, generate_series(1, 99) n",
    )
    .execute(&banco)
    .await
    .unwrap();
    let novo = app.entrar("a@example.com").await;
    assert_eq!(
        app.pedir(Method::GET, "/api/conta", Some(&antigo), Value::Null)
            .await
            .status,
        401
    );
    let r = app
        .pedir(Method::GET, "/api/conta/aparelhos", Some(&novo), Value::Null)
        .await;
    assert_eq!(r.corpo["aparelhos"].as_array().unwrap().len(), 100);
}

#[sqlx::test]
async fn excluir_a_conta_apaga_so_os_dados_dela(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    let (a, b) = (
        app.entrar("a@example.com").await,
        app.entrar("b@example.com").await,
    );
    let (o, l) = (Uuid::now_v7(), Uuid::now_v7());
    for t in [&a, &b] {
        // o mesmo id em contas diferentes não se mistura
        let r = app
            .sincronizar(t, 0, json!([objetivo(o, "x")]), json!([lembrete(l, o)]))
            .await;
        assert_eq!((r.status.as_u16(), &r.corpo["revisao"]), (200, &json!(2)));
    }
    assert_eq!(
        app.pedir(Method::DELETE, "/api/conta", Some(&a), Value::Null)
            .await
            .status,
        204
    );
    assert_eq!(
        app.pedir(Method::GET, "/api/conta", Some(&a), Value::Null)
            .await
            .status,
        401
    );
    for tabela in ["contas", "sessoes", "objetivos", "lembretes"] {
        let sql = sqlx::AssertSqlSafe(format!("select count(*) from {tabela}"));
        let n: i64 = sqlx::query_scalar(sql).fetch_one(&banco).await.unwrap();
        assert_eq!(n, 1, "{tabela}");
    }
}

// ---------- sincronização ----------

#[sqlx::test]
async fn dois_aparelhos_trocam_mudancas(banco: PgPool) {
    let app = App::novo(banco, false);
    let (celular, pc) = (
        app.entrar("a@example.com").await,
        app.entrar("a@example.com").await,
    );
    let (o1, o2, l) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());

    let enviado = json!([objetivo(o1, "Ler")]);
    let r = app
        .sincronizar(&celular, 0, enviado.clone(), json!([lembrete(l, o1)]))
        .await;
    assert_eq!(
        r.corpo["objetivos"][0],
        com(objetivo(o1, "Ler"), "revisao", json!(1))
    );
    assert_eq!(r.corpo["lembretes"][0], com(lembrete(l, o1), "revisao", json!(2)));

    // o PC envia o dele e recebe os do celular na mesma chamada
    let r = app
        .sincronizar(&pc, 0, json!([objetivo(o2, "Correr")]), json!([]))
        .await;
    assert_eq!(
        (&r.corpo["revisao"], &r.corpo["tem_mais"]),
        (&json!(3), &json!(false))
    );
    assert_eq!(r.corpo["objetivos"].as_array().unwrap().len(), 2);

    // reenviar igual (resposta perdida) não cria revisão
    let r = app
        .sincronizar(&celular, 3, enviado, json!([lembrete(l, o1)]))
        .await;
    assert_eq!(
        r.corpo,
        json!({ "revisao": 3, "tem_mais": false, "objetivos": [], "lembretes": [], "dias": [] })
    );

    // vale a última alteração que chegou
    app.sincronizar(&celular, 3, json!([objetivo(o1, "Ler 2")]), json!([]))
        .await;
    app.sincronizar(&pc, 3, json!([objetivo(o1, "Ler 3")]), json!([]))
        .await;
    let r = app.sincronizar(&celular, 4, json!([]), json!([])).await;
    assert_eq!(
        (&r.corpo["revisao"], &r.corpo["objetivos"][0]["titulo"]),
        (&json!(5), &json!("Ler 3"))
    );
}

#[sqlx::test]
async fn excluir_objetivo_leva_os_lembretes(banco: PgPool) {
    let app = App::novo(banco, false);
    let (celular, pc) = (
        app.entrar("a@example.com").await,
        app.entrar("a@example.com").await,
    );
    let (o, l1, l2, tarde) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    app.sincronizar(
        &celular,
        0,
        json!([objetivo(o, "x")]),
        json!([lembrete(l1, o), lembrete(l2, o)]),
    )
    .await;

    let apagado = com(objetivo(o, "x"), "excluido", json!(true));
    let r = app.sincronizar(&celular, 3, json!([apagado]), json!([])).await;
    assert_eq!(r.corpo["revisao"], 6);
    let revisoes: Vec<_> = r.corpo["lembretes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (&l["revisao"], &l["excluido"]))
        .collect();
    assert_eq!(revisoes, [(&json!(5), &json!(true)), (&json!(6), &json!(true))]);

    // o PC, sem saber, cria um lembrete: volta excluído, mesmo se ele insistir
    for (desde, revisao) in [(3, 7), (7, 8)] {
        let r = app
            .sincronizar(&pc, desde, json!([]), json!([lembrete(tarde, o)]))
            .await;
        assert_eq!(r.corpo["revisao"], revisao);
        let ultimo = r.corpo["lembretes"].as_array().unwrap().last().unwrap();
        assert_eq!(
            (&ultimo["id"], &ultimo["excluido"]),
            (&json!(tarde), &json!(true))
        );
    }
}

#[sqlx::test]
async fn item_invalido_descarta_o_envio_inteiro(banco: PgPool) {
    let app = App::novo(banco, false);
    let t = app.entrar("a@example.com").await;
    let (bom, l) = (Uuid::now_v7(), Uuid::now_v7());
    for (o, lemb) in [
        (
            json!([
                objetivo(bom, "x"),
                com(objetivo(Uuid::now_v7(), "y"), "mes", json!(13))
            ]),
            json!([]),
        ),
        (
            json!([
                objetivo(bom, "x"),
                com(objetivo(Uuid::now_v7(), "y"), "status", json!("?"))
            ]),
            json!([]),
        ),
        (json!([objetivo(bom, "x")]), json!([lembrete(l, Uuid::now_v7())])),
        (
            json!([objetivo(bom, "x")]),
            json!([com(lembrete(l, bom), "data_hora", json!("10/03/2027"))]),
        ),
        (
            json!(
                (0..501)
                    .map(|_| objetivo(Uuid::now_v7(), "x"))
                    .collect::<Vec<_>>()
            ),
            json!([]),
        ),
    ] {
        let r = app.sincronizar(&t, 0, o, lemb).await;
        assert_eq!(
            (r.status.as_u16(), &r.corpo["codigo"]),
            (422, &json!("dados_invalidos"))
        );
    }
    let r = app.sincronizar(&t, 0, json!([]), json!([])).await;
    assert_eq!(
        (&r.corpo["revisao"], &r.corpo["objetivos"]),
        (&json!(0), &json!([]))
    );
    let r = app.sincronizar(&t, 9, json!([]), json!([])).await;
    assert_eq!(
        (r.status.as_u16(), &r.corpo["codigo"]),
        (422, &json!("revisao_desconhecida"))
    );
}

#[sqlx::test]
async fn entrega_em_paginas_sem_repetir_nem_pular(banco: PgPool) {
    let app = App::novo(banco, false);
    let t = app.entrar("a@example.com").await;
    let ids: Vec<Uuid> = (0..500).map(|_| Uuid::now_v7()).collect();
    // descrições cheias: o maior envio permitido precisa caber
    let grande = "é".repeat(5000);
    let objetivos: Vec<_> = ids
        .iter()
        .map(|id| com(objetivo(*id, "x"), "descricao", json!(grande)))
        .collect();
    let lembretes: Vec<_> = ids.iter().map(|id| lembrete(Uuid::now_v7(), *id)).collect();
    let r = app.sincronizar(&t, 0, json!(objetivos), json!(lembretes)).await;
    assert_eq!((r.status.as_u16(), &r.corpo["tem_mais"]), (200, &json!(true)));

    let (mut desde, mut vistas) = (0, vec![]);
    loop {
        let r = app.sincronizar(&t, desde, json!([]), json!([])).await.corpo;
        for lista in ["objetivos", "lembretes"] {
            vistas.extend(
                r[lista]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|i| i["revisao"].as_i64().unwrap()),
            );
        }
        desde = r["revisao"].as_i64().unwrap();
        if r["tem_mais"] == false {
            break;
        }
    }
    assert_eq!(vistas, (1..=1000).collect::<Vec<i64>>());
}

#[sqlx::test]
async fn envios_simultaneos_nao_repetem_revisao(banco: PgPool) {
    let app = App::novo(banco, false);
    let t = app.entrar("a@example.com").await;
    let envios: Vec<_> = (0..10)
        .map(|_| {
            let (app, t) = (app.clone(), t.clone());
            tokio::spawn(async move {
                app.sincronizar(&t, 0, json!([objetivo(Uuid::now_v7(), "x")]), json!([]))
                    .await
                    .status
            })
        })
        .collect();
    for e in envios {
        assert_eq!(e.await.unwrap(), 200);
    }
    let r = app.sincronizar(&t, 0, json!([]), json!([])).await.corpo;
    let revisoes: Vec<_> = r["objetivos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["revisao"].as_i64().unwrap())
        .collect();
    assert_eq!(revisoes, (1..=10).collect::<Vec<i64>>());
}

#[sqlx::test]
async fn o_diario_guarda_um_texto_por_dia(banco: PgPool) {
    let app = App::novo(banco.clone(), false);
    let (a, intruso) = (
        app.entrar("a@example.com").await,
        app.entrar("b@example.com").await,
    );
    let enviar = async |token: &str, desde: i64, dias: Value| {
        let corpo = json!({ "desde": desde, "objetivos": [], "lembretes": [], "dias": dias });
        app.pedir(Method::POST, "/api/sincronizacao", Some(token), corpo)
            .await
    };
    let dia = |data: &str, texto: &str| json!({ "data": data, "texto": texto });

    let r = enviar(
        &a,
        0,
        json!([dia("2027-01-01", "corri"), dia("2027-01-02", "li")]),
    )
    .await;
    assert_eq!((r.status.as_u16(), &r.corpo["revisao"]), (200, &json!(2)));
    assert_eq!(
        r.corpo["dias"][0],
        json!({ "data": "2027-01-01", "texto": "corri", "revisao": 1 })
    );
    // igual não gasta revisão; outro texto substitui; vazio apaga o que estava escrito
    let r = enviar(&a, 2, json!([dia("2027-01-01", "corri"), dia("2027-01-02", "")])).await;
    assert_eq!(
        (&r.corpo["revisao"], &r.corpo["dias"]),
        (
            &json!(3),
            &json!([{ "data": "2027-01-02", "texto": "", "revisao": 3 }])
        )
    );
    assert_eq!(enviar(&intruso, 0, json!([])).await.corpo["dias"], json!([]));

    // um dia inválido recusa o envio todo
    for ruim in [
        dia("2026-12-31", ""),
        dia("2027-02-30", ""),
        dia("2027-01-03", &"a".repeat(20_001)),
    ] {
        let r = enviar(&a, 3, json!([dia("2027-01-04", "x"), ruim])).await;
        assert_eq!(r.status, 422);
    }
    assert_eq!(enviar(&a, 0, json!([])).await.corpo["revisao"], 3);

    // as páginas contam os três tipos juntos
    let objetivos: Vec<Value> = (0..499)
        .map(|n| objetivo(Uuid::now_v7(), &n.to_string()))
        .collect();
    app.sincronizar(&a, 3, json!(objetivos), json!([])).await;
    let r = enviar(&a, 0, json!([])).await;
    let total = r.corpo["dias"].as_array().unwrap().len() + r.corpo["objetivos"].as_array().unwrap().len();
    assert_eq!((total, &r.corpo["tem_mais"]), (500, &json!(true)));

    app.pedir(Method::DELETE, "/api/conta", Some(&a), Value::Null)
        .await;
    let sobrou: i64 = sqlx::query_scalar("select count(*) from dias")
        .fetch_one(&banco)
        .await
        .unwrap();
    assert_eq!(sobrou, 0);
}
