using System.ComponentModel;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;
using Microsoft.Win32;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>
/// O caderno: cada mês abre em duas páginas, os objetivos à esquerda e o diário à direita. Em
/// janela estreita aparece uma por vez.
/// </summary>
public partial class JanelaPrincipal : Window
{
    private readonly Banco _banco;
    private readonly Sincronizador _sinc;
    private readonly VisaoMes[] _meses = [.. Enumerable.Range(1, 12).Select(m => new VisaoMes(m))];
    /// <summary>Espera a pessoa parar de mexer antes de enviar.</summary>
    private readonly DispatcherTimer _enviar = new() { Interval = TimeSpan.FromSeconds(2) };
    private readonly DispatcherTimer _rotina = new() { Interval = TimeSpan.FromMinutes(5) };
    private readonly DispatcherTimer _sumirDesfazer = new() { Interval = TimeSpan.FromSeconds(10) };
    private Action? _desfazer;
    private int _mesPostIt;
    private bool _noDiario;

    /// <summary>A partir desta largura cabem as duas páginas.</summary>
    private const double LarguraDupla = 860;

    private VisaoMes Mes => (VisaoMes)ListaMeses.SelectedItem;
    private IEnumerable<LinhaObjetivo> Linhas => Folha.Children.Cast<LinhaObjetivo>();
    private IEnumerable<LinhaDia> DiasDaFolha => Diario.Children.Cast<LinhaDia>();

    public JanelaPrincipal(Banco banco, Sincronizador sinc)
    {
        (_banco, _sinc) = (banco, sinc);
        InitializeComponent();
        Width = Math.Min(Width, SystemParameters.WorkArea.Width);
        Height = Math.Min(Height, SystemParameters.WorkArea.Height);
        ListaMeses.ItemsSource = _meses;
        ListaMeses.SelectedIndex = DateTime.Now.Year == 2027 ? DateTime.Now.Month - 1 : 0;

        _banco.Mudou += daPessoa => Dispatcher.BeginInvoke(() =>
        {
            Recarregar();
            if (daPessoa) { _enviar.Stop(); _enviar.Start(); }
        });
        _sinc.SituacaoMudou += () => Dispatcher.BeginInvoke(MostrarConta);
        _enviar.Tick += (_, _) => { _enviar.Stop(); Sincronizar(); };
        _rotina.Tick += (_, _) => { Recarregar(); Sincronizar(); };
        _sumirDesfazer.Tick += (_, _) => EsconderDesfazer();
        Loaded += (_, _) => { MostrarConta(); _rotina.Start(); Sincronizar(); };
        SourceInitialized += (_, _) => Tema.PintarBarra(this);
        // o WPF troca os próprios recursos ao receber o mesmo aviso: as cores do caderno vêm depois
        UserPreferenceChangedEventHandler mudouTema = (_, _) => Dispatcher.BeginInvoke(Tema.Aplicar, DispatcherPriority.ApplicationIdle);
        SystemEvents.UserPreferenceChanged += mudouTema;
        Closed += (_, _) => SystemEvents.UserPreferenceChanged -= mudouTema;
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        GuardarTudo();
        base.OnClosing(e);
    }

    public void TrazerParaFrente()
    {
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
    }

    /// <summary>Abre o mês nos objetivos.</summary>
    public void IrPara(int mes)
    {
        ListaMeses.SelectedIndex = Math.Clamp(mes, 1, 12) - 1;
        MostrarPagina(diario: false);
    }

    private async void Sincronizar() => await _sinc.Sincronizar();

    private void GuardarTudo()
    {
        foreach (var l in Linhas.ToList()) l.Guardar();
        foreach (var d in DiasDaFolha.ToList()) d.Guardar();
    }

    // ---------- mostrar ----------

