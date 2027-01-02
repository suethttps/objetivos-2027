using System.Globalization;
using System.Windows;
using System.Windows.Media;

namespace Objetivos.App;

/// <summary>A cor e o desenho da folha de cada mês, feitos a caneta numa área de 260 por 148.</summary>
public static class Folhas
{
    public static readonly Color Caneta = Cor("#211E1A");

    private static readonly string[] Cores =
        ["#FFCF4A", "#FF8FAB", "#8CC7F0", "#E8B27A", "#B9D36C", "#FF9466", "#9DB4F5", "#C9A7EF", "#7FD6A4", "#FFB0D0", "#7ED3D1", "#FF9C94"];

    public static Color CorDo(int mes) => Cor(Cores[mes - 1]);

    public static Color Cor(string hex) => (Color)ColorConverter.ConvertFromString(hex);

    private sealed class Papel
    {
        private static readonly Brush Tinta = Fixo(new SolidColorBrush(Caneta));
        private static readonly Brush Claro = Fixo(new SolidColorBrush(Cor("#88FFFFFF")));
        private static readonly Pen Ponta = Fixo(new Pen(Tinta, 3) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round, LineJoin = PenLineJoin.Round });
        public DrawingGroup Desenho { get; } = new();

        private static T Fixo<T>(T f) where T : Freezable { f.Freeze(); return f; }

        private void Por(Geometry g, bool cheio, double graus = 0, double cx = 0, double cy = 0)
        {
            if (graus != 0) { g = g.Clone(); g.Transform = new RotateTransform(graus, cx, cy); }
            Desenho.Children.Add(new GeometryDrawing(cheio ? Claro : null, Ponta, g));
        }

        public void Traco(FormattableString d, double graus = 0, double cx = 0, double cy = 0) =>
            Por(Geometry.Parse(d.ToString(CultureInfo.InvariantCulture)), false, graus, cx, cy);

        public void Forma(FormattableString d) => Por(Geometry.Parse(d.ToString(CultureInfo.InvariantCulture)), true);

