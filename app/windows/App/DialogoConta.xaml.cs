using System.Windows;
using System.Windows.Controls;
using Objetivos.Nucleo;

namespace Objetivos.App;

public partial class DialogoConta : Window
{
    private record VisaoAparelho(Guid Id, string Nome, string Detalhe, Visibility VerBotao);

    private readonly Sincronizador _sinc;
    private string _email = "";

    public DialogoConta(Sincronizador sinc)
    {
        _sinc = sinc;
        InitializeComponent();
        SourceInitialized += (_, _) => Tema.PintarBarra(this);
        _sinc.SituacaoMudou += AoMudar;
        Closed += (_, _) => _sinc.SituacaoMudou -= AoMudar;
        Loaded += async (_, _) => await MostrarPasso(_sinc.TemConta ? PassoConta : PassoEmail);
    }

    private void AoMudar() => Dispatcher.BeginInvoke(() => TextoSituacao.Text = JanelaPrincipal.TextoDa(_sinc));

    private async Task MostrarPasso(StackPanel passo)
    {
        foreach (var p in new[] { PassoEmail, PassoCodigo, PassoConta })
            p.Visibility = p == passo ? Visibility.Visible : Visibility.Collapsed;
        BotaoEmail.IsDefault = passo == PassoEmail;
        BotaoCodigo.IsDefault = passo == PassoCodigo;
        if (passo == PassoEmail) CampoEmail.Focus();
        if (passo == PassoCodigo) { CampoCodigo.Clear(); CampoCodigo.Focus(); }
        if (passo != PassoConta) return;
        TextoEmail.Text = _sinc.Email;
        TextoSituacao.Text = JanelaPrincipal.TextoDa(_sinc);
        await Tentar(async () => ListaAparelhos.ItemsSource = (await _sinc.Aparelhos()).Select(a => new VisaoAparelho(a.Id, a.Nome,
            a.Atual ? "Este computador" : $"{a.Plataforma switch { "android" => "Android", "linux" => "Linux", _ => "Windows" }} · usado em {a.UsadoEm.LocalDateTime:dd/MM 'às' HH:mm}",
            a.Atual ? Visibility.Collapsed : Visibility.Visible)).ToList());
    }

    /// <summary>Trava a janela durante a chamada e mostra o erro em palavras.</summary>
    private async Task<bool> Tentar(Func<Task> acao)
    {
        Erro.Text = "";
        IsEnabled = false;
        try
        {
            await acao();
            return true;
        }
        catch (ErroApi e) { Erro.Text = e.Message + "."; }
        catch (Exception e) when (Sincronizador.SemConexao(e)) { Erro.Text = "Sem conexão com o servidor. Tente de novo em instantes."; }
        finally { IsEnabled = true; }
        return false;
    }

    private async void PedirCodigo(object _, RoutedEventArgs e)
    {
        _email = CampoEmail.Text.Trim();
        if (!await Tentar(() => _sinc.PedirCodigo(_email))) { CampoEmail.Focus(); return; }
        TextoCodigo.Text = $"Enviamos um código para {_email}. Ele vale por 10 minutos.";
        await MostrarPasso(PassoCodigo);
    }

    private async void VoltarAoEmail(object _, RoutedEventArgs e)
    {
        Erro.Text = "";
        await MostrarPasso(PassoEmail);
    }

    private async void Entrar(object _, RoutedEventArgs e)
    {
        var codigo = new string([.. CampoCodigo.Text.Where(char.IsAsciiDigit)]);
        if (await Tentar(() => _sinc.Entrar(_email, codigo))) await MostrarPasso(PassoConta);
        else { CampoCodigo.Focus(); CampoCodigo.SelectAll(); }
    }

    private async void SincronizarAgora(object _, RoutedEventArgs e)
    {
        await Tentar(_sinc.Sincronizar);
        await MostrarPasso(_sinc.TemConta ? PassoConta : PassoEmail);
    }

    private async void Desconectar(object origem, RoutedEventArgs e)
    {
        var id = ((VisaoAparelho)((FrameworkElement)origem).DataContext).Id;
        if (await Tentar(() => _sinc.Desconectar(id))) await MostrarPasso(PassoConta);
    }

    private async void Sair(object _, RoutedEventArgs e)
    {
        if (Confirmar("Sair da conta? Os objetivos continuam neste computador.") && await Tentar(_sinc.Sair)) Close();
    }

    private async void ExcluirConta(object _, RoutedEventArgs e)
    {
        if (Confirmar("Excluir a conta e os dados dela no servidor? Não dá para desfazer. Os objetivos continuam nos seus aparelhos.")
            && await Tentar(_sinc.ExcluirConta)) Close();
    }

    private bool Confirmar(string pergunta) =>
        MessageBox.Show(this, pergunta, "Conta", MessageBoxButton.YesNo, MessageBoxImage.Warning, MessageBoxResult.No) == MessageBoxResult.Yes;
}
