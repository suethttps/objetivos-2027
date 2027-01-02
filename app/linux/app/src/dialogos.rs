//! As janelas do objetivo (lembretes, mês e situação) e da conta.

use crate::{
    avisos,
    caderno::{Edicao, Msg},
    folhas,
    linha::rotulo,
    pecas::nomear,
    textos,
};
use chrono::{Datelike, Days, NaiveDate, NaiveTime, Timelike};
use objetivos_core::{MAX_DESCRICAO, MAX_TITULO};
use objetivos_nucleo::{
    Lembrete, Objetivo, Repeticao,
    api::{Aparelho, Erro},
    sincronizador::Sincronizador,
};
use relm4::{
    Sender, adw,
    adw::prelude::*,
    gtk::{self, gio, glib},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};
use uuid::Uuid;

fn coluna(espaco: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, espaco)
}

/// O `pe` fica sempre à vista, mesmo quando o conteúdo rola.
fn janela(titulo: &str, largura: i32, conteudo: &gtk::Box, pe: Option<&gtk::Box>) -> adw::Dialog {
    for lado in [
        gtk::Box::set_margin_start,
        gtk::Box::set_margin_end,
        gtk::Box::set_margin_bottom,
    ] {
        lado(conteudo, 24);
    }
    conteudo.set_margin_top(6);
    let rolagem = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(conteudo)
        .build();
    let moldura = adw::ToolbarView::new();
    moldura.add_top_bar(&adw::HeaderBar::new());
    moldura.set_content(Some(&rolagem));
    if let Some(pe) = pe {
        for lado in [
            gtk::Box::set_margin_start,
            gtk::Box::set_margin_end,
            gtk::Box::set_margin_top,
            gtk::Box::set_margin_bottom,
        ] {
            lado(pe, 12);
        }
        moldura.add_bottom_bar(pe);
    }
    adw::Dialog::builder()
        .title(titulo)
        .content_width(largura)
        .child(&moldura)
        .build()
}

fn recado_de_erro() -> gtk::Label {
    let r = rotulo("", &["error"]);
    r.set_wrap(true);
    r.set_ellipsize(gtk::pango::EllipsizeMode::None);
    r
}

fn botao(texto: &str, classes: &[&str]) -> gtk::Button {
    gtk::Button::builder()
        .label(texto)
        .css_classes(classes.to_vec())
        .build()
}

// ---------- objetivo ----------

/// Um lembrete sendo editado.
struct EdicaoLembrete {
    id: Uuid,
    raiz: gtk::Box,
    ativo: gtk::Switch,
    data: Rc<Cell<NaiveDate>>,
    hora: gtk::Entry,
    repeticao: gtk::DropDown,
}

impl EdicaoLembrete {
    fn nova(l: &Lembrete) -> (Self, gtk::Button) {
        let raiz = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let ativo = gtk::Switch::builder()
            .active(l.ativo)
            .valign(gtk::Align::Center)
            .tooltip_text("Ligado")
            .build();
        nomear(&ativo, "Lembrete ligado");
        let data = Rc::new(Cell::new(l.data_hora.date()));
        let calendario = gtk::Calendar::new();
        if let Ok(d) = glib::DateTime::from_local(
            data.get().year(),
            data.get().month() as i32,
            data.get().day() as i32,
            12,
            0,
            0.0,
        ) {
            calendario.select_day(&d);
        }
        let escolher = gtk::MenuButton::builder()
            .label(data.get().format("%d/%m/%Y").to_string())
            .popover(&gtk::Popover::builder().child(&calendario).build())
            .build();
        nomear(&escolher, "Data do lembrete");
        let (d, e) = (data.clone(), escolher.clone());
        calendario.connect_day_selected(move |c| {
            let dia = c.date();
            if let Some(nova) =
                NaiveDate::from_ymd_opt(dia.year(), dia.month() as u32, dia.day_of_month() as u32)
            {
                d.set(nova);
                e.set_label(&nova.format("%d/%m/%Y").to_string());
            }
        });
        let hora = gtk::Entry::builder()
            .text(l.data_hora.format("%H:%M").to_string())
            .max_length(5)
            .width_chars(5)
            .max_width_chars(5)
            .tooltip_text("Hora, como 09:00")
            .activates_default(true)
            .build();
        nomear(&hora, "Hora do lembrete");
        let repeticao = gtk::DropDown::from_strings(&textos::REPETICOES.map(|r| r.1));
        repeticao.set_hexpand(true);
        repeticao.set_selected(
            textos::REPETICOES
                .iter()
                .position(|r| r.0 == l.repeticao)
                .unwrap_or(0) as u32,
        );
        nomear(&repeticao, "Repetição do lembrete");
        let remover = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .css_classes(["flat"])
            .tooltip_text("Remover lembrete")
            .build();
        nomear(&remover, "Remover lembrete");
        for w in [
            ativo.upcast_ref::<gtk::Widget>(),
            escolher.upcast_ref(),
            hora.upcast_ref(),
            repeticao.upcast_ref(),
            remover.upcast_ref(),
        ] {
            raiz.append(w);
        }
        (
            Self {
                id: l.id,
                raiz,
                ativo,
                data,
                hora,
                repeticao,
            },
            remover,
        )
    }

