using System.Globalization;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Windows;
using System.Windows.Markup;
using Microsoft.Toolkit.Uwp.Notifications;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>
/// Opções: <c>--dados PASTA</c> usa outra pasta de dados (e outra conta); <c>--desinstalar</c>
/// cancela os avisos agendados e sai.
/// </summary>
public partial class App : Application
{
#if DEBUG
    private const string Api = "http://localhost:8080"; // a API desta máquina
#else
    private const string Api = "https://api-objetivos.customshop.com.br";
#endif

    private EventWaitHandle? _jaAberto;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        if (e.Args.Contains("--desinstalar"))
        {
            ToastNotificationManagerCompat.Uninstall();
            Shutdown();
            return;
        }

        var pasta = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Objetivos2027");
        var perfil = "Objetivos2027";
        if (Array.IndexOf(e.Args, "--dados") is var i and >= 0 && i + 1 < e.Args.Length)
        {
            pasta = Path.GetFullPath(e.Args[i + 1]);
            perfil += "-" + Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(pasta.ToUpperInvariant())))[..8];
        }

        // uma janela por pasta de dados: abrir de novo traz a que já existe
        _jaAberto = new EventWaitHandle(false, EventResetMode.AutoReset, perfil, out var primeira);
        if (!primeira)
        {
            _jaAberto.Set();
            Shutdown();
            return;
        }

        var ptBr = CultureInfo.GetCultureInfo("pt-BR");
        CultureInfo.DefaultThreadCurrentCulture = CultureInfo.CurrentCulture = ptBr;
        CultureInfo.DefaultThreadCurrentUICulture = CultureInfo.CurrentUICulture = ptBr;
        FrameworkElement.LanguageProperty.OverrideMetadata(typeof(FrameworkElement),
            new FrameworkPropertyMetadata(XmlLanguage.GetLanguage(ptBr.Name)));

        DispatcherUnhandledException += (_, erro) =>
        {
            MessageBox.Show($"Algo deu errado: {erro.Exception.Message}", "Objetivos 2027", MessageBoxButton.OK, MessageBoxImage.Error);
            erro.Handled = true;
        };

        Directory.CreateDirectory(pasta);
        var banco = new Banco(Path.Combine(pasta, "objetivos.db"));
        var api = new ClienteApi(new Uri(Environment.GetEnvironmentVariable("OBJETIVOS_API") ?? Api));
        var sinc = new Sincronizador(banco, api, new CofreWindows(perfil), Environment.MachineName is { Length: <= 60 } nome ? nome : "Windows");
        var janela = new JanelaPrincipal(banco, sinc);
        MainWindow = janela;

        ThreadPool.RegisterWaitForSingleObject(_jaAberto, (_, _) => Dispatcher.Invoke(janela.TrazerParaFrente), null, -1, false);
        // clique em um aviso, com o app aberto ou fechado
        ToastNotificationManagerCompat.OnActivated += aviso => Dispatcher.Invoke(() =>
        {
            janela.TrazerParaFrente();
            if (ToastArguments.Parse(aviso.Argument).TryGetValue("mes", out var mes)) janela.IrPara(int.Parse(mes));
        });
        janela.Show();
    }
}
