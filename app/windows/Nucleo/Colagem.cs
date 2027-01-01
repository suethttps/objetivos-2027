using System.Text.RegularExpressions;

namespace Objetivos.Nucleo;

/// <summary>Um objetivo tirado de um texto colado.</summary>
public sealed record ItemColado(string Titulo, string Descricao, bool Feito);

/// <summary>
/// Separa uma lista colada em objetivos: um por linha, sem o marcador da frente. Uma linha mais
/// para dentro vira detalhe da de cima.
/// </summary>
public static partial class Colagem
{
    [GeneratedRegex("""
        ^(?<recuo>\s*)
        (?: [-*+•‣◦▪●–—·]\s+ | \d{1,3}[.)]\s+ )?
        (?: \[(?<caixa>[\ xX]?)\]\s* | (?<feito>[☑✅✔])\uFE0F?\s* | [☐⬜]\uFE0F?\s* )?
        (?<texto>.*?)\s*$
        """, RegexOptions.IgnorePatternWhitespace | RegexOptions.CultureInvariant)]
    private static partial Regex Linha();

    public static List<ItemColado> Ler(string texto)
    {
        var linhas = texto.ReplaceLineEndings("\n").Replace("\0", "").Split('\n').Select(l => Linha().Match(l))
            .Where(m => m.Groups["texto"].Length > 0)
            .Select(m => (Recuo: m.Groups["recuo"].Value.Replace("\t", "    ").Length, Texto: m.Groups["texto"].Value,
                Feito: m.Groups["feito"].Success || m.Groups["caixa"].Value is "x" or "X"))
            .ToList();
        var itens = new List<ItemColado>();
        if (linhas.Count == 0) return itens;
        var margem = linhas.Min(l => l.Recuo);
        foreach (var l in linhas)
        {
            if (l.Recuo > margem && itens.Count > 0 && itens[^1] is var dono && dono.Descricao.Length + l.Texto.Length < Objetivo.MaxDescricao)
            {
                itens[^1] = dono with { Descricao = dono.Descricao.Length == 0 ? l.Texto : $"{dono.Descricao}\n{l.Texto}" };
                continue;
            }
            // o que não cabe no título continua no detalhe
            var (titulo, resto) = (l.Texto, "");
            if (titulo.Length > Objetivo.MaxTitulo)
            {
                var corte = titulo.LastIndexOf(' ', Objetivo.MaxTitulo);
                if (corte <= 0) corte = Objetivo.MaxTitulo;
                (titulo, resto) = (titulo[..corte], titulo[corte..].Trim());
                resto = resto[..Math.Min(resto.Length, Objetivo.MaxDescricao)];
            }
            itens.Add(new(titulo, resto, l.Feito));
        }
        return itens;
    }
}
