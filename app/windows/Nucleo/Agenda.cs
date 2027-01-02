namespace Objetivos.Nucleo;

/// <summary>Um aviso a mostrar em um momento.</summary>
public record Aviso(Guid ObjetivoId, string Titulo, int Mes, DateTime Quando);

/// <summary>Calcula os próximos avisos para deixar agendados no Windows.</summary>
public static class Agenda
{
    /// <summary>Os que se repetem são agendados só até aqui; cada abertura do app renova o prazo.</summary>
    public static readonly TimeSpan Prazo = TimeSpan.FromDays(60);

    /// <summary>O Windows aceita até 4096 por app.</summary>
    public const int Maximo = 1000;

    public static List<Aviso> Proximos(IEnumerable<Objetivo> objetivos, IEnumerable<Lembrete> lembretes, DateTime agora)
    {
        var abertos = objetivos.Where(o => !o.Excluido && o.Status != Status.Concluido).ToDictionary(o => o.Id);
        var avisos = from l in lembretes
                     where l.Ativo && !l.Excluido && abertos.ContainsKey(l.ObjetivoId)
                     let o = abertos[l.ObjetivoId]
                     from quando in Ocorrencias(l, agora)
                     orderby quando
                     // a data já foi dita pelo aviso: repeti-la não ajuda
                     select new Aviso(o.Id, l.Id == Frase.IdDoLembrete(o.Id) ? Frase.SemData(o.Titulo) : o.Titulo, o.Mes, quando);
        return [.. avisos.Take(Maximo)];
    }

    public static IEnumerable<DateTime> Ocorrencias(Lembrete l, DateTime agora)
    {
        if (l.Repeticao == Repeticao.Nenhuma) return l.DataHora > agora ? [l.DataHora] : [];
        return Repetir(l, agora);
    }

    private static IEnumerable<DateTime> Repetir(Lembrete l, DateTime agora)
    {
        // sempre a partir da data original: dia 31 vira 28 em fevereiro e volta a 31 em março
        for (var n = 0; ; n++)
        {
            var quando = l.Repeticao switch
            {
                Repeticao.Diaria => l.DataHora.AddDays(n),
                Repeticao.Semanal => l.DataHora.AddDays(7 * n),
                _ => l.DataHora.AddMonths(n),
            };
            if (quando > agora + Prazo) yield break;
            if (quando > agora) yield return quando;
        }
    }
}