    private void Recarregar()
    {
        var objetivos = _banco.Objetivos();
        var lembretes = _banco.Lembretes();
        foreach (var m in _meses)
            m.Atualizar(objetivos.Count(o => o.Mes == m.Numero), objetivos.Count(o => o.Mes == m.Numero && o.Status == Status.Concluido));
        MontarFolha([.. objetivos.Where(o => o.Mes == Mes.Numero)], lembretes.ToLookup(l => l.ObjetivoId));
        TituloMes.Text = Mes.Nome;
        var dias = _banco.Dias().Where(d => d.Data.Month == Mes.Numero).ToDictionary(d => d.Data, d => d.Texto);
        var hoje = DateOnly.FromDateTime(DateTime.Now);
        foreach (var d in DiasDaFolha) d.Mostrar(dias.GetValueOrDefault(d.Data, ""), hoje);
        ResumoMes.Text = Mes.Resumo + dias.Count switch { 0 => "", 1 => "  ·  1 dia escrito", var n => $"  ·  {n} dias escritos" };

        var avisos = Agenda.Proximos(objetivos, lembretes, DateTime.Now);
        PostIt.Visibility = avisos.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (avisos.Count > 0)
        {
            PostItQuando.Text = Escrever.Quando(avisos[0].Quando);
            PostItTexto.Text = avisos[0].Titulo;
            _mesPostIt = avisos[0].Mes;
        }
        Task.Run(() => Avisos.Reagendar(avisos)).ContinueWith(
            t => System.Diagnostics.Trace.TraceError($"avisos: {t.Exception}"), TaskContinuationOptions.OnlyOnFaulted);
    }

    /// <summary>
    /// Deixa a folha igual ao banco sem recriar as linhas: quem está escrevendo não perde o
    /// cursor quando a sincronização traz mudanças.
    /// </summary>
    private void MontarFolha(List<Objetivo> objetivos, ILookup<Guid, Lembrete> lembretes)
    {
        var existentes = Linhas.Where(l => l.Objetivo is not null).ToDictionary(l => l.Objetivo!.Id);
        var certas = new List<LinhaObjetivo>();
        foreach (var o in objetivos)
        {
            var linha = existentes.GetValueOrDefault(o.Id) ?? new LinhaObjetivo(this, Mes.Numero);
            linha.Mostrar(o, [.. lembretes[o.Id]]);
            certas.Add(linha);
        }
        // linhas em branco no meio, onde a pessoa está para escrever
        foreach (var l in Linhas.Where(l => l.Objetivo is null && l.EmUso && l.DepoisDe is not null))
            if (certas.FindIndex(x => x.Objetivo?.Id == l.DepoisDe) is var i and >= 0) certas.Insert(i + 1, l);
            else l.DepoisDe = null;
        var ultima = Linhas.LastOrDefault(l => l.Objetivo is null && l.DepoisDe is null) ?? new LinhaObjetivo(this, Mes.Numero);
        ultima.Convidar(objetivos.Count == 0 ? $"O que você quer de {Mes.Nome.ToLower()}?" : "Escreva mais um…");
        certas.Add(ultima);

        foreach (var sobra in Linhas.Except(certas).ToList()) Folha.Children.Remove(sobra);
        for (var i = 0; i < certas.Count; i++)
        {
            if (i < Folha.Children.Count && Folha.Children[i] == certas[i]) continue;
            var comFoco = certas[i].IsKeyboardFocusWithin;
            Folha.Children.Remove(certas[i]);
            Folha.Children.Insert(i, certas[i]);
            if (comFoco) certas[i].Focar();
        }
    }

    private void MostrarConta()
    {
        TextoConta.Text = _sinc.Email ?? "Guardado neste computador";
        TextoSituacao.Text = _sinc.Situacao == Situacao.SemConta ? "Entrar para sincronizar" : TextoDa(_sinc);
    }

    public static string TextoDa(Sincronizador s) => s.Situacao switch
    {
        Situacao.SemConta => "Opcional, para sincronizar",
        Situacao.Sincronizando => "Sincronizando…",
        Situacao.SemConexao => "Sem conexão; tenta de novo sozinho",
        Situacao.SessaoEncerrada => "A sessão terminou. Entre de novo",
        Situacao.Erro => s.Detalhe ?? "Erro ao sincronizar",
        _ => s.UltimaVez is { } v ? $"Sincronizado às {v:HH:mm}" : "Conectado",
    };

