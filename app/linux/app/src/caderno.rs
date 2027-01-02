//! O caderno: cada mês abre em duas páginas, os objetivos à esquerda e o diário à direita. Em
//! janela estreita aparece uma por vez.

use crate::{
    Opcoes, avisos,
    cofre::CofreLinux,
    dia::{self, LinhaDia, NoDia},
    dialogos, folhas,
    linha::{self, Linha, NaLinha, rotulo},
    pecas::{self, ALTURA, CoresVivas, depois_do_ajuste, nomear},
    tema::{self, Cores},
    textos,
};
use chrono::{Datelike, NaiveDate, NaiveDateTime, TimeDelta};
use objetivos_core::{MAX_DESCRICAO, MAX_TITULO};
use objetivos_nucleo::{
    Lembrete, Objetivo, StatusObjetivo,
    agenda::{self, Aviso},
    api::{ClienteApi, Erro},
    banco::Banco,
    colagem, frase,
    sincronizador::{Sincronizador, Situacao},
};
use relm4::{
    Component, ComponentParts, ComponentSender, adw,
    adw::prelude::*,
    gtk::{self, cairo, gdk, gio, glib, graphene},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use uuid::Uuid;

/// A partir desta largura cabem as duas páginas.
const LARGURA_DUPLA: i32 = 860;

#[derive(Debug)]
pub enum Msg {
    /// Os dados mudaram. Verdadeiro se foi a pessoa; falso se veio da API.
    Mudou(bool),
    MudouSituacao,
    MudouTema,
    AbrirMes(i32),
    PassarMes(i32),
    Largura(i32),
    AbrirPagina(bool),
    EscreverHoje,
    EscreverNoFim,
    PostIt,
    Linha(u64, NaLinha),
    Dia(NaiveDate, NoDia),
    /// Pouco depois da última tecla.
    Guardar(u64),
    /// Pouco depois da última mudança.
    Enviar(u64),
    Rotina,
    Desfazer,
    Editado(Box<Edicao>),
    AbrirConta,
}

/// O que volta da janela com lembretes, mês e situação.
#[derive(Debug)]
pub struct Edicao {
    pub antes: Objetivo,
    pub lembretes_antes: Vec<Lembrete>,
    pub depois: Objetivo,
    pub lembretes: Vec<Lembrete>,
}

type Falivel = Result<(), Erro>;
type Desfazer = Box<dyn Fn(&Banco) -> Falivel>;

struct Mes {
    conta: Rc<Cell<(usize, usize)>>,
    riscos: gtk::DrawingArea,
    linha: gtk::ListBoxRow,
}

pub struct Caderno {
    opcoes: Opcoes,
    banco: Arc<Banco>,
    sinc: Arc<Sincronizador>,
    ultima_vez: Option<NaiveDateTime>,
    mes: Rc<Cell<i32>>,
    no_diario: bool,
    largura: i32,
    linhas: Vec<Linha>,
    dias: Vec<LinhaDia>,
    proxima_chave: u64,
    desfazer: Option<Desfazer>,
    toast: Option<adw::Toast>,
    mes_post_it: i32,
    espera_guardar: u64,
    espera_enviar: u64,
    cores: CoresVivas,
    provedor: gtk::CssProvider,
    t: Tela,
}

/// As partes da janela que mudam.
struct Tela {
    janela: adw::ApplicationWindow,
    avisos: adw::ToastOverlay,
    meses: Vec<Mes>,
    lista_meses: gtk::ListBox,
    titulo: gtk::Label,
    resumo: gtk::Label,
    desenho: gtk::DrawingArea,
    nome_objetivos: gtk::Button,
    nome_diario: gtk::Button,
    pagina_objetivos: gtk::Overlay,
    rolagem: gtk::ScrolledWindow,
    rolagem_diario: gtk::ScrolledWindow,
    folha: gtk::Box,
    diario: gtk::Box,
    dobra: gtk::DrawingArea,
    post_it: gtk::Button,
    post_it_quando: gtk::Label,
    post_it_texto: gtk::Label,
    dica: gtk::Label,
    conta: gtk::Label,
    situacao: gtk::Label,
}

impl Component for Caderno {
    type Init = Opcoes;
    type Input = Msg;
    type Output = ();
    type CommandOutput = ();
    type Root = adw::ApplicationWindow;
    type Widgets = ();

    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title("Objetivos 2027")
            .icon_name("objetivos2027")
            .default_width(1280)
            .default_height(800)
            .width_request(560)
            .height_request(420)
            .css_classes(["caderno"])
            .build()
    }

    fn init(opcoes: Opcoes, janela: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let enviar = sender.input_sender().clone();
        let e = enviar.clone();
        let banco = match Banco::abrir(&opcoes.banco(), move |pessoa| e.emit(Msg::Mudou(pessoa))) {
            Ok(b) => Arc::new(b),
            Err(e) => {
                // sem o banco não há o que mostrar, e seguir poderia perder o que for escrito
                eprintln!("Não foi possível abrir {}: {e}", opcoes.banco().display());
                std::process::exit(1);
            }
        };
        let endereco = std::env::var("OBJETIVOS_API").unwrap_or_else(|_| "http://localhost:8080".into());
        let cofre = CofreLinux::abrir(&opcoes.perfil, opcoes.pasta.join("sessao"));
        let nome: String = glib::host_name().chars().take(60).collect();
        let e = enviar.clone();
        let sinc = Arc::new(Sincronizador::new(
            banco.clone(),
            Box::new(ClienteApi::new(&endereco)),
            Box::new(cofre),
            if nome.is_empty() { "Linux" } else { &nome },
            move |_| e.emit(Msg::MudouSituacao),
        ));

        let hoje = textos::agora().date();
        let mes = Rc::new(Cell::new(if hoje.year() == 2027 {
            hoje.month() as i32
        } else {
            1
        }));
        let cores = Rc::new(RefCell::new(Cores::do_mes(mes.get())));
        let provedor = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&janela),
            &provedor,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let t = montar(&janela, &mes, &cores, &sender);

        let estilo = adw::StyleManager::default();
        let (e, f) = (enviar.clone(), enviar.clone());
        estilo.connect_dark_notify(move |_| e.emit(Msg::MudouTema));
        estilo.connect_high_contrast_notify(move |_| f.emit(Msg::MudouTema));
        let e = enviar.clone();
        glib::timeout_add_seconds_local(300, move || {
            e.emit(Msg::Rotina);
            glib::ControlFlow::Continue
        });

        let mut caderno = Self {
            opcoes,
            banco,
            sinc,
            ultima_vez: None,
            mes,
            no_diario: false,
            largura: 1280,
            linhas: vec![],
            dias: vec![],
            proxima_chave: 0,
            desfazer: None,
            toast: None,
            mes_post_it: 1,
            espera_guardar: 0,
            espera_enviar: 0,
            cores,
            provedor,
            t,
        };
        caderno.abrir_folha(&sender);
        caderno.mostrar_conta();
        enviar.emit(Msg::Rotina);
        ComponentParts {
            model: caderno,
            widgets: (),
        }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>, _: &Self::Root) {
        let feito = self.atender(msg, &sender);
        self.conferir(feito);
    }

    fn shutdown(&mut self, _: &mut Self::Widgets, _: relm4::Sender<()>) {
        let _ = self.guardar_tudo();
    }
}