    /// Nada se a hora não vale.
    fn ler(&self, objetivo_id: Uuid) -> Option<Lembrete> {
        let hora = NaiveTime::parse_from_str(self.hora.text().trim(), "%H:%M")
            .ok()
            .filter(|h| h.second() == 0)?;
        Some(Lembrete {
            id: self.id,
            objetivo_id,
            data_hora: self.data.get().and_time(hora),
            repeticao: textos::REPETICOES[self.repeticao.selected() as usize].0,
            ativo: self.ativo.is_active(),
            excluido: false,
            revisao: None,
        })
    }
}

pub fn objetivo(
    pai: &adw::ApplicationWindow,
    antes: Objetivo,
    lembretes: Vec<Lembrete>,
    enviar: Sender<Msg>,
) {
    let corpo = coluna(12);
    let titulo = adw::EntryRow::builder()
        .title("Objetivo")
        .text(&antes.titulo)
        .activates_default(true)
        .build();
    let mes = adw::ComboRow::builder()
        .title("Mês")
        .model(&gtk::StringList::new(&folhas::nomes()))
        .build();
    mes.set_selected((antes.mes - 1) as u32);
    let situacao = adw::ComboRow::builder()
        .title("Situação")
        .model(&gtk::StringList::new(&textos::SITUACOES.map(|s| s.1)))
        .build();
    situacao.set_selected(
        textos::SITUACOES
            .iter()
            .position(|s| s.0 == antes.status)
            .unwrap_or(0) as u32,
    );
    let grupo = gtk::ListBox::builder()
        .css_classes(["boxed-list"])
        .selection_mode(gtk::SelectionMode::None)
        .build();
    for r in [
        titulo.upcast_ref::<gtk::Widget>(),
        mes.upcast_ref(),
        situacao.upcast_ref(),
    ] {
        grupo.append(r);
    }
    let detalhes = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .top_margin(10)
        .bottom_margin(10)
        .left_margin(12)
        .right_margin(12)
        .build();
    detalhes.buffer().set_text(&antes.descricao);
    nomear(&detalhes, "Detalhes");
    let caixa = gtk::ScrolledWindow::builder()
        .child(&detalhes)
        .min_content_height(80)
        .max_content_height(160)
        .propagate_natural_height(true)
        .css_classes(["card"])
        .overflow(gtk::Overflow::Hidden)
        .build();
    corpo.append(&grupo);
    corpo.append(&rotulo("Detalhes (opcional)", &["heading"]));
    corpo.append(&caixa);
    corpo.append(&rotulo("Lembretes", &["heading"]));
    if !avisos::funcionam() {
        let r = rotulo(
            "Os avisos com o app fechado precisam dos temporizadores do systemd, que não respondem neste Linux.",
            &["warning"],
        );
        r.set_wrap(true);
        r.set_lines(3);
        corpo.append(&r);
    }
    let lista = coluna(8);
    corpo.append(&lista);

    let edicoes: Rc<RefCell<Vec<EdicaoLembrete>>> = Rc::default();
    let acrescentar = {
        let (lista, edicoes) = (lista.clone(), edicoes.clone());
        Rc::new(move |l: &Lembrete| {
            let (e, remover) = EdicaoLembrete::nova(l);
            let (id, lista2, edicoes2) = (l.id, lista.clone(), edicoes.clone());
            remover.connect_clicked(move |_| {
                let mut todos = edicoes2.borrow_mut();
                if let Some(i) = todos.iter().position(|x| x.id == id) {
                    lista2.remove(&todos.remove(i).raiz);
                }
            });
            lista.append(&e.raiz);
            edicoes.borrow_mut().push(e);
        })
    };
    lembretes.iter().for_each(|l| acrescentar(l));
    let mais = botao("Adicionar lembrete", &[]);
    mais.set_halign(gtk::Align::Start);
    corpo.append(&mais);
    let (a, m, id) = (acrescentar, mes.clone(), antes.id);
    mais.connect_clicked(move |_| {
        // sugere o primeiro dia do mês do objetivo ou, se já passou, amanhã
        let amanha = textos::agora().date() + Days::new(1);
        let inicio = NaiveDate::from_ymd_opt(2027, m.selected() + 1, 1).unwrap_or(amanha);
        let data_hora = inicio
            .max(amanha)
            .and_time(NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default());
        a(&Lembrete {
            id: Uuid::now_v7(),
            objetivo_id: id,
            data_hora,
            repeticao: Repeticao::Nenhuma,
            ativo: true,
            excluido: false,
            revisao: None,
        });
    });

    let erro = recado_de_erro();
    corpo.append(&erro);
    let (cancelar, salvar) = (botao("Cancelar", &[]), botao("Salvar", &["suggested-action"]));
    let pe = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    pe.append(&cancelar);
    pe.append(&salvar);

    let d = janela("Editar objetivo", 600, &corpo, Some(&pe));
    d.set_default_widget(Some(&salvar));
    let j = d.clone();
    cancelar.connect_clicked(move |_| {
        j.close();
    });
    let j = d.clone();
    salvar.connect_clicked(move |_| {
        let texto: String = titulo.text().trim().chars().take(MAX_TITULO).collect();
        if texto.is_empty() {
            erro.set_text("Escreva o objetivo.");
            titulo.grab_focus();
            return;
        }
        let Some(lidos) = edicoes
            .borrow()
            .iter()
            .map(|e| e.ler(antes.id))
            .collect::<Option<Vec<_>>>()
        else {
            erro.set_text("Confira a hora dos lembretes. Ela é como 09:00.");
            return;
        };
        let b = detalhes.buffer();
        let descricao: String = b
            .text(&b.start_iter(), &b.end_iter(), false)
            .trim()
            .chars()
            .take(MAX_DESCRICAO)
            .collect();
        let depois = Objetivo {
            titulo: texto,
            descricao,
            mes: mes.selected() as i32 + 1,
            status: textos::SITUACOES[situacao.selected() as usize].0,
            ..antes.clone()
        };
        enviar.emit(Msg::Editado(Box::new(Edicao {
            antes: antes.clone(),
            lembretes_antes: lembretes.clone(),
            depois,
            lembretes: lidos,
        })));
        j.close();
    });
    d.present(Some(pai));
}

