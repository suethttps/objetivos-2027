using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>Um dia do diário: a data na margem e o que a pessoa fez, em quantas linhas quiser.</summary>
public partial class LinhaDia : UserControl
{
    private readonly JanelaPrincipal _folha;
    private readonly DispatcherTimer _guardar = new() { Interval = TimeSpan.FromSeconds(1) };
    private string _guardado = "";
    private bool _sujo, _pondo;

    public DateOnly Data { get; }

    public LinhaDia(JanelaPrincipal folha, DateOnly data)
    {
        (_folha, Data) = (folha, data);
        InitializeComponent();
        Numero.Text = data.Day.ToString();
        Semana.Text = data.ToString("ddd").TrimEnd('.');
        AutomationProperties.SetName(Texto, $"{data:dddd, d 'de' MMMM}");
        _guardar.Tick += (_, _) => Guardar();
    }

    public void Mostrar(string texto, DateOnly hoje)
    {
        _guardado = texto;
        // o que a pessoa está escrevendo não é trocado
        if (!_sujo && Limpo() != texto)
        {
            _pondo = true;
            var cursor = Texto.CaretIndex;
            Texto.Text = texto;
            Texto.CaretIndex = Math.Min(cursor, texto.Length);
            _pondo = false;
        }
        var ehHoje = Data == hoje;
        if (ehHoje) Etiqueta.SetResourceReference(Border.BackgroundProperty, "Mes");
        else Etiqueta.Background = null;
        Numero.SetResourceReference(TextBlock.ForegroundProperty, ehHoje ? "Caneta" : Data > hoje ? "Suave" : "Tinta");
        Semana.SetResourceReference(TextBlock.ForegroundProperty, ehHoje ? "Caneta" : "Suave");
        Convite.Text = ehHoje ? "O que você fez hoje?" : "";
        MostrarConvite();
    }

    private void MostrarConvite() => Convite.Visibility = Texto.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;

    private string Limpo() => Texto.Text.ReplaceLineEndings("\n").Replace("\0", "").TrimEnd();

    public void Guardar()
    {
        _guardar.Stop();
        if (!_sujo) return;
        _sujo = false;
        _guardado = Limpo();
        _folha.GravarDia(new(Data, _guardado));
    }

    public void Focar(bool fim = true)
    {
        Texto.Focus();
        Texto.CaretIndex = fim ? Texto.Text.Length : 0;
    }

    private void Escreveu(object _, TextChangedEventArgs e)
    {
        if (_pondo) return;
        _sujo = Limpo() != _guardado;
        MostrarConvite();
        _guardar.Stop();
        _guardar.Start();
    }

    private void Entrou(object _, KeyboardFocusChangedEventArgs e) =>
        _folha.Dizer($"{Data:dddd, d 'de' MMMM}  ·  Enter: outra linha  ·  setas: mudar de dia  ·  Ctrl+D: hoje", false);

    private void Saiu(object _, KeyboardFocusChangedEventArgs e)
    {
        Guardar();
        _folha.Dizer("", false);
    }

    private void Tecla(object _, KeyEventArgs e)
    {
        if (Keyboard.Modifiers != ModifierKeys.None) return;
        var linha = LinhaObjetivo.LinhaDoCursor(Texto);
        if (e.Key == Key.Up && linha == 0) e.Handled = _folha.AndarDia(this, -1);
        else if (e.Key == Key.Down && linha >= Texto.LineCount - 1) e.Handled = _folha.AndarDia(this, 1);
    }

    private void Clicou(object _, MouseButtonEventArgs e)
    {
        Focar();
        e.Handled = true;
    }
}
