using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>
/// Uma linha da folha: o objetivo e os detalhes dele, escritos no próprio lugar. Sem
/// <see cref="Objetivo"/>, é uma linha em branco à espera de texto.
/// </summary>
public partial class LinhaObjetivo : UserControl
{
    private readonly JanelaPrincipal _folha;
    private readonly int _mes;
    /// <summary>Guarda o que foi escrito pouco depois da última tecla.</summary>
    private readonly DispatcherTimer _guardar = new() { Interval = TimeSpan.FromSeconds(1) };
    private bool _sujo, _pondo;

    public Objetivo? Objetivo { get; private set; }
    public IReadOnlyList<Lembrete> Lembretes { get; private set; } = [];
    /// <summary>Como estava quando a pessoa começou a mexer, para desfazer.</summary>
    public (Objetivo Objetivo, IReadOnlyList<Lembrete> Lembretes)? Antes { get; private set; }
    /// <summary>Onde uma linha em branco entra; nulo é o fim da folha.</summary>
    public Guid? DepoisDe { get; set; }

    public bool SemTexto => Titulo.Text.Trim().Length == 0;
    public bool EmBranco => Objetivo is null && SemTexto;
    public bool EmUso => _sujo || Titulo.IsKeyboardFocused || Detalhes.IsKeyboardFocused;

    public LinhaObjetivo(JanelaPrincipal folha, int mes)
    {
        (_folha, _mes) = (folha, mes);
        InitializeComponent();
        Titulo.MaxLength = Objetivo.MaxTitulo;
        Detalhes.MaxLength = Objetivo.MaxDescricao;
        DataObject.AddPastingHandler(Titulo, Colou);
        _guardar.Tick += (_, _) => Guardar();
        MouseEnter += (_, _) => MostrarBotoes();
        MouseLeave += (_, _) => MostrarBotoes();
        IsKeyboardFocusWithinChanged += (_, _) => MostrarBotoes();
        Pintar();
    }

    // ---------- mostrar ----------

    /// <summary>Recebe o que está no banco. O texto que a pessoa está escrevendo não é trocado.</summary>
    public void Mostrar(Objetivo o, IReadOnlyList<Lembrete> lembretes)
    {
        var riscouAgora = Objetivo is { Status: not Status.Concluido } && o.Status == Status.Concluido;
        (Objetivo, Lembretes, DepoisDe) = (o, lembretes, null);
        // um espaço ou uma linha vazia no fim ainda não é mudança: fica como está enquanto se escreve
        if (!_sujo && (!EmUso || Mudou())) PorTextos(o.Titulo, o.Descricao);
        Pintar();
        if (riscouAgora && SystemParameters.ClientAreaAnimation) AnimarRisco();
    }

    public void Convidar(string texto) => Convite.Text = texto;

    private void PorTextos(string titulo, string detalhes)
    {
        _pondo = true;
        foreach (var (campo, texto) in new[] { (Titulo, titulo), (Detalhes, detalhes) })
        {
            if (campo.Text == texto) continue;
            var cursor = campo.CaretIndex;
            campo.Text = texto;
            campo.CaretIndex = Math.Min(cursor, texto.Length);
        }
        _pondo = false;
    }