// ---------- conta ----------

#[derive(Clone)]
struct Conta {
    sinc: Arc<Sincronizador>,
    dialogo: adw::Dialog,
    passos: gtk::Stack,
    erro: gtk::Label,
    email: gtk::Entry,
    explicacao: gtk::Label,
    codigo: gtk::Entry,
    quem: gtk::Label,
    situacao: gtk::Label,
    aparelhos: gtk::ListBox,
    pedir: gtk::Button,
    entrar: gtk::Button,
}

pub fn conta(pai: &adw::ApplicationWindow, sinc: Arc<Sincronizador>) {
    let texto_longo = |t: &str| {
        let r = rotulo(t, &[]);
        r.set_wrap(true);
        r.set_ellipsize(gtk::pango::EllipsizeMode::None);
        r.set_halign(gtk::Align::Fill);
        r
    };
    let passos = gtk::Stack::builder().vhomogeneous(false).build();

    let passo = coluna(8);
    passo.append(&texto_longo("A conta é opcional e serve para ver os mesmos objetivos em todos os seus aparelhos. Não tem senha: você recebe um código por e-mail."));
    passo.append(&rotulo("E-mail", &["heading"]));
    let email = gtk::Entry::builder()
        .max_length(254)
        .input_purpose(gtk::InputPurpose::Email)
        .activates_default(true)
        .build();
    nomear(&email, "E-mail");
    passo.append(&email);
    let pedir = botao("Receber código", &["suggested-action"]);
    pedir.set_halign(gtk::Align::End);
    passo.append(&pedir);
    passos.add_named(&passo, Some("email"));

    let passo = coluna(8);
    let explicacao = texto_longo("");
    passo.append(&explicacao);
    passo.append(&rotulo("Código de 6 dígitos", &["heading"]));
    let codigo = gtk::Entry::builder()
        .max_length(10)
        .input_purpose(gtk::InputPurpose::Digits)
        .activates_default(true)
        .build();
    nomear(&codigo, "Código de 6 dígitos");
    passo.append(&codigo);
    let (outro, entrar) = (
        botao("Usar outro e-mail", &[]),
        botao("Entrar", &["suggested-action"]),
    );
    let pe = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    pe.append(&outro);
    pe.append(&entrar);
    passo.append(&pe);
    passos.add_named(&passo, Some("codigo"));

    let passo = coluna(8);
    let (quem, situacao) = (rotulo("", &["title-3"]), texto_longo(""));
    passo.append(&quem);
    passo.append(&situacao);
    passo.append(&rotulo("Aparelhos conectados", &["heading"]));
    let aparelhos = gtk::ListBox::builder()
        .css_classes(["boxed-list"])
        .selection_mode(gtk::SelectionMode::None)
        .build();
    passo.append(&aparelhos);
    let (agora, sair, excluir) = (
        botao("Sincronizar agora", &[]),
        botao("Sair", &[]),
        botao("Excluir conta", &["destructive-action"]),
    );
    let pe = gtk::Box::builder().spacing(8).margin_top(8).build();
    for b in [&agora, &sair, &excluir] {
        pe.append(b);
    }
    passo.append(&pe);
    passos.add_named(&passo, Some("conta"));

    let corpo = coluna(10);
    let erro = recado_de_erro();
    corpo.append(&passos);
    corpo.append(&erro);
    let dialogo = janela("Conta", 460, &corpo, None);
    let c = Conta {
        sinc,
        dialogo,
        passos,
        erro,
        email,
        explicacao,
        codigo,
        quem,
        situacao,
        aparelhos,
        pedir,
        entrar,
    };

    ao_clicar(&c, &c.pedir, |c| async move {
        let email = c.email.text().trim().to_string();
        let e = email.clone();
        if c.tentar(move |s| s.pedir_codigo(&e)).await.is_some() {
            c.explicacao.set_text(&format!(
                "Enviamos um código para {email}. Ele vale por 10 minutos."
            ));
            c.abrir("codigo").await;
        } else {
            c.email.grab_focus();
        }
    });
    ao_clicar(&c, &outro, |c| async move { c.abrir("email").await });
    ao_clicar(&c, &c.entrar, |c| async move {
        let email = c.email.text().trim().to_string();
        let codigo: String = c.codigo.text().chars().filter(char::is_ascii_digit).collect();
        if c.tentar(move |s| s.entrar(&email, &codigo)).await.is_some() {
            c.abrir("conta").await;
        } else {
            c.codigo.grab_focus();
        }
    });
    ao_clicar(&c, &agora, |c| async move {
        c.tentar(|s| {
            s.sincronizar();
            Ok(())
        })
        .await;
        c.abrir(if c.sinc.tem_conta() { "conta" } else { "email" }).await;
    });
    ao_clicar(&c, &sair, |c| async move {
        let pergunta = "Os objetivos continuam neste computador.";
        if c.confirmar("Sair da conta?", pergunta, "Sair").await && c.tentar(|s| s.sair()).await.is_some() {
            c.dialogo.close();
        }
    });
    ao_clicar(&c, &excluir, |c| async move {
        let pergunta = "Apaga a conta e os dados dela no servidor, e não dá para desfazer. Os objetivos continuam nos seus aparelhos.";
        if c.confirmar("Excluir a conta?", pergunta, "Excluir conta").await
            && c.tentar(|s| s.excluir_conta()).await.is_some()
        {
            c.dialogo.close();
        }
    });
    c.dialogo.present(Some(pai));
    glib::spawn_future_local(
        async move { c.abrir(if c.sinc.tem_conta() { "conta" } else { "email" }).await },
    );
}

