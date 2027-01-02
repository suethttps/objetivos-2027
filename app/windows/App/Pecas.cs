using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Objetivos.App;

/// <summary>A folha pautada, com a margem colorida. Cada linha de texto ocupa uma linha da pauta.</summary>
public sealed class Pauta : Decorator
{
    public const double Altura = 34;

    public static readonly DependencyProperty CorProperty = DependencyProperty.Register(nameof(Cor), typeof(Brush), typeof(Pauta),
        new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty CorMargemProperty = DependencyProperty.Register(nameof(CorMargem), typeof(Brush), typeof(Pauta),
        new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));

    public static readonly DependencyProperty MargemProperty = DependencyProperty.Register(nameof(Margem), typeof(double), typeof(Pauta),
        new FrameworkPropertyMetadata(47.0, FrameworkPropertyMetadataOptions.AffectsRender));

    /// <summary>Onde fica o risco da margem.</summary>
    public double Margem { get => (double)GetValue(MargemProperty); set => SetValue(MargemProperty, value); }
    public Brush? Cor { get => (Brush?)GetValue(CorProperty); set => SetValue(CorProperty, value); }
    public Brush? CorMargem { get => (Brush?)GetValue(CorMargemProperty); set => SetValue(CorMargemProperty, value); }

    protected override void OnRender(DrawingContext dc)
    {
        // fundo transparente, e não vazio, para a folha toda receber cliques
        dc.DrawRectangle(Brushes.Transparent, null, new(RenderSize));
        // um pixel do monitor por linha, sem borrar em telas com escala
        var escala = VisualTreeHelper.GetDpi(this).DpiScaleY;
        for (var y = Altura; y < ActualHeight; y += Altura)
            dc.DrawRectangle(Cor, null, new(0, Math.Round(y * escala) / escala - 1 / escala, ActualWidth, Math.Max(1, Math.Round(escala)) / escala));
        dc.PushOpacity(0.7);
        dc.DrawRectangle(CorMargem, null, new(Margem, 0, 2, ActualHeight));
        dc.Pop();
    }
}

/// <summary>A bolinha do objetivo: vazia, pela metade (em andamento) ou riscada (concluído).</summary>
public sealed class Bolinha : CheckBox
{
    /// <summary>Um clique conclui também o que está em andamento.</summary>
    protected override void OnToggle() => SetCurrentValue(IsCheckedProperty, IsChecked != true);
}