        public void Oval(double x, double y, double rx, double ry, bool cheio = true, double graus = 0, double cx = 0, double cy = 0) =>
            Por(new EllipseGeometry(new Point(x, y), rx, ry), cheio, graus, cx, cy);
    }

    public static DrawingImage DesenhoDo(int mes)
    {
        var p = new Papel();
        // mantém o tamanho da área, seja qual for o desenho
        p.Desenho.Children.Add(new GeometryDrawing(Brushes.Transparent, null, new RectangleGeometry(new(0, 0, 260, 148))));
        Desenhos[mes - 1](p);
        p.Desenho.ClipGeometry = new RectangleGeometry(new(0, 0, 260, 148));
        p.Desenho.Freeze();
        return new DrawingImage(p.Desenho);
    }

    private static readonly Action<Papel>[] Desenhos =
    [
        p => // sol e mar
        {
            p.Oval(170, 78, 30, 30);
            for (var i = 0; i < 12; i++) if (i is < 5 or > 7) p.Traco($"M170 34v-14", i * 30, 170, 78);
            p.Traco($"M20 128q18 -14 36 0t36 0 36 0 36 0 36 0 36 0");
        },
        p => // máscara, serpentina e confete
        {
            for (var i = 0; i < 22; i++) p.Traco($"M{20 + i * 53 % 230} {14 + i * 37 % 120}l{(i % 2 == 1 ? 7 : -5)} {(i % 3 == 0 ? -7 : 6)}");
            p.Traco($"M150 20q40 18 0 36t0 36 0 36");
            p.Forma($"M62 62q34 -16 68 0 2 36 -20 34 -10 -2 -14 -12 -4 10 -14 12 -22 2 -20 -34z");
            p.Traco($"M76 74q8 -7 14 0M102 74q8 -7 14 0");
        },
        p => // nuvem com chuva
        {
            p.Forma($"M100 66q-22 0 -20 -20 4 -16 22 -14 10 -20 32 -14 16 4 18 18 24 -4 26 14 0 16 -18 16z");
            for (var i = 0; i < 8; i++) p.Traco($"M{88 + i * 13} {82 + i % 3 * 9}l-7 20");
            p.Traco($"M70 134h40M130 134h70");
        },
        p => // folhas de outono
        {
            p.Forma($"M90 118q-16 -70 76 -92 14 84 -76 92z");
            p.Traco($"M76 134q36 -58 72 -90M108 92l-4 -28M122 76l30 -4M104 98l34 -2");
            p.Traco($"M196 96q16 -4 22 10 -16 6 -22 -10z");
        },
        p => // café quente
        {
            p.Forma($"M96 66h72v34q0 24 -24 24h-24q-24 0 -24 -24z");
            p.Traco($"M168 74q22 -2 20 16t-24 16M80 134h104M116 52q-8 -10 0 -18t0 -18M140 52q-8 -10 0 -18t0 -18");
        },
        p => // bandeirinhas
        {
            p.Traco($"M10 26q120 44 244 0M10 82q120 44 244 0");
            int[] queda = [0, 5, 8, 8, 5, 0];
            for (var i = 0; i < 6; i++)
            {
                p.Forma($"M{30 + i * 36} {35 + queda[i]}v32l11 -9 11 9v-32z");
                p.Traco($"M{30 + i * 36} {91 + queda[i]}v30l11 -9 11 9v-30z");
            }
        },
        p => // lua e estrelas
        {
            p.Forma($"M176 24q-44 12 -34 54 12 38 54 28 -22 26 -56 12 -36 -18 -28 -58 12 -38 64 -36z");
            int[] x = [40, 70, 212, 232, 54], y = [40, 92, 40, 84, 128];
            for (var i = 0; i < 5; i++) p.Traco($"M{x[i]} {y[i]}v12m-6 -6h12");
        },
        p => // pipa
        {
            p.Forma($"M168 14l42 42 -58 46 -26 -62z");
            p.Traco($"M168 14l-16 88M126 40l84 16M152 102q-20 10 -10 22t-22 12 -60 -12M118 130l-8 -8M92 134l4 -10");
            p.Traco($"M30 44q20 -10 36 0M22 64q16 -8 28 0");
        },
        p => // flores
        {
            for (var i = 0; i < 6; i++) p.Oval(160, 34, 12, 18, true, i * 60, 160, 60);
            p.Oval(160, 60, 9, 9, false);
            p.Traco($"M160 96q4 24 -6 52M156 124q-28 2 -32 -20 26 -2 32 20M158 116q24 -2 28 -18 -22 -2 -28 18");
            p.Traco($"M70 148q4 -24 0 -44m-10 0h20l-4 -16 -6 8 -6 -8z");
        },
        p => // balões de coração
        {
            p.Forma($"M150 84q-36 -24 -34 -44 6 -22 34 -4 28 -18 34 4 2 20 -34 44z");
            p.Traco($"M150 84q-4 30 -40 50M60 96q-18 -12 -17 -22 3 -11 17 -2 14 -9 17 2 1 10 -17 22zM60 96q10 20 50 38M104 134h30");
        },
        p => // livro aberto
        {
            p.Forma($"M70 40h60q14 0 20 10 6 -10 20 -10h44v76h-46q-12 0 -18 10 -6 -10 -18 -10h-62z");
            p.Traco($"M150 50v74M86 58h42M86 74h46M86 90h34M168 58h30M168 74h34");
        },
        p => // fogos
        {
            foreach (var (x, y, r) in new[] { (160, 56, 26), (80, 46, 17), (214, 104, 15) })
                for (var i = 0; i < 10; i++) p.Traco($"M{x} {y - r * .5}v{-r}", i * 36, x, y);
            p.Traco($"M160 148q6 -36 0 -60M80 148q-4 -40 0 -74M30 100v10m-5 -5h10M120 110v10m-5 -5h10");
        },
    ];
}