fn ao_clicar<F: Future<Output = ()> + 'static>(
    c: &Conta,
    b: &gtk::Button,
    acao: impl Fn(Conta) -> F + 'static,
) {
    let c = c.clone();
    b.connect_clicked(move |_| drop(glib::spawn_future_local(acao(c.clone()))));
}

impl Conta {
    async fn abrir(&self, passo: &str) {
        self.passos.set_visible_child_name(passo);
        match passo {
            "email" => {
                self.dialogo.set_default_widget(Some(&self.pedir));
                self.email.grab_focus();
            }
            "codigo" => {
                self.dialogo.set_default_widget(Some(&self.entrar));
                self.codigo.set_text("");
                self.codigo.grab_focus();
            }
            _ => {
                self.quem.set_text(&self.sinc.email().unwrap_or_default());
                self.situacao
                    .set_text(&textos::situacao(&self.sinc.situacao(), None));
                if let Some(lista) = self.tentar(|s| s.aparelhos()).await {
                    self.aparelhos.remove_all();
                    lista.into_iter().for_each(|a| self.por_aparelho(a));
                }
            }
        }
    }

    fn por_aparelho(&self, a: Aparelho) {
        let detalhe = if a.atual {
            "Este computador".into()
        } else {
            let plataforma = match a.plataforma.as_str() {
                "android" => "Android",
                "windows" => "Windows",
                _ => "Linux",
            };
            format!(
                "{plataforma} · usado em {}",
                a.usado_em.with_timezone(&chrono::Local).format("%d/%m às %H:%M")
            )
        };
        let linha = adw::ActionRow::builder()
            .use_markup(false)
            .title(&a.nome)
            .subtitle(detalhe)
            .build();
        if !a.atual {
            let b = botao("Desconectar", &[]);
            b.set_valign(gtk::Align::Center);
            ao_clicar(self, &b, move |c| async move {
                if c.tentar(move |s| s.desconectar(a.id)).await.is_some() {
                    Box::pin(c.abrir("conta")).await;
                }
            });
            linha.add_suffix(&b);
        }
        self.aparelhos.append(&linha);
    }