    private void Pintar()
    {
        var texto = Titulo.Text;
        var feito = Objetivo?.Status == Status.Concluido;
        var escrevendo = Titulo.IsKeyboardFocused;
        Titulo.Opacity = escrevendo ? 1 : 0;
        Convite.Visibility = texto.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        Lido.Visibility = escrevendo || feito ? Visibility.Collapsed : Visibility.Visible;
        Riscado.Visibility = !escrevendo && feito ? Visibility.Visible : Visibility.Collapsed;

        var daFrase = Objetivo is null ? null : Lembretes.FirstOrDefault(l => l.Id == Frase.IdDoLembrete(Objetivo.Id));
        Lido.Inlines.Clear();
        if (daFrase is { Ativo: true } && Frase.Ler(texto, _mes, DateTime.Now) is { } f)
        {
            Lido.Inlines.Add(new Run(texto[..f.Inicio]));
            var data = new Run(f.Texto);
            data.SetResourceReference(TextElement.BackgroundProperty, "Grifo");
            Lido.Inlines.Add(data);
            Lido.Inlines.Add(new Run(texto[(f.Inicio + f.Texto.Length)..]));
        }
        else Lido.Inlines.Add(new Run(texto));
        Riscado.Text = texto;

        Marca.Visibility = Objetivo is null ? Visibility.Hidden : Visibility.Visible;
        Marca.IsChecked = feito ? true : Objetivo?.Status == Status.EmAndamento ? null : false;
        System.Windows.Automation.AutomationProperties.SetName(Marca, texto);
        Detalhes.Visibility = Detalhes.Text.Length > 0 || Detalhes.IsKeyboardFocused ? Visibility.Visible : Visibility.Collapsed;
        Comecei.Header = Objetivo?.Status == Status.EmAndamento ? "Ainda não comecei" : "Comecei";
        Comecei.IsEnabled = !feito;

        // a data escrita já aparece grifada; aqui vão os outros lembretes
        var outro = feito ? null : Lembretes.Where(l => l.Ativo && l.Id != daFrase?.Id)
            .SelectMany(l => Agenda.Ocorrencias(l, DateTime.Now).Take(1)).Order().Select(d => (DateTime?)d).FirstOrDefault();
        Sino.Text = outro is { } q ? $"{q:d MMM, HH:mm}" : "";
        Sino.ToolTip = outro is { } r ? "Vou lembrar " + Escrever.Quando(r) : null;
        MostrarBotoes();
    }

    private void MostrarBotoes()
    {
        var perto = Objetivo is not null && (IsMouseOver || IsKeyboardFocusWithin);
        // transparente, e não escondido: o teclado e o leitor de tela continuam chegando
        Mais.Opacity = perto ? 1 : 0;
        Mais.Visibility = Objetivo is null ? Visibility.Collapsed : Visibility.Visible;
    }

    /// <summary>O risco corre da esquerda para a direita, por cima do texto.</summary>
    private void AnimarRisco()
    {
        if (Titulo.IsKeyboardFocused) return;
        UpdateLayout();
        var fim = new Rect(0, 0, Riscado.ActualWidth + 4, Riscado.ActualHeight);
        var corte = new RectangleGeometry(fim);
        Lido.Visibility = Visibility.Visible;
        Riscado.Clip = corte;
        var anima = new RectAnimation(new Rect(0, 0, 0, fim.Height), fim, TimeSpan.FromMilliseconds(320)) { EasingFunction = new QuadraticEase() };
        anima.Completed += (_, _) => { Riscado.Clip = null; Pintar(); };
        corte.BeginAnimation(RectangleGeometry.RectProperty, anima);
    }

    private void MostrarDica()
    {
        var agora = DateTime.Now;
        if (Detalhes.IsKeyboardFocused) { _folha.Dizer("Enter em uma linha vazia: novo objetivo  ·  Shift+Tab: vira objetivo", false); return; }
        if (Frase.Ler(Titulo.Text, _mes, agora) is not { } f)
        {
            _folha.Dizer("Enter: outra linha  ·  Tab: detalhe  ·  Ctrl+Enter: riscar  ·  “todo domingo 18h” vira lembrete", false);
            return;
        }
        // o que já está guardado vale mais que a conta refeita: "amanhã" é do dia em que foi escrito
        var previstos = Frase.Aplicar(Objetivo, Novo(), Lembretes, agora);
        var l = previstos.FirstOrDefault(x => x.Id == Frase.IdDoLembrete(Objetivo?.Id ?? Guid.Empty));
        var quando = l is null ? null : Agenda.Ocorrencias(l, agora).Select(d => (DateTime?)d).FirstOrDefault() ?? (l.DataHora > agora ? l.DataHora : null);
        if (quando is { } q)
            _folha.Dizer((Avisos.Permitidos ? "Vou lembrar " : "Ligue as notificações no Windows para eu lembrar ") + Escrever.Quando(q) + Escrever.Repete(l!.Repeticao), true);
        else _folha.Dizer(f.Quando <= agora ? "Essa data já passou, então não vou lembrar" : "Sem lembrete para essa data", false);
    }

    // ---------- guardar ----------

    private Objetivo Novo() => (Objetivo ?? new Objetivo(Guid.Empty, "", "", _mes, Status.Pendente, 0)) with
    {
        Titulo = Titulo.Text.Trim(),
        Descricao = Detalhes.Text.ReplaceLineEndings("\n").TrimEnd(),
    };