impl Caderno {
    fn atender(&mut self, msg: Msg, sender: &ComponentSender<Self>) -> Falivel {
        match msg {
            Msg::Mudou(pessoa) => {
                if pessoa {
                    // o que já passou não deve avisar atrasado por causa desta mudança
                    avisos::marcar(&self.banco, textos::agora() - TimeDelta::seconds(5));
                    self.espera_enviar += 1;
                    daqui_a(2000, sender, Msg::Enviar(self.espera_enviar));
                }
                self.recarregar(sender)?;
            }
            Msg::MudouSituacao => self.mostrar_conta(),
            Msg::MudouTema => self.pintar(),
            Msg::AbrirMes(m) => self.ir_para(m, sender)?,
            // troca de mês sem sair da página em que se está
            Msg::PassarMes(passo) => self.ir_para((self.mes.get() - 1 + passo).rem_euclid(12) + 1, sender)?,
            Msg::Largura(l) => {
                self.largura = l;
                self.ajustar_paginas();
            }
            Msg::AbrirPagina(diario) => {
                self.abrir_pagina(diario);
                if diario {
                    self.mostrar_hoje();
                }
            }
            Msg::EscreverHoje => {
                let hoje = textos::agora().date();
                if hoje.year() == 2027 {
                    self.ir_para(hoje.month() as i32, sender)?;
                    self.abrir_pagina(true);
                    self.dias[hoje.day0() as usize].campo.focar();
                }
            }
            Msg::EscreverNoFim => {
                self.abrir_pagina(false);
                if let Some(l) = self.linhas.last() {
                    l.titulo.focar();
                }
            }
            Msg::PostIt => {
                self.ir_para(self.mes_post_it, sender)?;
                self.abrir_pagina(false);
            }
            Msg::Linha(chave, o) => {
                // a linha pode ter saído da folha enquanto a mensagem esperava
                if let Some(i) = self.linhas.iter().position(|l| l.chave == chave) {
                    self.na_linha(i, o, sender)?;
                }
            }
            Msg::Dia(data, o) => {
                if let Some(i) = self.dias.iter().position(|d| d.data == data) {
                    self.no_dia(i, o, sender)?;
                }
            }
            Msg::Guardar(n) if n == self.espera_guardar => self.guardar_tudo()?,
            Msg::Enviar(n) if n == self.espera_enviar => self.sincronizar(),
            Msg::Guardar(_) | Msg::Enviar(_) => {}
            Msg::Rotina => {
                self.recarregar(sender)?;
                self.sincronizar();
            }
            Msg::Desfazer => {
                if let Some(t) = self.toast.take() {
                    t.dismiss();
                }
                if let Some(d) = self.desfazer.take() {
                    d(&self.banco)?;
                }
            }
            Msg::Editado(e) => self.salvar_edicao(*e, sender)?,
            Msg::AbrirConta => dialogos::conta(&self.t.janela, self.sinc.clone()),
        }
        Ok(())
    }

    /// Mostra o erro em vez de fechar: o texto continua na tela para tentar de novo.
    fn conferir(&self, r: Falivel) {
        if let Err(e) = r {
            eprintln!("{e}");
            self.t
                .avisos
                .add_toast(adw::Toast::new(&glib::markup_escape_text(&e.to_string())));
        }
    }

    fn sincronizar(&self) {
        let s = self.sinc.clone();
        std::thread::spawn(move || s.sincronizar());
    }

    // ---------- guardar ----------

    fn guardar_tudo(&mut self) -> Falivel {
        for i in 0..self.linhas.len() {
            self.guardar(i)?;
        }
        for d in &mut self.dias {
            if let Some(t) = d.a_guardar() {
                self.banco.escrever(d.data, &t)?;
            }
        }
        Ok(())
    }

    /// Grava o que foi escrito. Uma linha sem texto fica como estava no banco.
    fn guardar(&mut self, i: usize) -> Falivel {
        let l = &mut self.linhas[i];
        let mut novo = l.novo();
        if !l.mudou() || novo.titulo.is_empty() {
            return Ok(());
        }
        if l.objetivo.is_none() {
            novo.id = Uuid::now_v7();
        }
        let lembretes = frase::aplicar(l.objetivo.as_ref(), &novo, l.lembretes.clone(), textos::agora());
        l.objetivo = Some(self.banco.salvar(novo, &lembretes, l.depois_de)?);
        l.lembretes = lembretes;
        l.pintar();
        Ok(())
    }

