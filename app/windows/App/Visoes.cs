using System.ComponentModel;
using System.Windows.Media;
using Objetivos.Nucleo;

namespace Objetivos.App;

/// <summary>Um mês na lateral, com um risquinho por objetivo.</summary>
public sealed class VisaoMes(int numero) : INotifyPropertyChanged
{
    private const int MaxRiscos = 9;

    public event PropertyChangedEventHandler? PropertyChanged;
    public int Numero => numero;
    public string Nome { get; } = Meses.Nome(numero);
    public Brush Cor { get; } = new SolidColorBrush(Folhas.CorDo(numero));
    public int Total { get; private set; }
    public int Feitos { get; private set; }
    public string Descricao => Total == 0 ? $"{Nome}, folha em branco" : $"{Nome}, {Feitos} de {Total} concluídos";

    /// <summary>A força de cada risquinho: os concluídos aparecem primeiro, mais escuros.</summary>
    public double[] Riscos => [.. Enumerable.Range(0, Math.Min(Total, MaxRiscos)).Select(i => i < Feitos ? 1 : 0.3)];

    public string Resumo => (Total, Feitos) switch
    {
        (0, _) => "Folha em branco",
        var (t, f) when t == f => "Tudo riscado. Folha completa!",
        (1, 0) => "1 coisa para fazer acontecer",
        var (t, f) when f == 0 => $"{t} coisas para fazer acontecer",
        var (t, f) => $"{f} de {t} {(f == 1 ? "riscado" : "riscados")}",
    };

    public void Atualizar(int total, int feitos)
    {
        if ((total, feitos) == (Total, Feitos)) return;
        (Total, Feitos) = (total, feitos);
        PropertyChanged?.Invoke(this, new(null));
    }

    public override string ToString() => Descricao;
}

public static class Escrever
{
    public static readonly string[] NomesRepeticao = ["Não repetir", "Todo dia", "Toda semana", "Todo mês"];
    public static readonly string[] NomesStatus = ["Pendente", "Em andamento", "Concluído"];

    public static string Quando(DateTime d) => $"{d:dddd, d 'de' MMMM 'às' HH:mm}";

    public static string Repete(Repeticao r) => r == Repeticao.Nenhuma ? "" : ", " + NomesRepeticao[(int)r].ToLower();
}

/// <summary>Um lembrete sendo editado.</summary>
public sealed class EdicaoLembrete
{
    public Guid Id { get; init; } = Guid.CreateVersion7();
    public DateTime? Data { get; set; }
    public string Hora { get; set; } = "09:00";
    public int Repeticao { get; set; }
    public bool Ativo { get; set; } = true;
    public string[] Repeticoes => Escrever.NomesRepeticao;

    public static EdicaoLembrete De(Lembrete l) =>
        new() { Id = l.Id, Data = l.DataHora.Date, Hora = l.DataHora.ToString("HH:mm"), Repeticao = (int)l.Repeticao, Ativo = l.Ativo };

    /// <summary>Nulo se a data ou a hora não valem.</summary>
    public Lembrete? Ler() =>
        Data is { } data && TimeOnly.TryParseExact(Hora.Trim(), ["H:mm", "HH:mm"], out var hora)
            ? new(Id, default, data.Date + hora.ToTimeSpan(), (Repeticao)Repeticao, Ativo)
            : null;
}