    private void MudouMes(object _, SelectionChangedEventArgs e)
    {
        // a lista precisa sempre de um mês: desmarcar com Ctrl+clique volta ao anterior
        if (ListaMeses.SelectedItem is null) { ListaMeses.SelectedItem = e.RemovedItems[0]; return; }
        GuardarTudo();
        Folha.Children.Clear();
        Diario.Children.Clear();
        for (var dia = 1; dia <= DateTime.DaysInMonth(2027, Mes.Numero); dia++)
            Diario.Children.Add(new LinhaDia(this, new(2027, Mes.Numero, dia)));
        Tema.Abrir(Mes.Numero);
        Desenho.Source = Folhas.DesenhoDo(Mes.Numero);
        Recarregar();
        Rolagem.ScrollToTop();
        RolagemDiario.ScrollToTop();
        Dispatcher.BeginInvoke(MostrarHoje, DispatcherPriority.Loaded);
    }

    private LinhaDia? Hoje => DiasDaFolha.FirstOrDefault(d => d.Data == DateOnly.FromDateTime(DateTime.Now));

    /// <summary>Deixa o dia de hoje à vista, com os dois anteriores acima dele.</summary>
    private void MostrarHoje()
    {
        if (Hoje is { } h) RolagemDiario.ScrollToVerticalOffset(h.TranslatePoint(default, Diario).Y - 2 * Pauta.Altura);
    }

    // ---------- páginas ----------

    private void MudouLargura(object _, SizeChangedEventArgs e) => AjustarPaginas();

    private void MostrarPagina(bool diario)
    {
        _noDiario = diario;
        AjustarPaginas();
    }

    private void AjustarPaginas()
    {
        var dupla = Paginas.ActualWidth >= LarguraDupla;
        bool verObjetivos = dupla || !_noDiario, verDiario = dupla || _noDiario;
        ColunaObjetivos.Width = new(verObjetivos ? 1 : 0, GridUnitType.Star);
        ColunaDiario.Width = new(verDiario ? 1 : 0, GridUnitType.Star);
        PaginaObjetivos.Visibility = verObjetivos ? Visibility.Visible : Visibility.Collapsed;
        RolagemDiario.Visibility = verDiario ? Visibility.Visible : Visibility.Collapsed;
        Dobra.Visibility = dupla ? Visibility.Visible : Visibility.Collapsed;
        NomeObjetivos.Opacity = verObjetivos ? 1 : 0.5;
        NomeDiario.Opacity = verDiario ? 1 : 0.5;
    }

    private void AbrirObjetivos(object _, RoutedEventArgs e) => MostrarPagina(diario: false);

    private void AbrirDiario(object _, RoutedEventArgs e)
    {
        MostrarPagina(diario: true);
        Dispatcher.BeginInvoke(MostrarHoje, DispatcherPriority.Loaded);
    }

    /// <summary>Abre o dia de hoje para escrever.</summary>
    private void EscreverHoje()
    {
        var agora = DateTime.Now;
        if (agora.Year != 2027) return;
        ListaMeses.SelectedIndex = agora.Month - 1;
        MostrarPagina(diario: true);
        UpdateLayout();
        Hoje?.Focar();
    }

    public void GravarDia(Dia d) => _banco.Escrever(d);

    public bool AndarDia(LinhaDia d, int passo)
    {
        var i = Diario.Children.IndexOf(d) + passo;
        if (i < 0 || i >= Diario.Children.Count) return false;
        ((LinhaDia)Diario.Children[i]).Focar();
        return true;
    }