    fn guardar_logo(&mut self, sender: &ComponentSender<Self>) {
        self.espera_guardar += 1;
        daqui_a(1000, sender, Msg::Guardar(self.espera_guardar));
    }

    // ---------- mostrar ----------

    fn ir_para(&mut self, mes: i32, sender: &ComponentSender<Self>) -> Falivel {
        if mes != self.mes.get() {
            self.guardar_tudo()?;
            self.mes.set(mes);
            self.abrir_folha(sender);
            self.recarregar(sender)?;
        }
        Ok(())
    }

    /// Uma folha nova, ainda sem os textos.
    fn abrir_folha(&mut self, sender: &ComponentSender<Self>) {
        let mes = self.mes.get();
        // sem foco dentro, a saída das linhas não vira mensagem para a folha seguinte
        for l in self.linhas.drain(..) {
            self.t.folha.remove(&l.raiz);
        }
        for d in self.dias.drain(..) {
            self.t.diario.remove(&d.raiz);
        }
        let primeiro = NaiveDate::from_ymd_opt(2027, mes as u32, 1).unwrap_or_default();
        for data in primeiro.iter_days().take_while(|d| d.month() == primeiro.month()) {
            let d = LinhaDia::nova(data, sender.input_sender());
            self.t.diario.append(&d.raiz);
            self.dias.push(d);
        }
        self.t.titulo.set_text(&folhas::folha(mes).nome);
        self.pintar();
        let linha = &self.t.meses[(mes - 1) as usize].linha;
        if !linha.is_selected() {
            self.t.lista_meses.select_row(Some(linha));
        }
        self.t.rolagem.vadjustment().set_value(0.0);
        self.t.rolagem_diario.vadjustment().set_value(0.0);
        self.mostrar_hoje();
    }

    fn pintar(&mut self) {
        let novas = Cores::do_mes(self.mes.get());
        tema::aplicar(&self.provedor, &novas);
        *self.cores.borrow_mut() = novas;
        for l in &self.linhas {
            l.pintar();
        }
        // as áreas desenhadas à mão não acompanham o CSS
        for w in [self.t.folha.parent(), self.t.diario.parent()]
            .into_iter()
            .flatten()
        {
            if let Some(pauta) = w.first_child() {
                pauta.queue_draw();
            }
        }
        for m in &self.t.meses {
            m.riscos.queue_draw();
            if let Some(ponto) = m.linha.child().and_then(|c| c.first_child()) {
                ponto.queue_draw();
            }
        }
        self.t.desenho.queue_draw();
    }

    fn recarregar(&mut self, sender: &ComponentSender<Self>) -> Falivel {
        let agora = textos::agora();
        let objetivos = self.banco.objetivos()?;
        let lembretes = self.banco.lembretes()?;
        for (m, visao) in (1..).zip(&self.t.meses) {
            let total = objetivos.iter().filter(|o| o.mes == m).count();
            let feitos = objetivos
                .iter()
                .filter(|o| o.mes == m && o.status == StatusObjetivo::Concluido)
                .count();
            if visao.conta.replace((total, feitos)) != (total, feitos) {
                visao.riscos.set_content_width(linha::largura_dos_riscos(total));
                visao.riscos.queue_draw();
            }
            let nome = &folhas::folha(m).nome;
            nomear(
                &visao.linha,
                &match total {
                    0 => format!("{nome}, folha em branco"),
                    _ => format!("{nome}, {feitos} de {total} concluídos"),
                },
            );
        }
        let avisos = agenda::proximos(&objetivos, &lembretes, agora);
        self.montar_folha(objetivos, &lembretes, sender);

        let mut escritos: HashMap<NaiveDate, String> = self
            .banco
            .dias()?
            .into_iter()
            .filter(|d| d.data.month() as i32 == self.mes.get())
            .map(|d| (d.data, d.texto))
            .collect();
        let quantos = escritos.len();
        for d in &mut self.dias {
            d.mostrar(&escritos.remove(&d.data).unwrap_or_default(), agora.date());
        }
        let (total, feitos) = self.t.meses[(self.mes.get() - 1) as usize].conta.get();
        self.t.resumo.set_text(&textos::resumo(total, feitos, quantos));
        self.mostrar_post_it(avisos.first());
        let opcoes = self.opcoes.clone();
        std::thread::spawn(move || avisos::reagendar(&opcoes, &avisos));
        Ok(())
    }

    fn nova_linha(&mut self, sender: &ComponentSender<Self>) -> Linha {
        self.proxima_chave += 1;
        Linha::nova(
            self.proxima_chave,
            self.mes.get(),
            self.cores.clone(),
            sender.input_sender(),
        )
    }