    private bool Mudou() => Novo() is var n && (n.Titulo, n.Descricao) != (Objetivo?.Titulo ?? "", Objetivo?.Descricao.ReplaceLineEndings("\n").TrimEnd() ?? "");

    /// <summary>Grava o que foi escrito. Uma linha sem texto fica como estava no banco.</summary>
    public void Guardar()
    {
        _guardar.Stop();
        if (!_sujo) return;
        var novo = Novo();
        if (novo.Titulo.Length == 0) return;
        if (Objetivo is null) novo = novo with { Id = Guid.CreateVersion7() };
        var lembretes = Frase.Aplicar(Objetivo, novo, Lembretes, DateTime.Now);
        _sujo = false;
        (Objetivo, Lembretes) = (_folha.Gravar(novo, lembretes, DepoisDe), lembretes);
        Pintar();
    }

    private void Escreveu(object _, TextChangedEventArgs e)
    {
        if (_pondo) return;
        _sujo = Mudou();
        Convite.Visibility = Titulo.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        _guardar.Stop();
        _guardar.Start();
        MostrarDica();
    }

    private void EntrouNoTitulo(object _, KeyboardFocusChangedEventArgs e) => Entrou();
    private void EntrouNosDetalhes(object _, KeyboardFocusChangedEventArgs e) => Entrou();

    private void Entrou()
    {
        if (!_sujo) Antes = Objetivo is null ? null : (Objetivo, Lembretes);
        Pintar();
        MostrarDica();
    }

    private void SaiuDoTitulo(object _, KeyboardFocusChangedEventArgs e)
    {
        Saiu();
        // apagar o texto todo apaga o objetivo; trocar de programa ou abrir o menu Colar, não
        if (Titulo.Text.Trim().Length > 0 || e.NewFocus is null or MenuItem or System.Windows.Controls.ContextMenu || ReferenceEquals(e.NewFocus, Detalhes)) return;
        Dispatcher.BeginInvoke(() => { if (!Titulo.IsKeyboardFocused) _folha.Apagar(this); });
    }

    private void SaiuDosDetalhes(object _, KeyboardFocusChangedEventArgs e) => Saiu();

    private void Saiu()
    {
        Guardar();
        Pintar();
        _folha.Dizer("", false);
    }

    // ---------- teclado ----------