    /// <summary>O recado no pé da folha; em destaque quando é um lembrete.</summary>
    public void Dizer(string texto, bool destaque)
    {
        Dica.Text = texto;
        Dica.FontWeight = destaque ? FontWeights.SemiBold : FontWeights.Normal;
        Dica.SetResourceReference(TextBlock.ForegroundProperty, destaque ? "Caneta" : "Suave");
        if (destaque) CaixaDica.SetResourceReference(Border.BackgroundProperty, "Mes");
        else CaixaDica.Background = null;
    }

    // ---------- o que as linhas pedem ----------

    public Objetivo Gravar(Objetivo o, IReadOnlyList<Lembrete> lembretes, Guid? depoisDe) => _banco.Salvar(o, lembretes, depoisDe);

    public void MudarStatus(Objetivo o, Status s) => _banco.MudarStatus(o, s);

    public void Mover(LinhaObjetivo l, int passo)
    {
        GuardarTudo();
        _banco.Mover(l.Objetivo!, passo);
    }

    /// <summary>Abre uma linha em branco logo abaixo ou, no fim da folha, vai para a que já existe.</summary>
    public void AbrirDepois(LinhaObjetivo l, string texto = "")
    {
        l.Guardar();
        if (l.Objetivo is null) return;
        Recarregar();
        var i = Folha.Children.IndexOf(l) + 1;
        var proxima = (LinhaObjetivo)Folha.Children[i];
        if (!proxima.EmBranco)
        {
            proxima = new LinhaObjetivo(this, Mes.Numero) { DepoisDe = l.Objetivo.Id };
            Folha.Children.Insert(i, proxima);
        }
        if (texto.Length > 0) proxima.PorTexto(texto);
        proxima.Focar();
    }

    /// <summary>Cria os objetivos colados, na ordem, no lugar da linha em branco ou abaixo da linha escrita.</summary>
    public void Colar(LinhaObjetivo l, List<ItemColado> itens)
    {
        l.Guardar();
        var antes = l.Objetivo?.Id ?? l.DepoisDe;
        var criados = new List<Guid>();
        foreach (var i in itens)
        {
            var o = new Objetivo(Guid.CreateVersion7(), i.Titulo, i.Descricao, Mes.Numero, i.Feito ? Status.Concluido : Status.Pendente, 0);
            criados.Add(_banco.Salvar(o, Frase.Aplicar(null, o, [], DateTime.Now), antes).Id);
            if (antes is not null) antes = o.Id;
        }
        if (criados.Count == 0) return;
        // a linha em branco do meio continua depois do que foi colado
        if (l.Objetivo is null) l.DepoisDe = antes;
        OferecerDesfazer(criados.Count == 1 ? "1 objetivo colado" : $"{criados.Count} objetivos colados", () => criados.ForEach(_banco.Excluir));
    }

    public void Andar(LinhaObjetivo l, int passo)
    {
        var i = Folha.Children.IndexOf(l) + passo;
        if (i >= 0 && i < Folha.Children.Count) ((LinhaObjetivo)Folha.Children[i]).Focar();
    }

    /// <summary>A linha vira detalhe do objetivo de cima. Falso se não há um.</summary>
    public bool VirarDetalhe(LinhaObjetivo l)
    {
        var i = Folha.Children.IndexOf(l);
        if (i <= 0 || (LinhaObjetivo)Folha.Children[i - 1] is not { Objetivo: { } } cima) return false;
        if (l.EmBranco) { cima.EscreverDetalhe(); return true; }

        GuardarTudo();
        if (l.Objetivo is not { } o || cima.Objetivo is not { } dono) return false;
        var detalhes = string.Join("\n", new[] { dono.Descricao, o.Titulo, o.Descricao }.Where(t => t.Length > 0));
        if (detalhes.Length > Objetivo.MaxDescricao) return false;
        var (lembretes, doDono) = (l.Lembretes, cima.Lembretes);
        _banco.Excluir(o.Id);
        _banco.Salvar(dono with { Descricao = detalhes }, doDono);
        OferecerDesfazer("Virou detalhe", () =>
        {
            _banco.Salvar(dono, doDono);
            _banco.Salvar(o, lembretes);
        });
        Folha.Children.Remove(l);
        Recarregar();
        cima.EscreverDetalhe();
        return true;
    }