    /// Deixa a folha igual ao banco sem recriar as linhas: quem está escrevendo não perde o
    /// cursor quando a sincronização traz mudanças.
    fn montar_folha(
        &mut self,
        objetivos: Vec<Objetivo>,
        lembretes: &[Lembrete],
        sender: &ComponentSender<Self>,
    ) {
        let (com, sem): (Vec<_>, Vec<_>) = self.linhas.drain(..).partition(|l| l.objetivo.is_some());
        let mut existentes: HashMap<Uuid, Linha> = com
            .into_iter()
            .filter_map(|l| Some((l.objetivo.as_ref()?.id, l)))
            .collect();
        let mut certas = Vec::new();
        let mes = self.mes.get();
        for o in objetivos.into_iter().filter(|o| o.mes == mes) {
            let mut l = existentes
                .remove(&o.id)
                .unwrap_or_else(|| self.nova_linha(sender));
            let dele = lembretes
                .iter()
                .filter(|l| l.objetivo_id == o.id)
                .cloned()
                .collect();
            l.mostrar(o, dele);
            certas.push(l);
        }
        // linhas em branco no meio, onde a pessoa está para escrever
        let (mut fim, mut sobras) = (None, Vec::new());
        for mut l in sem {
            let lugar = l.depois_de.and_then(|d| {
                certas
                    .iter()
                    .position(|x| x.objetivo.as_ref().is_some_and(|o| o.id == d))
            });
            let em_uso = l.em_uso(&self.t.janela) || l.mudou();
            match lugar {
                Some(i) if em_uso => certas.insert(i + 1, l),
                None if fim.is_none() && (l.depois_de.is_none() || em_uso) => {
                    l.depois_de = None;
                    fim = Some(l);
                }
                _ => sobras.push(l),
            }
        }
        let fim = fim.unwrap_or_else(|| self.nova_linha(sender));
        fim.titulo.convidar(&match certas.is_empty() {
            true => format!("O que você quer de {}?", textos::mes_minusculo(self.mes.get())),
            false => "Escreva mais um…".into(),
        });
        certas.push(fim);
        for sobra in sobras.iter().chain(existentes.values()) {
            self.t.folha.remove(&sobra.raiz);
        }
        let mut anterior: Option<&gtk::Grid> = None;
        for l in &certas {
            if l.raiz.parent().is_none() {
                self.t.folha.insert_child_after(&l.raiz, anterior);
            } else if l.raiz.prev_sibling().as_ref() != anterior.map(|a| a.upcast_ref()) {
                // sem tirar da tela, para não perder o foco
                self.t.folha.reorder_child_after(&l.raiz, anterior);
            }
            anterior = Some(&l.raiz);
        }
        self.linhas = certas;
    }

    fn mostrar_post_it(&mut self, a: Option<&Aviso>) {
        self.t.post_it.set_visible(a.is_some());
        if let Some(a) = a {
            self.t.post_it_quando.set_text(&textos::quando(a.quando));
            self.t.post_it_texto.set_text(&a.titulo);
            self.mes_post_it = a.mes;
        }
    }

    fn mostrar_conta(&mut self) {
        let s = self.sinc.situacao();
        if s == Situacao::EmDia {
            self.ultima_vez = self.sinc.tem_conta().then(textos::agora);
        }
        self.t.conta.set_text(
            self.sinc
                .email()
                .as_deref()
                .unwrap_or("Guardado neste computador"),
        );
        self.t.situacao.set_text(&textos::situacao(&s, self.ultima_vez));
    }

    /// Deixa o dia de hoje à vista, com os dois anteriores acima dele.
    fn mostrar_hoje(&self) {
        let hoje = textos::agora().date();
        let Some(raiz) = self.dias.iter().find(|d| d.data == hoje).map(|d| d.raiz.clone()) else {
            return;
        };
        let (rolagem, diario) = (self.t.rolagem_diario.clone(), self.t.diario.clone());
        depois_do_ajuste(&self.t.rolagem_diario, move || {
            if let Some(p) = raiz.compute_point(&diario, &graphene::Point::new(0.0, 0.0)) {
                rolagem
                    .vadjustment()
                    .set_value(f64::from(p.y()) - 2.0 * f64::from(ALTURA));
            }
        });
    }

    fn abrir_pagina(&mut self, diario: bool) {
        self.no_diario = diario;
        self.ajustar_paginas();
    }

    fn ajustar_paginas(&self) {
        let dupla = self.largura >= LARGURA_DUPLA;
        let (objetivos, diario) = (dupla || !self.no_diario, dupla || self.no_diario);
        self.t.pagina_objetivos.set_visible(objetivos);
        self.t.rolagem_diario.set_visible(diario);
        self.t.dobra.set_visible(dupla);
        for (nome, aberta) in [(&self.t.nome_objetivos, objetivos), (&self.t.nome_diario, diario)] {
            if aberta {
                nome.remove_css_class("fechada")
            } else {
                nome.add_css_class("fechada")
            }
        }
    }

    /// O recado no pé da folha; em destaque quando é um lembrete.
    fn dizer(&self, (texto, destaque): (String, bool)) {
        self.t.dica.set_text(&texto);
        self.t.dica.set_opacity(if texto.is_empty() { 0.0 } else { 1.0 });
        if destaque {
            self.t.dica.add_css_class("destaque")
        } else {
            self.t.dica.remove_css_class("destaque")
        }
    }

    // ---------- diário ----------

    fn no_dia(&mut self, i: usize, o: NoDia, sender: &ComponentSender<Self>) -> Falivel {
        match o {
            NoDia::Escreveu => {
                self.dias[i].escreveu();
                if self.dias[i].campo.com_foco() {
                    self.acompanhar_cursor(&self.dias[i].campo, &self.t.rolagem_diario);
                }
                self.guardar_logo(sender);
            }
            NoDia::Entrou => {
                self.dizer((self.dias[i].dica(), false));
                self.acompanhar_cursor(&self.dias[i].campo, &self.t.rolagem_diario);
            }
            NoDia::Saiu => {
                if let Some(t) = self.dias[i].a_guardar() {
                    self.banco.escrever(self.dias[i].data, &t)?;
                }
                self.limpar_dica();
            }
            NoDia::Andar(passo) => {
                if let Some(d) = i.checked_add_signed(passo).and_then(|i| self.dias.get(i)) {
                    d.campo.focar();
                }
            }
        }
        Ok(())
    }

    fn acompanhar_cursor(&self, campo: &pecas::Campo, rolagem: &gtk::ScrolledWindow) {
        let (campo, r) = (campo.clone(), rolagem.clone());
        depois_do_ajuste(rolagem, move || {
            if campo.com_foco() {
                campo.mostrar_cursor(&r);
            }
        });
    }

    /// Só apaga o recado se o cursor não foi para outra linha.
    fn limpar_dica(&self) {
        if !self.linhas.iter().any(|l| l.com_foco()) && !self.dias.iter().any(|d| d.campo.com_foco()) {
            self.dizer((String::new(), false));
        }
    }

    // ---------- objetivos ----------

