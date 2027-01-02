using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;

namespace Objetivos.Nucleo;

/// <summary>A API respondeu com erro. <see cref="Codigo"/> é o identificador estável do contrato.</summary>
public sealed class ErroApi(string codigo, string mensagem) : Exception(mensagem)
{
    public string Codigo { get; } = codigo;
}

/// <summary>Chamadas descritas em contracts/openapi.yaml.</summary>
public interface IApi
{
    Task PedirCodigo(string email);
    Task<NovaSessao> Entrar(string email, string codigo, string nomeAparelho);
    Task Sair(string token);
    Task ExcluirConta(string token);
    Task<IReadOnlyList<Aparelho>> Aparelhos(string token);
    Task Desconectar(string token, Guid aparelho);
    Task<RespostaSincronizacao> Sincronizar(string token, PedidoSincronizacao pedido);
}

public sealed class ClienteApi(Uri endereco) : IApi
{
    private readonly HttpClient _http = new() { BaseAddress = endereco, Timeout = TimeSpan.FromSeconds(30) };

    private record Erro(string? Codigo, string? Mensagem);
    private record Lista(IReadOnlyList<Aparelho> Aparelhos);

    public Task PedirCodigo(string email) => Enviar(HttpMethod.Post, "api/auth/codigo", null, new { email });

    public Task<NovaSessao> Entrar(string email, string codigo, string nomeAparelho) =>
        Enviar<NovaSessao>(HttpMethod.Post, "api/auth/sessao", null,
            new { email, codigo, aparelho = new { nome = nomeAparelho, plataforma = "windows" } });

    public Task Sair(string token) => Enviar(HttpMethod.Delete, "api/auth/sessao", token);

    public Task ExcluirConta(string token) => Enviar(HttpMethod.Delete, "api/conta", token);

    public async Task<IReadOnlyList<Aparelho>> Aparelhos(string token) =>
        (await Enviar<Lista>(HttpMethod.Get, "api/conta/aparelhos", token).ConfigureAwait(false)).Aparelhos;

    public Task Desconectar(string token, Guid aparelho) => Enviar(HttpMethod.Delete, $"api/conta/aparelhos/{aparelho}", token);

    public Task<RespostaSincronizacao> Sincronizar(string token, PedidoSincronizacao pedido) =>
        Enviar<RespostaSincronizacao>(HttpMethod.Post, "api/sincronizacao", token, pedido);

    private async Task<T> Enviar<T>(HttpMethod metodo, string rota, string? token, object? corpo = null)
    {
        using var r = await Enviar(metodo, rota, token, corpo).ConfigureAwait(false);
        return await r.Content.ReadFromJsonAsync<T>(Formato.Json).ConfigureAwait(false) ?? throw new JsonException("resposta vazia");
    }

    private async Task<HttpResponseMessage> Enviar(HttpMethod metodo, string rota, string? token, object? corpo = null)
    {
        using var p = new HttpRequestMessage(metodo, rota);
        if (token is not null) p.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        if (corpo is not null) p.Content = JsonContent.Create(corpo, corpo.GetType(), options: Formato.Json);
        var r = await _http.SendAsync(p).ConfigureAwait(false);
        if (r.IsSuccessStatusCode) return r;
        using (r)
        {
            Erro? erro = null;
            try { erro = await r.Content.ReadFromJsonAsync<Erro>(Formato.Json).ConfigureAwait(false); }
            catch (Exception e) when (e is JsonException or NotSupportedException) { /* resposta que não é da API, como a de um proxy */ }
            throw new ErroApi(erro?.Codigo ?? "desconhecido", erro?.Mensagem ?? $"A API respondeu {(int)r.StatusCode}");
        }
    }
}
