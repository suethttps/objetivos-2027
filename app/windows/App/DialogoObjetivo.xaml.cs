using System.Collections.ObjectModel;
using System.Windows;
using Objetivos.Nucleo;

namespace Objetivos.App;

public partial class DialogoObjetivo : Window
{
    private readonly ObservableCollection<EdicaoLembrete> _lembretes;

    public Objetivo Objetivo { get; private set; }
    public List<Lembrete> Lembretes { get; private set; } = [];

    public DialogoObjetivo(Objetivo o, IReadOnlyList<Lembrete> lembretes)
    {
        Objetivo = o;
        InitializeComponent();
        Title = o.Titulo.Length == 0 ? "Novo objetivo" : "Editar objetivo";
        CampoTitulo.MaxLength = Objetivo.MaxTitulo;
        CampoDescricao.MaxLength = Objetivo.MaxDescricao;
        CampoTitulo.Text = o.Titulo;
        CampoDescricao.Text = o.Descricao;
        CampoMes.ItemsSource = Meses.Nomes;
        CampoMes.SelectedIndex = o.Mes - 1;
        CampoStatus.ItemsSource = Escrever.NomesStatus;
        CampoStatus.SelectedIndex = (int)o.Status;
        ListaLembretes.ItemsSource = _lembretes = new(lembretes.Select(EdicaoLembrete.De));
        SourceInitialized += (_, _) => Tema.PintarBarra(this);
        Loaded += (_, _) =>
        {
            CampoTitulo.Focus();
            if (!Avisos.Permitidos) AvisoDesligado.Visibility = Visibility.Visible;
        };
    }

    private void Adicionar(object _, RoutedEventArgs e)
    {
        // sugere o primeiro dia do mês do objetivo ou, se já passou, amanhã
        var inicio = new DateTime(2027, CampoMes.SelectedIndex + 1, 1);
        _lembretes.Add(new() { Data = inicio > DateTime.Today ? inicio : DateTime.Today.AddDays(1) });
    }

    private void Remover(object origem, RoutedEventArgs e) =>
        _lembretes.Remove((EdicaoLembrete)((FrameworkElement)origem).DataContext);

    private void MudouTitulo(object _, RoutedEventArgs e) => Erro.Text = "";

    private void Salvar(object _, RoutedEventArgs e)
    {
        // com Enter o foco continua no campo: tirá-lo dali confirma a data digitada
        BotaoSalvar.Focus();
        var titulo = CampoTitulo.Text.Trim();
        if (titulo.Length == 0)
        {
            Erro.Text = "Escreva o objetivo.";
            CampoTitulo.Focus();
            return;
        }
        var lidos = _lembretes.Select(l => l.Ler()).ToList();
        if (lidos.Contains(null))
        {
            Erro.Text = "Confira a data e a hora dos lembretes. A hora é como 09:00.";
            return;
        }
        Objetivo = Objetivo with
        {
            Titulo = titulo,
            Descricao = CampoDescricao.Text.Trim(),
            Mes = CampoMes.SelectedIndex + 1,
            Status = (Status)CampoStatus.SelectedIndex,
        };
        Lembretes = [.. lidos.Select(l => l! with { ObjetivoId = Objetivo.Id })];
        DialogResult = true;
    }
}