    fn na_linha(&mut self, i: usize, o: NaLinha, sender: &ComponentSender<Self>) -> Falivel {
        match o {
            NaLinha::Escreveu => {
                self.linhas[i].escreveu();
                if self.linhas[i].com_foco() {
                    self.dizer(self.linhas[i].dica());
                    self.acompanhar_linha(i);
                }
                self.guardar_logo(sender);
            }
            NaLinha::Entrou => {
                let l = &mut self.linhas[i];
                if !l.mudou() {
                    l.antes = l.objetivo.clone().map(|o| (o, l.lembretes.clone()));
                }
                l.pintar();
                self.dizer(self.linhas[i].dica());
                self.acompanhar_linha(i);
            }
            NaLinha::Saiu => {
                self.guardar(i)?;
                let l = &self.linhas[i];
                l.pintar();
                // apagar o texto todo apaga o objetivo; trocar de programa ou abrir o menu não tira o
                // foco da linha, então não
                if l.objetivo.is_some() && l.titulo.vazio() && !l.em_uso(&self.t.janela) {
                    self.apagar(i, false, sender)?;
                }
                self.limpar_dica();
            }
            NaLinha::AbrirDepois => self.abrir_depois(i, "", sender)?,
            NaLinha::Recuar => self.virar_detalhe(i, sender)?,
            NaLinha::VirarObjetivo => {
                if let Some(t) = self.linhas[i].tirar_detalhe() {
                    self.abrir_depois(i, &t, sender)?;
                }
            }
            NaLinha::ApagarEVoltar => self.apagar(i, true, sender)?,
            NaLinha::Apagar => self.apagar(i, false, sender)?,
            NaLinha::Editar => {
                self.guardar_tudo()?;
                let l = &self.linhas[i];
                if let Some(o) = l.objetivo.clone() {
                    dialogos::objetivo(
                        &self.t.janela,
                        o,
                        l.lembretes.clone(),
                        sender.input_sender().clone(),
                    );
                }
            }
            NaLinha::Andar(passo) => {
                if let Some(l) = i.checked_add_signed(passo).and_then(|i| self.linhas.get(i)) {
                    l.titulo.focar();
                }
            }
            NaLinha::IrAoTitulo => self.linhas[i].titulo.focar(),
            NaLinha::IrAosDetalhes => self.linhas[i].detalhes.focar(),
            NaLinha::Alternar => self.mudar_status(i, StatusObjetivo::Concluido)?,
            NaLinha::Comecar => self.mudar_status(i, StatusObjetivo::EmAndamento)?,
            NaLinha::Mover(passo) => {
                self.guardar_tudo()?;
                if let Some(o) = &self.linhas[i].objetivo {
                    self.banco.mover(o, passo)?;
                }
            }
            NaLinha::Colar(texto) => self.colar(i, &texto)?,
        }
        Ok(())
    }

    fn acompanhar_linha(&self, i: usize) {
        let l = &self.linhas[i];
        self.acompanhar_cursor(
            if l.detalhes.com_foco() {
                &l.detalhes
            } else {
                &l.titulo
            },
            &self.t.rolagem,
        );
    }

    /// Liga a situação ou, se já está nela, volta a pendente.
    fn mudar_status(&mut self, i: usize, s: StatusObjetivo) -> Falivel {
        self.guardar(i)?;
        if let Some(o) = &self.linhas[i].objetivo {
            self.banco.mudar_status(
                o,
                if o.status == s {
                    StatusObjetivo::Pendente
                } else {
                    s
                },
            )?;
        }
        Ok(())
    }

    /// Abre uma linha em branco logo abaixo ou, no fim da folha, vai para a que já existe.
    fn abrir_depois(&mut self, i: usize, texto: &str, sender: &ComponentSender<Self>) -> Falivel {
        self.guardar(i)?;
        let Some(id) = self.linhas[i].objetivo.as_ref().map(|o| o.id) else {
            return Ok(());
        };
        let chave = self.linhas[i].chave;
        self.recarregar(sender)?;
        let Some(i) = self.linhas.iter().position(|l| l.chave == chave) else {
            return Ok(());
        };
        if !self.linhas.get(i + 1).is_some_and(Linha::em_branco) {
            let mut nova = self.nova_linha(sender);
            nova.depois_de = Some(id);
            self.t
                .folha
                .insert_child_after(&nova.raiz, Some(&self.linhas[i].raiz));
            self.linhas.insert(i + 1, nova);
        }
        let proxima = &self.linhas[i + 1];
        if !texto.is_empty() {
            proxima.titulo.por(texto);
        }
        proxima.titulo.focar();
        Ok(())
    }

    /// Uma linha só entra no texto; várias criam objetivos, na ordem, no lugar da linha em
    /// branco ou abaixo da linha escrita.
    fn colar(&mut self, i: usize, texto: &str) -> Falivel {
        let uma = texto.trim();
        let l = &self.linhas[i];
        if !uma.contains(['\n', '\r']) && (!l.titulo.vazio() || uma.chars().count() <= MAX_TITULO) {
            let b = l.titulo.texto.buffer();
            b.delete_selection(true, true);
            b.insert_interactive_at_cursor(uma, true);
            return Ok(());
        }
        self.guardar(i)?;
        let l = &mut self.linhas[i];
        let mut antes = l.objetivo.as_ref().map(|o| o.id).or(l.depois_de);
        let mut criados = Vec::new();
        for item in colagem::ler(texto) {
            let status = if item.feito {
                StatusObjetivo::Concluido
            } else {
                StatusObjetivo::Pendente
            };
            let o = Objetivo {
                id: Uuid::now_v7(),
                titulo: item.titulo,
                descricao: item.descricao,
                mes: self.mes.get(),
                status,
                ordem: 0,
                excluido: false,
                revisao: None,
            };
            let lembretes = frase::aplicar(None, &o, vec![], textos::agora());
            criados.push(self.banco.salvar(o, &lembretes, antes)?.id);
            antes = antes.and(criados.last().copied());
        }
        // a linha em branco do meio continua depois do que foi colado
        if l.objetivo.is_none() {
            l.depois_de = antes;
        }
        let recado = match criados.len() {
            0 => return Ok(()),
            1 => "1 objetivo colado".into(),
            n => format!("{n} objetivos colados"),
        };
        self.oferecer_desfazer(&recado, move |b| {
            Ok(criados.iter().try_for_each(|id| b.excluir(*id))?)
        });
        Ok(())
    }

