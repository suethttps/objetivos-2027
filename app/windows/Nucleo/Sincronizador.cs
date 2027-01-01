using System.Text.Json;

namespace Objetivos.Nucleo;

/// <summary>Guarda a sessão. No Windows, é o Gerenciador de Credenciais.</summary>
public interface ICofre
{
    string? Ler();
    void Gravar(string token);
    void Apagar();
}

public enum Situacao { SemConta, Sincronizando, EmDia, SemConexao, SessaoEncerrada, Erro }

/// <summary>Cuida da conta e troca as mudanças com a API, uma operação por vez.</summary>
public sealed class Sincronizador(Banco banco, IApi api, ICofre cofre, string nomeAparelho)
{
    private readonly SemaphoreSlim _trava = new(1);

    public Situacao Situacao { get; private set; } = cofre.Ler() is null ? Situacao.SemConta : Situacao.EmDia;
    public string? Detalhe { get; private set; }
    public DateTime? UltimaVez { get; private set; }
    public bool TemConta => cofre.Ler() is not null;
    public string? Email => TemConta ? banco.Ajuste("email") : null;

    public event Action? SituacaoMudou;

    public Task PedirCodigo(string email) => api.PedirCodigo(email);

    public async Task Entrar(string email, string codigo)
    {
        email = email.Trim().ToLowerInvariant();
        await _trava.WaitAsync().ConfigureAwait(false);
        try
        {
            var s = await api.Entrar(email, codigo, nomeAparelho).ConfigureAwait(false);
            banco.EntrarNaConta(email, s.ContaCriada);
            cofre.Gravar(s.Token);
        }
        finally { _trava.Release(); }
        await Sincronizar().ConfigureAwait(false);
    }

    /// <summary>Os objetivos continuam neste computador.</summary>
    public Task Sair() => Encerrar(api.Sair, mesmoSemConexao: true);

    public Task ExcluirConta() => Encerrar(api.ExcluirConta, mesmoSemConexao: false);

    public Task<IReadOnlyList<Aparelho>> Aparelhos() => api.Aparelhos(cofre.Ler() ?? "");

    public Task Desconectar(Guid aparelho) => api.Desconectar(cofre.Ler() ?? "", aparelho);

    private async Task Encerrar(Func<string, Task> chamada, bool mesmoSemConexao)
    {
        await _trava.WaitAsync().ConfigureAwait(false);
        try
        {
            if (cofre.Ler() is not { } token) return;
            try { await chamada(token).ConfigureAwait(false); }
            catch (ErroApi e) when (e.Codigo == "sem_sessao") { /* já estava encerrada */ }
            catch (Exception e) when (mesmoSemConexao && SemConexao(e)) { /* sai só daqui */ }
            cofre.Apagar();
            Mudar(Situacao.SemConta);
        }
        finally { _trava.Release(); }
    }

    /// <summary>Não lança erro de rede nem da API: o resultado fica em <see cref="Situacao"/>.</summary>
    public async Task Sincronizar()
    {
        await _trava.WaitAsync().ConfigureAwait(false);
        try
        {
            if (cofre.Ler() is not { } token) return;
            Mudar(Situacao.Sincronizando);
            var recomecou = false;
            bool temMais;
            do
            {
                var envio = banco.LerPendentes();
                try
                {
                    var r = await api.Sincronizar(token, envio.Pedido).ConfigureAwait(false);
                    banco.Aplicar(r, envio);
                    temMais = r.TemMais;
                }
                catch (ErroApi e) when (e.Codigo == "revisao_desconhecida" && !recomecou)
                {
                    recomecou = temMais = true;
                    banco.RecomecarDoZero();
                }
            } while (temMais || banco.TemPendentes);
            UltimaVez = DateTime.Now;
            Mudar(Situacao.EmDia);
        }
        catch (ErroApi e) when (e.Codigo == "sem_sessao")
        {
            cofre.Apagar();
            Mudar(Situacao.SessaoEncerrada);
        }
        catch (Exception e) when (SemConexao(e)) { Mudar(Situacao.SemConexao); }
        catch (Exception e) when (e is ErroApi or JsonException) { Mudar(Situacao.Erro, e.Message); }
        finally { _trava.Release(); }
    }

    public static bool SemConexao(Exception e) => e is HttpRequestException or TaskCanceledException;

    private void Mudar(Situacao s, string? detalhe = null)
    {
        (Situacao, Detalhe) = (s, detalhe);
        SituacaoMudou?.Invoke();
    }
}
