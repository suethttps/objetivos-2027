using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;

namespace Objetivos.App;

/// <summary>As cores do caderno, como recursos do app: papel, tinta e a cor da folha aberta.</summary>
public static partial class Tema
{
    private static int _mes = 1;

    public static void Abrir(int mes) { _mes = mes; Aplicar(); }

    /// <summary>Refaz as cores conforme o tema claro, escuro ou de alto contraste do Windows.</summary>
    public static void Aplicar()
    {
        var escuro = Application.Current.TryFindResource("TextFillColorPrimaryBrush") is SolidColorBrush { Color: var c } && c.R > 128;
        var mes = Folhas.CorDo(_mes);
        var papel = Folhas.Cor(escuro ? "#232225" : "#FFFFFF");
        Por("Mes", mes);
        Por("Caneta", Folhas.Caneta);
        if (SystemParameters.HighContrast)
        {
            Por("Papel", SystemColors.WindowColor);
            Por("Lateral", SystemColors.WindowColor);
            Por("Tinta", SystemColors.WindowTextColor);
            Por("Suave", SystemColors.WindowTextColor);
            Por("Linha", SystemColors.WindowTextColor);
            Por("Grifo", SystemColors.WindowColor);
        }
        else
        {
            Por("Papel", papel);
            Por("Lateral", Folhas.Cor(escuro ? "#1A191C" : "#F1EFEA"));
            Por("Tinta", Folhas.Cor(escuro ? "#F3F0EA" : "#211E1A"));
            Por("Suave", Folhas.Cor(escuro ? "#AAA49A" : "#6A645B"));
            Por("Linha", Folhas.Cor(escuro ? "#323036" : "#E4ECF3"));
            Por("Grifo", Misturar(mes, papel, escuro ? 0.38 : 0.62));
        }
        // os botões principais das janelas de conta e de objetivo
        foreach (var nome in new[] { "AccentButtonBackground", "AccentButtonBackgroundPointerOver", "AccentButtonBackgroundPressed" }) Por(nome, mes);
        foreach (var nome in new[] { "AccentButtonForeground", "AccentButtonForegroundPointerOver", "AccentButtonForegroundPressed" }) Por(nome, Folhas.Caneta);
        foreach (Window w in Application.Current.Windows) PintarBarra(w);
    }

    private static void Por(string nome, Color cor)
    {
        var b = new SolidColorBrush(cor);
        b.Freeze();
        Application.Current.Resources[nome] = b;
    }

    private static Color Misturar(Color a, Color b, double quanto)
    {
        byte M(byte x, byte y) => (byte)(x * quanto + y * (1 - quanto));
        return Color.FromRgb(M(a.R, b.R), M(a.G, b.G), M(a.B, b.B));
    }

    /// <summary>A barra de título fica da cor da lateral. Só existe no Windows 11; antes dele, nada muda.</summary>
    public static void PintarBarra(Window w)
    {
        if (SystemParameters.HighContrast || new WindowInteropHelper(w).Handle is var h && h == 0) return;
        var c = ((SolidColorBrush)Application.Current.Resources["Lateral"]).Color;
        var cor = c.R | c.G << 8 | c.B << 16;
        _ = DwmSetWindowAttribute(h, 35 /* DWMWA_CAPTION_COLOR */, ref cor, sizeof(int));
    }

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmSetWindowAttribute(nint janela, int atributo, ref int valor, int tamanho);
}