    /// A linha vira detalhe do objetivo de cima.
    fn virar_detalhe(&mut self, i: usize, sender: &ComponentSender<Self>) -> Falivel {
        let cima = i
            .checked_sub(1)
            .and_then(|c| self.linhas.get(c))
            .filter(|l| l.objetivo.is_some())
            .map(|l| l.chave);
        let Some(cima) = cima else {
            // sem nada acima, o Tab passa adiante como em qualquer janela
            self.t.janela.child_focus(gtk::DirectionType::TabForward);
            return Ok(());
        };
        if self.linhas[i].em_branco() {
            self.linhas[i - 1].escrever_detalhe();
            return Ok(());
        }
        self.guardar_tudo()?;
        let (l, c) = (&self.linhas[i], &self.linhas[i - 1]);
        let (Some(o), Some(dono)) = (l.objetivo.clone(), c.objetivo.clone()) else {
            return Ok(());
        };
        let partes = [dono.descricao.as_str(), &o.titulo, &o.descricao];
        let descricao = partes
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if descricao.chars().count() > MAX_DESCRICAO {
            return Ok(());
        }
        let (lembretes, do_dono) = (l.lembretes.clone(), c.lembretes.clone());
        self.linhas[i - 1].detalhes.raiz.set_visible(true);
        self.linhas[i - 1].detalhes.focar();
        self.banco.excluir(o.id)?;
        self.banco.salvar(
            Objetivo {
                descricao: descricao.clone(),
                ..dono.clone()
            },
            &do_dono,
            None,
        )?;
        self.recarregar(sender)?;
        if let Some(c) = self.linhas.iter().find(|l| l.chave == cima) {
            c.detalhes.por(&descricao);
            c.escrever_detalhe();
        }
        self.oferecer_desfazer("Virou detalhe", move |b| {
            b.salvar(dono.clone(), &do_dono, None)?;
            b.salvar(o.clone(), &lembretes, None)?;
            Ok(())
        });
        Ok(())
    }

    /// Apaga a linha, com opção de desfazer.
    fn apagar(&mut self, i: usize, voltar: bool, sender: &ComponentSender<Self>) -> Falivel {
        if voltar {
            let vizinha = if i > 0 {
                i - 1
            } else {
                (i + 1).min(self.linhas.len() - 1)
            };
            self.linhas[vizinha].titulo.focar();
        }
        let l = &self.linhas[i];
        if let Some(o) = l.objetivo.clone() {
            // quem apagou o texto letra por letra quer de volta o texto inteiro
            let antes = l.antes.clone().filter(|a| l.titulo.vazio() && a.0.id == o.id);
            let (volta, lembretes) = antes.unwrap_or_else(|| (o.clone(), l.lembretes.clone()));
            self.banco.excluir(o.id)?;
            self.recarregar(sender)?;
            self.oferecer_desfazer("Linha apagada", move |b| {
                b.salvar(volta.clone(), &lembretes, None)?;
                Ok(())
            });
        } else if l.depois_de.is_some() {
            self.t.folha.remove(&l.raiz);
            self.linhas.remove(i);
        }
        Ok(())
    }

    fn salvar_edicao(&mut self, e: Edicao, sender: &ComponentSender<Self>) -> Falivel {
        // um lembrete da frase com outra data deixa de ser dela: passa a aparecer ao lado do texto
        let id = frase::id_do_lembrete(e.antes.id);
        let da_frase = e.lembretes_antes.iter().find(|l| l.id == id);
        let lembretes = e.lembretes.into_iter().map(|l| match da_frase {
            Some(f) if l.id == id && (l.data_hora, l.repeticao) != (f.data_hora, f.repeticao) => Lembrete {
                id: Uuid::now_v7(),
                ..l
            },
            _ => l,
        });
        let lembretes = frase::aplicar(Some(&e.antes), &e.depois, lembretes.collect(), textos::agora());
        let mes = e.depois.mes;
        self.banco.salvar(e.depois, &lembretes, None)?;
        self.ir_para(mes, sender)
    }

    fn oferecer_desfazer(&mut self, texto: &str, acao: impl Fn(&Banco) -> Falivel + 'static) {
        self.desfazer = Some(Box::new(acao));
        if let Some(t) = self.toast.take() {
            t.dismiss();
        }
        let t = adw::Toast::builder()
            .title(texto)
            .button_label("Desfazer")
            .action_name("app.desfazer")
            .timeout(10)
            .build();
        self.toast = Some(t.clone());
        self.t.avisos.add_toast(t);
    }
}

fn daqui_a(ms: u64, sender: &ComponentSender<Caderno>, msg: Msg) {
    let s = sender.input_sender().clone();
    glib::timeout_add_local_once(Duration::from_millis(ms), move || s.emit(msg));
}

/// O que o teste da tela precisa ver.
#[cfg(test)]
impl Caderno {
    pub fn sincronizador(&self) -> Arc<Sincronizador> {
        self.sinc.clone()
    }

    pub fn banco(&self) -> &Banco {
        &self.banco
    }

    pub fn chave_com_foco(&self) -> Option<u64> {
        self.linhas.iter().find(|l| l.com_foco()).map(|l| l.chave)
    }