    /// Trava a janela durante a chamada e mostra o erro em palavras.
    async fn tentar<T: Send + 'static>(
        &self,
        acao: impl FnOnce(&Sincronizador) -> Result<T, Erro> + Send + 'static,
    ) -> Option<T> {
        self.erro.set_text("");
        self.passos.set_sensitive(false);
        let s = self.sinc.clone();
        let r = gio::spawn_blocking(move || acao(&s)).await;
        self.passos.set_sensitive(true);
        match r {
            Ok(Ok(v)) => return Some(v),
            Ok(Err(Erro::SemConexao)) => self
                .erro
                .set_text("Sem conexão com o servidor. Tente de novo em instantes."),
            Ok(Err(e)) => self.erro.set_text(&format!("{e}.")),
            Err(_) => self.erro.set_text("Algo deu errado. Tente de novo."),
        }
        None
    }

    async fn confirmar(&self, titulo: &str, texto: &str, sim: &str) -> bool {
        let d = adw::AlertDialog::new(Some(titulo), Some(texto));
        d.add_responses(&[("nao", "Cancelar"), ("sim", sim)]);
        d.set_response_appearance("sim", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("nao"));
        d.set_close_response("nao");
        d.choose_future(Some(&self.dialogo)).await == "sim"
    }
}
