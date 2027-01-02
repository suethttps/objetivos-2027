using System.Globalization;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Objetivos.Nucleo;

// Nomes e limites seguem contracts/openapi.yaml.

public enum Status { Pendente, EmAndamento, Concluido }

public enum Repeticao { Nenhuma, Diaria, Semanal, Mensal }

public record Objetivo(Guid Id, string Titulo, string Descricao, int Mes, Status Status, int Ordem, bool Excluido = false)
{
    public const int MaxTitulo = 200;
    public const int MaxDescricao = 5000;
}

/// <param name="DataHora">Hora local, sem fuso.</param>
public record Lembrete(Guid Id, Guid ObjetivoId, DateTime DataHora, Repeticao Repeticao, bool Ativo = true, bool Excluido = false);

/// <summary>O que a pessoa fez em um dia. A data é a identidade; texto vazio quer dizer nada escrito.</summary>
public record Dia(DateOnly Data, string Texto)
{
    /// <summary>Limite da API.</summary>
    public const int MaxTexto = 20_000;
}

public record PedidoSincronizacao(long Desde, IReadOnlyList<Objetivo> Objetivos, IReadOnlyList<Lembrete> Lembretes, IReadOnlyList<Dia> Dias);

public record RespostaSincronizacao(long Revisao, bool TemMais, IReadOnlyList<Objetivo> Objetivos, IReadOnlyList<Lembrete> Lembretes,
    IReadOnlyList<Dia> Dias);

public record NovaSessao(string Token, bool ContaCriada, Guid AparelhoId);

public record Aparelho(Guid Id, string Nome, string Plataforma, bool Atual, DateTimeOffset UsadoEm);

public static class Formato
{
    public const string DataHora = "yyyy-MM-dd'T'HH:mm";

    public static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        RespectNullableAnnotations = true,
        RespectRequiredConstructorParameters = false,
        Converters = { new JsonStringEnumConverter(JsonNamingPolicy.SnakeCaseLower, allowIntegerValues: false), new ConversorDataHora() },
    };

    /// <summary>O mesmo texto no JSON e no banco: <c>EmAndamento</c> vira <c>em_andamento</c>.</summary>
    public static string Texto<T>(T valor) where T : struct, Enum => JsonNamingPolicy.SnakeCaseLower.ConvertName(valor.ToString());

    public static T Ler<T>(string texto) where T : struct, Enum => Enum.GetValues<T>().First(v => Texto(v) == texto);

    public static DateTime LerDataHora(string texto) => DateTime.ParseExact(texto, DataHora, CultureInfo.InvariantCulture);

    public static DateOnly LerData(string texto) => DateOnly.ParseExact(texto, "yyyy-MM-dd", CultureInfo.InvariantCulture);

    public static string Texto(DateOnly v) => v.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);

    public static string Texto(DateTime v) => v.ToString(DataHora, CultureInfo.InvariantCulture);

    private sealed class ConversorDataHora : JsonConverter<DateTime>
    {
        public override DateTime Read(ref Utf8JsonReader r, Type t, JsonSerializerOptions o) => LerDataHora(r.GetString()!);
        public override void Write(Utf8JsonWriter w, DateTime v, JsonSerializerOptions o) => w.WriteStringValue(Texto(v));
    }
}