    /// <summary>Apaga a linha, com opção de desfazer. Com <paramref name="voltar"/>, o cursor vai para a de cima.</summary>
    public void Apagar(LinhaObjetivo l, bool voltar = false)
    {
        var i = Folha.Children.IndexOf(l);
        if (i < 0) return;
        var (antes, objetivo, lembretes) = (l.Antes, l.Objetivo, l.Lembretes);
        if (objetivo is not null)
        {
            // quem apagou o texto letra por letra quer de volta o texto inteiro
            var volta = l.SemTexto && antes?.Objetivo.Id == objetivo.Id ? antes.Value : (objetivo, lembretes);
            _banco.Excluir(objetivo.Id);
            OferecerDesfazer("Linha apagada", () => _banco.Salvar(volta.Item1, volta.Item2));
            Folha.Children.Remove(l);
        }
        else if (l.DepoisDe is not null) Folha.Children.Remove(l);
        if (!voltar) return;
        Recarregar();
        ((LinhaObjetivo)Folha.Children[Math.Clamp(i - 1, 0, Folha.Children.Count - 1)]).Focar();
    }

    /// <summary>A janela com lembretes, mês e situação.</summary>
    public void AbrirObjetivo(LinhaObjetivo l)
    {
        GuardarTudo();
        if (l.Objetivo is not { } antes) return;
        var d = new DialogoObjetivo(antes, l.Lembretes) { Owner = this };
        if (d.ShowDialog() != true) return;
        // um lembrete da frase com outra data deixa de ser dela: passa a aparecer ao lado do texto
        var daFrase = l.Lembretes.FirstOrDefault(x => x.Id == Frase.IdDoLembrete(antes.Id));
        var lembretes = d.Lembretes.Select(x => x.Id == daFrase?.Id && (x.DataHora, x.Repeticao) != (daFrase.DataHora, daFrase.Repeticao)
            ? x with { Id = Guid.CreateVersion7() } : x);
        _banco.Salvar(d.Objetivo, Frase.Aplicar(antes, d.Objetivo, lembretes, DateTime.Now));
        IrPara(d.Objetivo.Mes);
    }

    private void OferecerDesfazer(string texto, Action acao)
    {
        (_desfazer, TextoDesfazer.Text) = (acao, texto);
        CaixaDesfazer.Visibility = Visibility.Visible;
        _sumirDesfazer.Stop();
        _sumirDesfazer.Start();
    }

    private void EsconderDesfazer()
    {
        _sumirDesfazer.Stop();
        _desfazer = null;
        CaixaDesfazer.Visibility = Visibility.Collapsed;
    }

    private void Desfazer(object _, RoutedEventArgs e)
    {
        _desfazer?.Invoke();
        EsconderDesfazer();
    }

    // ---------- janela ----------

    private void Tecla(object _, KeyEventArgs e)
    {
        if (Keyboard.Modifiers != ModifierKeys.Control) return;
        var passo = e.Key switch { Key.PageDown => 1, Key.PageUp => -1, _ => 0 };
        // troca de mês sem sair da página em que se está
        if (passo != 0) ListaMeses.SelectedIndex = (Mes.Numero - 1 + passo + 12) % 12;
        else if (e.Key == Key.D) EscreverHoje();
        else if (e.Key == Key.N)
        {
            MostrarPagina(diario: false);
            UpdateLayout();
            Linhas.Last().Focar();
        }
        else return;
        e.Handled = true;
    }

    /// <summary>Clicar no papel vazio começa a escrever.</summary>
    private void ClicouNaFolha(object _, MouseButtonEventArgs e)
    {
        Linhas.Last().Focar();
        e.Handled = true;
    }

    private void AbrirPostIt(object _, RoutedEventArgs e) => IrPara(_mesPostIt);

    private void AbrirConta(object _, RoutedEventArgs e) => new DialogoConta(_sinc) { Owner = this }.ShowDialog();
}