    private static bool Ctrl => Keyboard.Modifiers.HasFlag(ModifierKeys.Control);
    private static bool Shift => Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);

    private void TeclaNoTitulo(object _, KeyEventArgs e)
    {
        e.Handled = true;
        if (e.Key == Key.Enter && Ctrl) Alternar();
        else if (e.Key == Key.Enter) _folha.AbrirDepois(this);
        else if (e.Key == Key.Tab && !Shift && !Ctrl && _folha.VirarDetalhe(this)) { }
        else if (e.Key == Key.Back && Titulo.Text.Length == 0) _folha.Apagar(this, voltar: true);
        else if (e.Key == Key.Delete && Ctrl && Shift) _folha.Apagar(this, voltar: true);
        else if (e.Key == Key.E && Ctrl) _folha.AbrirObjetivo(this);
        else if (e.Key == Key.Up && !Ctrl && !Shift && LinhaDoCursor(Titulo) == 0) _folha.Andar(this, -1);
        else if (e.Key == Key.Down && !Ctrl && !Shift && LinhaDoCursor(Titulo) >= Titulo.LineCount - 1)
        {
            if (Detalhes.Visibility == Visibility.Visible) Focar(Detalhes, false);
            else _folha.Andar(this, 1);
        }
        else e.Handled = false;
    }

    private void TeclaNosDetalhes(object _, KeyEventArgs e)
    {
        var linha = LinhaDoCursor(Detalhes);
        var ultima = linha >= Detalhes.LineCount - 1;
        e.Handled = true;
        if (e.Key == Key.Enter && !Ctrl && Detalhes.Text[(Detalhes.Text.LastIndexOf('\n') + 1)..].Trim().Length == 0
            && Detalhes.CaretIndex > Detalhes.Text.LastIndexOf('\n'))
        {
            Detalhes.Text = Detalhes.Text.TrimEnd();
            _folha.AbrirDepois(this);
        }
        else if (e.Key == Key.Enter && Ctrl) Alternar();
        else if (e.Key == Key.Back && Detalhes.Text.Length == 0) Focar();
        else if (e.Key == Key.Up && !Shift && linha == 0) Focar();
        else if (e.Key == Key.Down && !Shift && ultima) _folha.Andar(this, 1);
        else if (e.Key == Key.Tab && Shift) VirarObjetivo();
        else if (e.Key == Key.E && Ctrl) _folha.AbrirObjetivo(this);
        else e.Handled = false;
    }

    public static int LinhaDoCursor(TextBox t) =>
        // depois da última quebra de linha, o WPF responde a linha anterior
        t.CaretIndex == t.Text.Length && t.Text.EndsWith('\n') ? t.LineCount - 1 : Math.Max(0, t.GetLineIndexFromCharacterIndex(t.CaretIndex));

    public void Focar(bool fim = true) => Focar(Titulo, fim);

    private static void Focar(TextBox t, bool fim)
    {
        t.Visibility = Visibility.Visible;
        t.UpdateLayout();
        t.Focus();
        t.CaretIndex = fim ? t.Text.Length : 0;
    }

    /// <summary>Abre uma linha de detalhe no fim, pronta para escrever.</summary>
    public void EscreverDetalhe()
    {
        Focar(Detalhes, true);
        if (Detalhes.Text.Length > 0 && !Detalhes.Text.EndsWith('\n')) Detalhes.AppendText("\n");
        Detalhes.CaretIndex = Detalhes.Text.Length;
    }

    /// <summary>A linha de detalhe onde está o cursor vira um objetivo logo abaixo.</summary>
    private void VirarObjetivo()
    {
        var linhas = Detalhes.Text.ReplaceLineEndings("\n").Split('\n').ToList();
        var qual = Detalhes.Text[..Detalhes.CaretIndex].Count(c => c == '\n');
        var texto = linhas[qual].Trim();
        if (texto.Length > Objetivo.MaxTitulo) return;
        linhas.RemoveAt(qual);
        Detalhes.Text = string.Join("\n", linhas);
        _folha.AbrirDepois(this, texto);
    }

    /// <summary>Colar várias linhas cria um objetivo para cada uma.</summary>
    private void Colou(object _, DataObjectPastingEventArgs e)
    {
        if (e.DataObject.GetData(DataFormats.UnicodeText) is not string texto) return;
        // uma linha só entra no texto, como em qualquer campo
        var umaLinha = !texto.Trim().Contains('\n');
        if (umaLinha && (!SemTexto || texto.Trim().Length <= Objetivo.MaxTitulo)) return;
        e.CancelCommand();
        _folha.Colar(this, Colagem.Ler(texto));
    }

    /// <summary>Texto posto por outra linha, ainda por gravar.</summary>
    public void PorTexto(string texto) => Titulo.Text = texto;

    // ---------- ações ----------

    private void Marcou(object _, RoutedEventArgs e)
    {
        // Pintar também mexe na bolinha; só vale quando difere do que está guardado
        if (Objetivo is null || Marca.IsChecked is not { } feito || feito == (Objetivo.Status == Status.Concluido)) return;
        Mudar(feito ? Status.Concluido : Status.Pendente);
    }

    private void Alternar()
    {
        Guardar();
        if (Objetivo is not null) Mudar(Objetivo.Status == Status.Concluido ? Status.Pendente : Status.Concluido);
    }

    private void Comecar(object _, RoutedEventArgs e) =>
        Mudar(Objetivo!.Status == Status.EmAndamento ? Status.Pendente : Status.EmAndamento);

    private void Mudar(Status s)
    {
        Guardar();
        _folha.MudarStatus(Objetivo!, s);
    }

    private void AbrirMenu(object _, RoutedEventArgs e)
    {
        Mais.ContextMenu.PlacementTarget = Mais;
        Mais.ContextMenu.Placement = PlacementMode.Bottom;
        Mais.ContextMenu.IsOpen = true;
    }

    private void Abrir(object _, RoutedEventArgs e) => _folha.AbrirObjetivo(this);
    private void Subir(object _, RoutedEventArgs e) => _folha.Mover(this, -1);
    private void Descer(object _, RoutedEventArgs e) => _folha.Mover(this, 1);
    private void Apagar(object _, RoutedEventArgs e) => _folha.Apagar(this);
}