    /// Os detalhes que aparecem por inteiro.
    pub fn detalhes_na_tela(&self) -> Vec<String> {
        let detalhes = self.linhas.iter().map(|l| (l.detalhes.ler(), &l.detalhes.raiz));
        let inteiros =
            detalhes.filter(|(t, r)| r.is_mapped() && r.height() >= ALTURA * t.split('\n').count() as i32);
        inteiros.map(|(t, _)| t).collect()
    }

    pub fn focar_dia(&self, i: usize) {
        self.dias[i].campo.focar();
    }

    pub fn cursor_no_diario(&self, i: usize) -> (f64, f64) {
        let t = &self.dias[i].campo.texto;
        let r = t.iter_location(&t.buffer().iter_at_offset(t.buffer().cursor_position()));
        let (_, y) = t.buffer_to_window_coords(gtk::TextWindowType::Widget, 0, r.y() + r.height());
        let p = t.compute_point(&self.t.rolagem_diario, &graphene::Point::new(0.0, y as f32));
        (
            p.map_or(-1.0, |p| p.y().into()),
            self.t.rolagem_diario.height().into(),
        )
    }

    pub fn paginas_abertas(&self) -> (bool, bool) {
        (
            self.t.pagina_objetivos.is_visible(),
            self.t.rolagem_diario.is_visible(),
        )
    }
}

// ---------- montar a janela ----------

fn montar(
    janela: &adw::ApplicationWindow,
    mes: &Rc<Cell<i32>>,
    cores: &CoresVivas,
    sender: &ComponentSender<Caderno>,
) -> Tela {
    let enviar = sender.input_sender().clone();

    // lateral
    let lista_meses = gtk::ListBox::builder()
        .css_classes(["meses"])
        .selection_mode(gtk::SelectionMode::Browse)
        .build();
    nomear(&lista_meses, "Meses");
    let meses = (1..=12)
        .map(|m| {
            let conta = Rc::new(Cell::new((0, 0)));
            let riscos = linha::riscos(conta.clone());
            let dentro = gtk::Box::builder()
                .spacing(11)
                .margin_start(11)
                .margin_end(12)
                .build();
            let nome = rotulo(&folhas::folha(m).nome, &[]);
            nome.set_hexpand(true);
            dentro.append(&linha::ponto(m, mes.clone()));
            dentro.append(&nome);
            dentro.append(&riscos);
            let linha = gtk::ListBoxRow::builder().child(&dentro).build();
            lista_meses.append(&linha);
            Mes { conta, riscos, linha }
        })
        .collect();
    let e = enviar.clone();
    lista_meses.connect_row_selected(move |_, l| {
        if let Some(l) = l {
            e.emit(Msg::AbrirMes(l.index() + 1));
        }
    });
    let (conta, situacao) = (rotulo("", &[]), rotulo("", &["suave"]));
    situacao.set_wrap(true);
    situacao.set_lines(3);
    let quem = gtk::Box::new(gtk::Orientation::Vertical, 0);
    quem.append(&conta);
    quem.append(&situacao);
    let botao_conta = gtk::Button::builder()
        .child(&quem)
        .css_classes(["flat", "conta"])
        .margin_end(12)
        .build();
    let e = enviar.clone();
    botao_conta.connect_clicked(move |_| e.emit(Msg::AbrirConta));
    let lateral = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(208)
        .margin_start(12)
        .margin_bottom(10)
        .spacing(8)
        .build();
    let rolagem_meses = rolar(&lista_meses);
    rolagem_meses.set_vexpand(true);
    lateral.append(&rolagem_meses);
    lateral.append(&botao_conta);

    // capa do mês
    let (titulo, resumo) = (rotulo("", &["titulo", "mao"]), rotulo("", &["resumo"]));
    let desenho = folhas::desenho(mes.clone());
    desenho.set_halign(gtk::Align::End);
    desenho.set_margin_end(20);
    desenho.set_can_target(false);
    let textos_capa = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::End)
        .margin_start(60)
        .margin_bottom(13)
        .build();
    textos_capa.append(&titulo);
    textos_capa.append(&resumo);
    let fundo_capa = gtk::Box::builder().height_request(folhas::TAMANHO.1).build();
    let capa = gtk::Overlay::builder()
        .child(&fundo_capa)
        .css_classes(["capa"])
        .overflow(gtk::Overflow::Hidden)
        .build();
    capa.add_overlay(&desenho);
    capa.add_overlay(&textos_capa);

    // os furos da folha
    let furos = gtk::DrawingArea::builder().content_height(12).build();
    let c = cores.clone();
    furos.set_draw_func(move |_, cr, largura, _| {
        folhas::pintar(cr, &c.borrow().lateral);
        for x in (9..largura).step_by(18) {
            cr.new_sub_path();
            cr.arc(x.into(), 6.0, 3.3, 0.0, std::f64::consts::TAU);
        }
        let _ = cr.fill();
    });

    // o nome de cada página; em janela estreita, é por ele que se troca de página
    let nome_pagina = |texto: &str, recuo: i32, diario: bool| {
        let r = rotulo(texto, &["mao"]);
        r.set_margin_start(recuo);
        let b = gtk::Button::builder().child(&r).css_classes(["pagina"]).build();
        let e = enviar.clone();
        b.connect_clicked(move |_| e.emit(Msg::AbrirPagina(diario)));
        b
    };
    let (nome_objetivos, nome_diario) = (
        nome_pagina("Objetivos do mês", 60, false),
        nome_pagina("O que eu fiz", 24, true),
    );
    let nomes = gtk::Box::builder().homogeneous(true).build();
    nomes.append(&nome_objetivos);
    nomes.append(&nome_diario);

    // página dos objetivos; a sobra embaixo deixa a última linha passar do post-it
    let folha = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Start)
        .margin_bottom(136)
        .build();
    let pauta = pecas::pauta(&folha, 47.0, cores.clone());
    // clicar no papel vazio começa a escrever
    let clique = gtk::GestureClick::new();
    let e = enviar.clone();
    clique.connect_pressed(move |g, _, _, y| {
        let conteudo = g.widget().and_then(|w| w.last_child()).map_or(0, |f| f.height());
        if y > f64::from(conteudo) {
            e.emit(Msg::EscreverNoFim);
        }
    });
    pauta.add_controller(clique);
    let rolagem = rolar(&pauta);
    let (post_it_quando, post_it_texto) = (rotulo("", &["quando"]), rotulo("", &["mao"]));
    for (r, linhas) in [(&post_it_quando, 2), (&post_it_texto, 3)] {
        r.set_wrap(true);
        r.set_lines(linhas);
        r.set_max_width_chars(1);
        r.set_hexpand(true);
        r.set_halign(gtk::Align::Fill);
    }
    let papelzinho = gtk::Box::new(gtk::Orientation::Vertical, 3);
    papelzinho.append(&post_it_quando);
    papelzinho.append(&post_it_texto);
    let post_it = gtk::Button::builder()
        .child(&papelzinho)
        .css_classes(["post-it"])
        .width_request(184)
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .margin_end(30)
        .margin_bottom(14)
        .tooltip_text("Próximo lembrete")
        .build();
    let e = enviar.clone();
    post_it.connect_clicked(move |_| e.emit(Msg::PostIt));
    let pagina_objetivos = gtk::Overlay::builder().child(&rolagem).build();
    pagina_objetivos.add_overlay(&post_it);

    // página do diário
    let diario = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Start)
        .build();
    let rolagem_diario = rolar(&pecas::pauta(
        &diario,
        f64::from(dia::MARGEM) - 1.0,
        cores.clone(),
    ));

    let paginas = gtk::Box::builder().homogeneous(true).vexpand(true).build();
    paginas.append(&pagina_objetivos);
    paginas.append(&rolagem_diario);
    // a dobra do caderno
    let dobra = gtk::DrawingArea::builder()
        .content_width(22)
        .halign(gtk::Align::Center)
        .can_target(false)
        .build();
    dobra.set_draw_func(|_, c, l, a| {
        let g = cairo::LinearGradient::new(0.0, 0.0, l.into(), 0.0);
        for (onde, forca) in [(0.0, 0.0), (0.5, 0.12), (1.0, 0.0)] {
            g.add_color_stop_rgba(onde, 0.0, 0.0, 0.0, forca);
        }
        let _ = c.set_source(&g);
        c.rectangle(0.0, 0.0, l.into(), a.into());
        let _ = c.fill();
    });
    let caderno = gtk::Overlay::builder().child(&paginas).build();
    caderno.add_overlay(&dobra);

    let dica = rotulo("", &["dica"]);
    dica.set_margin_start(58);
    dica.set_margin_end(16);
    dica.set_margin_top(4);
    dica.set_margin_bottom(8);
    dica.set_opacity(0.0);

    // avisa a largura das páginas, sem ocupar espaço
    let regua = gtk::DrawingArea::new();
    let e = enviar.clone();
    regua.connect_resize(move |_, l, _| e.emit(Msg::Largura(l)));

    let papel = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .css_classes(["papel"])
        .build();
    for w in [
        capa.upcast_ref::<gtk::Widget>(),
        furos.upcast_ref(),
        nomes.upcast_ref(),
        regua.upcast_ref(),
        caderno.upcast_ref(),
        dica.upcast_ref(),
    ] {
        papel.append(w);
    }
    let tudo = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tudo.append(&lateral);
    tudo.append(&papel);
    let avisos = adw::ToastOverlay::new();
    avisos.set_child(Some(&tudo));
    let moldura = adw::ToolbarView::new();
    moldura.add_top_bar(&adw::HeaderBar::new());
    moldura.set_content(Some(&avisos));
    janela.set_content(Some(&moldura));
    atalhos(janela, sender);

    Tela {
        janela: janela.clone(),
        avisos,
        meses,
        lista_meses,
        titulo,
        resumo,
        desenho,
        nome_objetivos,
        nome_diario,
        pagina_objetivos,
        rolagem,
        rolagem_diario,
        folha,
        diario,
        dobra,
        post_it,
        post_it_quando,
        post_it_texto,
        dica,
        conta,
        situacao,
    }
}

