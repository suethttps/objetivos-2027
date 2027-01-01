using System.Security.Cryptography;
using System.Text.RegularExpressions;

namespace Objetivos.Nucleo;

/// <summary>
/// A data escrita no texto do objetivo, como "Ler 2 livros, todo domingo às 18h". Regras em
/// docs/lembretes.md.
/// </summary>
/// <param name="Relativa">"hoje" e "amanhã" valem para o dia em que foram escritas.</param>
public sealed partial record Frase(int Inicio, string Texto, DateTime Quando, Repeticao Repeticao, bool Relativa)
{
    private const int HoraPadrao = 9;
    private static readonly string[] Semana = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];

    // "dia 10h" e "todo dia 7:30" trazem uma hora, não um dia do mês
    [GeneratedRegex("""
        (?<![\p{L}\p{N}-])
        (?: (?<toda>tod[oa]s?\ (?:[oa]s\ )?) (?: (?<semana>domingo|segunda|ter[çc]a|quarta|quinta|sexta|s[áa]bado)(?:-feira)?s?(?!\p{L})
                                               | dias?(?!\p{L})(?:\ (?<dia>\d{1,2})º?(?![\d:h]))? )
          | (?<amanha>amanh[ãa])(?!\p{L})
          | (?<hoje>hoje)(?!\p{L})
          | dia\ (?<dia>\d{1,2})º?(?![\d:h]) )
        (?: ,?\ [àa]s\ (?<h>\d{1,2})(?:h(?<m>\d{2})?|:(?<m>\d{2}))?(?![\p{N}\p{L}])
          | ,?\ (?<h>\d{1,2})(?:h(?<m>\d{2})?|:(?<m>\d{2}))(?![\p{N}\p{L}]) )?
        """, RegexOptions.IgnoreCase | RegexOptions.IgnorePatternWhitespace | RegexOptions.CultureInvariant)]
    private static partial Regex Padrao();

    /// <summary>Nulo se o texto não tem data ou se ela não existe, como dia 30 em fevereiro.</summary>
    public static Frase? Ler(string texto, int mes, DateTime agora)
    {
        var x = Padrao().Match(texto);
        if (!x.Success) return null;
        int Numero(string grupo, int padrao) => x.Groups[grupo].Success ? int.Parse(x.Groups[grupo].Value) : padrao;
        int h = Numero("h", HoraPadrao), m = Numero("m", 0), dia = Numero("dia", 0);
        if (h > 23 || m > 59 || (x.Groups["dia"].Success && dia is 0 or > 31)) return null;
        var hora = new TimeSpan(h, m, 0);
        Frase Em(DateTime data, Repeticao r, bool relativa = false) => new(x.Index, x.Value, data + hora, r, relativa);

        if (x.Groups["hoje"].Success) return Em(agora.Date, Repeticao.Nenhuma, true);
        if (x.Groups["amanha"].Success) return Em(agora.Date.AddDays(1), Repeticao.Nenhuma, true);
        if (!x.Groups["toda"].Success)
            return dia <= DateTime.DaysInMonth(2027, mes) ? Em(new(2027, mes, dia), Repeticao.Nenhuma) : null;

        // o que se repete começa no mês do objetivo ou, se ele já chegou, na próxima vez
        var data = new DateTime(2027, mes, 1);
        if (data < agora.Date) data = agora.Date;
        if (data + hora <= agora) data = data.AddDays(1);
        if (x.Groups["semana"].Success)
        {
            var nome = x.Groups["semana"].Value.ToLowerInvariant().Replace("terca", "terça").Replace("sabado", "sábado");
            while ((int)data.DayOfWeek != Array.IndexOf(Semana, nome)) data = data.AddDays(1);
            return Em(data, Repeticao.Semanal);
        }
        if (dia == 0) return Em(data, Repeticao.Diaria);
        while (data.Day != dia) data = data.AddDays(1);
        return Em(data, Repeticao.Mensal);
    }

    /// <summary>O lembrete criado pela frase tem sempre o mesmo id, em qualquer aparelho.</summary>
    public static Guid IdDoLembrete(Guid objetivo)
    {
        var b = SHA256.HashData([.. objetivo.ToByteArray(bigEndian: true), .. "frase"u8])[..16];
        b[6] = (byte)(b[6] & 0x0F | 0x80);
        b[8] = (byte)(b[8] & 0x3F | 0x80);
        return new Guid(b, bigEndian: true);
    }

    /// <summary>
    /// Os lembretes do objetivo depois de uma mudança no texto ou no mês. Se a data escrita
    /// continua a mesma nada muda, nem se a pessoa apagou o lembrete.
    /// </summary>
    public static List<Lembrete> Aplicar(Objetivo? antes, Objetivo depois, IEnumerable<Lembrete> lembretes, DateTime agora)
    {
        var lista = lembretes.ToList();
        var velha = antes is null ? null : Ler(antes.Titulo, antes.Mes, agora);
        var nova = Ler(depois.Titulo, depois.Mes, agora);
        var mesmoMes = antes?.Mes == depois.Mes || nova is { Relativa: true };
        if (string.Equals(velha?.Texto, nova?.Texto, StringComparison.OrdinalIgnoreCase) && mesmoMes) return lista;

        var id = IdDoLembrete(depois.Id);
        lista.RemoveAll(l => l.Id == id);
        if (nova is not null && nova.Quando > agora) lista.Add(new(id, depois.Id, nova.Quando, nova.Repeticao));
        return lista;
    }

    /// <summary>"Ler 2 livros, todo domingo às 18h" vira "Ler 2 livros".</summary>
    public static string SemData(string texto)
    {
        var x = Padrao().Match(texto);
        if (!x.Success) return texto;
        var antes = texto[..x.Index].TrimEnd(' ', ',', '-', '–', '(');
        var resto = texto[(x.Index + x.Length)..].TrimStart(' ', ')');
        var limpo = (antes.Length > 0 && resto.Length > 0 && !".,;!?".Contains(resto[0]) ? $"{antes} {resto}" : antes + resto).Trim(' ', ',');
        return limpo.Length > 0 ? limpo : texto;
    }
}
