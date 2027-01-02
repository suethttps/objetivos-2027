using System.Globalization;
using Microsoft.Toolkit.Uwp.Notifications;
using Objetivos.Nucleo;
using Windows.UI.Notifications;

namespace Objetivos.App;

/// <summary>Deixa os avisos agendados no próprio Windows, que os mostra mesmo com o app fechado.</summary>
public static class Avisos
{
    private static readonly Lock Trava = new();
    private static List<Aviso>? _agendados;

    public static bool Permitidos => ToastNotificationManagerCompat.CreateToastNotifier().Setting == NotificationSetting.Enabled;

    public static void Reagendar(List<Aviso> avisos)
    {
        lock (Trava)
        {
            if (_agendados is not null && _agendados.SequenceEqual(avisos)) return;
            var windows = ToastNotificationManagerCompat.CreateToastNotifier();
            foreach (var antigo in windows.GetScheduledToastNotifications()) windows.RemoveFromSchedule(antigo);
            foreach (var a in avisos)
            {
                var xml = new ToastContentBuilder()
                    .AddArgument("mes", a.Mes.ToString(CultureInfo.InvariantCulture))
                    .AddText(a.Titulo)
                    .AddText($"Objetivo de {Meses.Nome(a.Mes).ToLower()}")
                    .GetXml();
                // o Windows recusa horários que já passaram
                if (a.Quando > DateTime.Now.AddSeconds(1))
                    windows.AddToSchedule(new ScheduledToastNotification(xml, new DateTimeOffset(a.Quando)));
            }
            _agendados = avisos;
        }
    }
}

public static class Meses
{
    private static readonly TextInfo Texto = CultureInfo.GetCultureInfo("pt-BR").TextInfo;
    public static string Nome(int mes) => Texto.ToTitleCase(CultureInfo.GetCultureInfo("pt-BR").DateTimeFormat.GetMonthName(mes));
    public static string[] Nomes { get; } = [.. Enumerable.Range(1, 12).Select(Nome)];
}