fn rolar(conteudo: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let r = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(conteudo)
        .build();
    // quem acompanha o cursor é o próprio caderno
    if let Some(v) = r.child().and_downcast::<gtk::Viewport>() {
        v.set_scroll_to_focus(false);
    }
    r
}

fn atalhos(janela: &adw::ApplicationWindow, sender: &ComponentSender<Caderno>) {
    let enviar = sender.input_sender().clone();
    let teclas = gtk::EventControllerKey::builder()
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let e = enviar.clone();
    teclas.connect_key_pressed(move |_, t, _, m| {
        let so_ctrl = m & gtk::accelerator_get_default_mod_mask() == gdk::ModifierType::CONTROL_MASK;
        e.emit(match t {
            _ if !so_ctrl => return glib::Propagation::Proceed,
            gdk::Key::Page_Down => Msg::PassarMes(1),
            gdk::Key::Page_Up => Msg::PassarMes(-1),
            gdk::Key::d => Msg::EscreverHoje,
            gdk::Key::n => Msg::EscreverNoFim,
            _ => return glib::Propagation::Proceed,
        });
        glib::Propagation::Stop
    });
    janela.add_controller(teclas);

    let app = relm4::main_application();
    let mes = gio::SimpleAction::new("mes", Some(glib::VariantTy::INT32));
    let e = enviar.clone();
    mes.connect_activate(move |_, v| {
        if let Some(m) = v.and_then(|v| v.get::<i32>()) {
            e.emit(Msg::AbrirMes(m));
            e.emit(Msg::AbrirPagina(false));
        }
    });
    app.add_action(&mes);
    let desfazer = gio::SimpleAction::new("desfazer", None);
    desfazer.connect_activate(move |_, _| enviar.emit(Msg::Desfazer));
    app.add_action(&desfazer);
}
