using System.Net.Http.Json;
using System.Text.Json;
using Objetivos.Nucleo;
using Xunit;

namespace Objetivos.Testes;

public sealed class Cofre : ICofre
{
    private string? _token;
    public string? Ler() => _token;
    public void Gravar(string token) => _token = token;
    public void Apagar() => _token = null;
}

/// <summary>Um computador com banco próprio, numa pasta temporária.</summary>
public sealed class Computador : IDisposable
{
    private readonly string _pasta = Directory.CreateTempSubdirectory("objetivos").FullName;
    public Banco Banco { get; }
    public Sincronizador Sinc { get; }

    public Computador(IApi api)
    {
        Banco = new Banco(Path.Combine(_pasta, "dados.db"));
        Sinc = new Sincronizador(Banco, api, new Cofre(), "PC");
    }

    public Objetivo Criar(string titulo, int mes = 3, params Lembrete[] lembretes)
    {
        var o = new Objetivo(Guid.CreateVersion7(), titulo, "", mes, Status.Pendente, 0);
        Banco.Salvar(o, lembretes);
        return Banco.Objetivos().Single(x => x.Id == o.Id);
    }

    public string[] Titulos(int mes = 3) => [.. Banco.Objetivos().Where(o => o.Mes == mes).Select(o => o.Titulo)];

    public void Dispose()
    {
        Microsoft.Data.Sqlite.SqliteConnection.ClearAllPools();
        Directory.Delete(_pasta, true);
    }
}

/// <summary>API em memória, com as regras de docs/dados-e-sincronizacao.md.</summary>
public sealed class ApiFalsa : IApi
{
    private const int Pagina = 500;
    private readonly Dictionary<object, (object Item, long Revisao)> _itens = [];
    private long _revisao;
    public int Chamadas;
    public Exception? Falha;
    /// <summary>Roda no meio da chamada, como se a pessoa mexesse no app durante o envio.</summary>
    public Action? Durante;
    public bool Criada = true;
    public List<PedidoSincronizacao> Pedidos { get; } = [];

    public void Zerar() { _itens.Clear(); _revisao = 0; }
    public Task PedirCodigo(string email) => Task.CompletedTask;
    public Task<NovaSessao> Entrar(string email, string codigo, string nome)
    {
        var s = new NovaSessao("token", Criada, Guid.NewGuid());
        Criada = false;
        return Task.FromResult(s);
    }
    public Task Sair(string token) => Falha is null ? Task.CompletedTask : Task.FromException(Falha);
    public Task ExcluirConta(string token) => Sair(token);
    public Task<IReadOnlyList<Aparelho>> Aparelhos(string token) => Task.FromResult<IReadOnlyList<Aparelho>>([]);
    public Task Desconectar(string token, Guid aparelho) => Task.CompletedTask;

    public async Task<RespostaSincronizacao> Sincronizar(string token, PedidoSincronizacao p)
    {
        Chamadas++;
        await Task.Yield();
        if (Falha is not null) throw Falha;
        if (p.Desde > _revisao) throw new ErroApi("revisao_desconhecida", "");
        Assert.True(p.Objetivos.Count <= Pagina && p.Lembretes.Count <= Pagina);
        Pedidos.Add(p);
        foreach (var o in p.Objetivos) Gravar(o.Id, o);
        foreach (var l in p.Lembretes)
        {
            Assert.True(_itens.ContainsKey(l.ObjetivoId), "lembrete enviado antes do objetivo");
            Gravar(l.Id, l);
        }
        foreach (var d in p.Dias) Gravar(d.Data, d);
        var durante = Durante;
        Durante = null;
        durante?.Invoke();
        var novos = _itens.Values.Where(i => i.Revisao > p.Desde).OrderBy(i => i.Revisao).ToList();
        var pagina = novos.Take(Pagina).ToList();
        var temMais = novos.Count > Pagina;
        return new(temMais ? pagina[^1].Revisao : _revisao, temMais,
            [.. pagina.Select(i => i.Item).OfType<Objetivo>()], [.. pagina.Select(i => i.Item).OfType<Lembrete>()],
            [.. pagina.Select(i => i.Item).OfType<Dia>()]);
    }

    private void Gravar(object id, object item)
    {
        if (!_itens.TryGetValue(id, out var antes) || !antes.Item.Equals(item)) _itens[id] = (item, ++_revisao);
    }
}

public class BancoTeste
{
    private static Lembrete Lembrete(int dia = 10) => new(Guid.CreateVersion7(), default, new(2027, 3, dia, 9, 0, 0), Repeticao.Semanal);

    [Fact]
    public void Guarda_ordena_e_move()
    {
        using var pc = new Computador(new ApiFalsa());
        var a = pc.Criar("a"); pc.Criar("b"); var c = pc.Criar("c"); pc.Criar("abril", 4);
        Assert.Equal(["a", "b", "c"], pc.Titulos());
        pc.Banco.Mover(c, -1);
        Assert.Equal(["a", "c", "b"], pc.Titulos());
        pc.Banco.Mover(a, -1); // já é o primeiro
        Assert.Equal(["a", "c", "b"], pc.Titulos());
        pc.Banco.Salvar(a with { Mes = 4 }, []);
        Assert.Equal(["abril", "a"], pc.Titulos(4));
    }

    [Fact]
    public void Lembretes_fora_da_lista_e_de_objetivo_excluido_somem()
    {
        using var pc = new Computador(new ApiFalsa());
        Lembrete l1 = Lembrete(), l2 = Lembrete(11);
        var o = pc.Criar("a", 3, l1, l2);
        Assert.Equal(new DateTime(2027, 3, 10, 9, 0, 0), pc.Banco.Lembretes()[0].DataHora);
        pc.Banco.Salvar(o, [l2]);
        Assert.Equal(l2.Id, Assert.Single(pc.Banco.Lembretes()).Id);
        pc.Banco.Excluir(o.Id);
        Assert.Empty(pc.Banco.Objetivos());
        Assert.Empty(pc.Banco.Lembretes());
    }
}

public class SincronizadorTeste
{
    [Fact]
    public async Task Dois_computadores_trocam_mudancas()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api);
        var ler = a.Criar("ler", 3, new Lembrete(Guid.CreateVersion7(), default, new(2027, 3, 1, 9, 0, 0), Repeticao.Mensal));
        b.Criar("correr");
        await a.Sinc.Entrar("A@Example.com ", "1");
        await b.Sinc.Entrar("a@example.com", "1"); // soma os dois
        await a.Sinc.Sincronizar();
        Assert.Equal(["correr", "ler"], a.Titulos().Order());
        Assert.Equal(["correr", "ler"], b.Titulos().Order());
        Assert.Equal(a.Banco.Lembretes(), b.Banco.Lembretes());
        Assert.Equal((Situacao.EmDia, "a@example.com"), (a.Sinc.Situacao, a.Sinc.Email));

        b.Banco.Excluir(ler.Id);
        await b.Sinc.Sincronizar();
        await a.Sinc.Sincronizar();
        Assert.Equal(["correr"], a.Titulos());
        Assert.False(a.Banco.TemPendentes);
    }

    [Fact]
    public async Task Edicao_durante_o_envio_nao_se_perde()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api);
        var o = a.Criar("v1");
        api.Durante = () => a.Banco.Salvar(o with { Titulo = "v2" }, []);
        await a.Sinc.Entrar("a@example.com", "1");
        Assert.Equal(["v2"], a.Titulos());
        await b.Sinc.Entrar("a@example.com", "1");
        Assert.Equal(["v2"], b.Titulos());
    }

    [Fact]
    public async Task Sem_conexao_guarda_e_envia_depois()
    {
        var api = new ApiFalsa();
        using var a = new Computador(api);
        await a.Sinc.Entrar("a@example.com", "1");
        api.Falha = new HttpRequestException();
        a.Criar("offline");
        await a.Sinc.Sincronizar();
        Assert.Equal((Situacao.SemConexao, true), (a.Sinc.Situacao, a.Banco.TemPendentes));
        api.Falha = null;
        await a.Sinc.Sincronizar();
        Assert.Equal((Situacao.EmDia, false), (a.Sinc.Situacao, a.Banco.TemPendentes));
        // nada mudou: nada é reenviado
        await a.Sinc.Sincronizar();
        Assert.Empty(api.Pedidos[^1].Objetivos);
    }

    [Fact]
    public async Task Voltar_a_mesma_conta_nao_desfaz_mudancas_de_outro_aparelho()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api);
        var o = a.Criar("antigo");
        await a.Sinc.Entrar("a@example.com", "1");
        await b.Sinc.Entrar("a@example.com", "1");
        await a.Sinc.Sair();
        Assert.Equal((Situacao.SemConta, null), (a.Sinc.Situacao, a.Sinc.Email));
        Assert.Equal(["antigo"], a.Titulos()); // continua no computador
        b.Banco.Salvar(o with { Titulo = "novo" }, []);
        await b.Sinc.Sincronizar();
        await a.Sinc.Entrar("a@example.com", "1");
        Assert.Equal(["novo"], a.Titulos());
    }

    [Fact]
    public async Task Sessao_encerrada_e_conta_recriada()
    {
        var api = new ApiFalsa();
        using var a = new Computador(api);
        a.Criar("meu");
        await a.Sinc.Entrar("a@example.com", "1");
        api.Falha = new ErroApi("sem_sessao", "");
        await a.Sinc.Sincronizar();
        Assert.Equal((Situacao.SessaoEncerrada, false), (a.Sinc.Situacao, a.Sinc.TemConta));
        api.Falha = null;
        api.Zerar(); // a conta foi apagada e recriada: a revisão daqui não existe mais
        await a.Sinc.Entrar("a@example.com", "1");
        Assert.Equal(Situacao.EmDia, a.Sinc.Situacao);
        Assert.Equal("meu", Assert.Single(api.Pedidos[^1].Objetivos).Titulo);
    }

    [Fact]
    public async Task Muitos_itens_vao_em_partes()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api);
        foreach (var n in Enumerable.Range(0, 600))
            a.Criar($"{n}", 3, new Lembrete(Guid.CreateVersion7(), default, new(2027, 3, 1, 9, 0, 0), Repeticao.Nenhuma));
        await a.Sinc.Entrar("a@example.com", "1");
        await b.Sinc.Entrar("a@example.com", "1");
        Assert.Equal((600, 600), (b.Banco.Objetivos().Count, b.Banco.Lembretes().Count));
    }

    [Fact]
    public async Task Sair_sem_conexao_vale_mas_excluir_a_conta_nao()
    {
        var api = new ApiFalsa();
        using var a = new Computador(api);
        await a.Sinc.Entrar("a@example.com", "1");
        api.Falha = new HttpRequestException();
        await Assert.ThrowsAsync<HttpRequestException>(a.Sinc.ExcluirConta);
        Assert.True(a.Sinc.TemConta);
        await a.Sinc.Sair();
        Assert.False(a.Sinc.TemConta);
    }
}

public class DiarioTeste
{
    private static Dia D(int dia, string texto) => new(new(2027, 1, dia), texto);

    [Fact]
    public async Task Vai_e_volta_entre_computadores()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api);
        await a.Sinc.Entrar("a@example.com", "1");
        await b.Sinc.Entrar("a@example.com", "1");
        a.Banco.Escrever(D(2, "li"));
        a.Banco.Escrever(D(1, "corri\nnadei"));
        await a.Sinc.Sincronizar();
        await b.Sinc.Sincronizar();
        Assert.Equal([D(1, "corri\nnadei"), D(2, "li")], b.Banco.Dias());
        b.Banco.Escrever(D(2, ""));
        await b.Sinc.Sincronizar();
        await a.Sinc.Sincronizar();
        Assert.Equal([D(1, "corri\nnadei")], a.Banco.Dias());
        // escrever o mesmo não gera envio
        a.Banco.Escrever(D(1, "corri\nnadei"));
        a.Banco.Escrever(D(9, ""));
        Assert.False(a.Banco.TemPendentes);
    }

    [Fact]
    public async Task Entrar_na_conta_soma_o_mesmo_dia()
    {
        var api = new ApiFalsa();
        using Computador a = new(api), b = new(api), c = new(api);
        a.Banco.Escrever(D(1, "corri\nli"));
        b.Banco.Escrever(D(1, "li\nnadei"));
        b.Banco.Escrever(D(3, "só aqui"));
        await a.Sinc.Entrar("a@example.com", "1");
        await b.Sinc.Entrar("a@example.com", "1");
        await c.Sinc.Entrar("a@example.com", "1");
        await a.Sinc.Sincronizar();
        foreach (var pc in new[] { a, b, c })
        {
            Assert.Equal([D(1, "corri\nli\nnadei"), D(3, "só aqui")], pc.Banco.Dias());
            Assert.False(pc.Banco.TemPendentes);
        }
    }

    [Fact]
    public async Task O_que_se_escreve_durante_o_envio_nao_se_perde()
    {
        var api = new ApiFalsa();
        using var a = new Computador(api);
        a.Banco.Escrever(D(1, "v1"));
        api.Durante = () => a.Banco.Escrever(D(1, "v2"));
        await a.Sinc.Entrar("a@example.com", "1");
        Assert.Equal([D(1, "v2")], a.Banco.Dias());
        Assert.Equal([D(1, "v2")], api.Pedidos[^1].Dias);
    }
}

public class ColagemTeste
{
    [Fact]
    public void Separa_a_lista_em_objetivos()
    {
        var itens = Colagem.Ler("""
              - Ler 2 livros
                  * um por quinzena
                  * sem pressa
              • Correr 5 km

              1. Check-up, dia 12 às 10h
              2) 3 receitas novas
              [x] Doar roupas
              - [ ] Guardar 1.5 mil
              ✅ Plantar
              10 minutos por dia
            """);
        Assert.Equal([
            new("Ler 2 livros", "um por quinzena\nsem pressa", false), new("Correr 5 km", "", false), new("Check-up, dia 12 às 10h", "", false),
            new("3 receitas novas", "", false), new("Doar roupas", "", true), new("Guardar 1.5 mil", "", false), new("Plantar", "", true),
            new("10 minutos por dia", "", false)], itens);
        Assert.Empty(Colagem.Ler(" \r\n - \n"));
    }

    [Fact]
    public void O_que_nao_cabe_no_titulo_vai_para_o_detalhe()
    {
        var texto = string.Join(' ', Enumerable.Repeat("palavra", 40));
        var item = Assert.Single(Colagem.Ler(texto));
        Assert.True(item.Titulo.Length <= Objetivo.MaxTitulo);
        Assert.Equal(texto, $"{item.Titulo} {item.Descricao}");
    }
}

public class AgendaTeste
{
    private static readonly DateTime Agora = new(2027, 1, 15, 12, 0, 0);
    private static Lembrete L(DateTime d, Repeticao r) => new(Guid.NewGuid(), Guid.Empty, d, r);
    private static string[] Dias(Lembrete l) => [.. Agenda.Ocorrencias(l, Agora).Select(d => d.ToString("dd/MM"))];

    [Fact]
    public void Calcula_as_repeticoes()
    {
        Assert.Equal(["31/12"], Dias(L(new(2027, 12, 31, 9, 0, 0), Repeticao.Nenhuma)));
        Assert.Empty(Dias(L(new(2027, 1, 15, 9, 0, 0), Repeticao.Nenhuma)));
        Assert.Equal(["31/01", "28/02"], Dias(L(new(2026, 12, 31, 9, 0, 0), Repeticao.Mensal)));
        Assert.Equal(["22/01", "29/01"], Dias(L(new(2027, 1, 1, 9, 0, 0), Repeticao.Semanal))[..2]);
        Assert.Equal(60, Dias(L(new(2027, 1, 1, 9, 0, 0), Repeticao.Diaria)).Length);
    }

    [Fact]
    public void So_avisa_objetivos_abertos_e_lembretes_ativos()
    {
        Objetivo aberto = new(Guid.NewGuid(), "a", "", 1, Status.EmAndamento, 0), feito = new(Guid.NewGuid(), "f", "", 1, Status.Concluido, 0);
        var l = L(new(2027, 2, 1, 9, 0, 0), Repeticao.Nenhuma);
        var avisos = Agenda.Proximos([aberto, feito],
            [l with { ObjetivoId = aberto.Id }, l with { ObjetivoId = aberto.Id, Ativo = false }, l with { ObjetivoId = feito.Id }, l], Agora);
        Assert.Equal("a", Assert.Single(avisos).Titulo);
    }
}

public class FraseTeste
{
    // sexta-feira
    private static readonly DateTime Agora = new(2027, 1, 1, 16, 0, 0);

    [Theory]
    [InlineData("Ler 2 livros, todo domingo às 18h", 1, "todo domingo às 18h", "2027-01-03T18:00", Repeticao.Semanal)]
    [InlineData("Correr toda terça-feira 7:30", 1, "toda terça-feira 7:30", "2027-01-05T07:30", Repeticao.Semanal)]
    [InlineData("Missa aos domingos, todos os sabados as 9", 1, "todos os sabados as 9", "2027-01-02T09:00", Repeticao.Semanal)]
    [InlineData("Toda sexta 15h", 1, "Toda sexta 15h", "2027-01-08T15:00", Repeticao.Semanal)]
    [InlineData("Toda sexta 17h", 1, "Toda sexta 17h", "2027-01-01T17:00", Repeticao.Semanal)]
    [InlineData("Beber água todo dia 10h", 1, "todo dia 10h", "2027-01-02T10:00", Repeticao.Diaria)]
    [InlineData("Alongar todos os dias às 7h15", 1, "todos os dias às 7h15", "2027-01-02T07:15", Repeticao.Diaria)]
    [InlineData("Guardar dinheiro todo dia 5", 1, "todo dia 5", "2027-01-05T09:00", Repeticao.Mensal)]
    [InlineData("Conta todo dia 31 às 8h", 4, "todo dia 31 às 8h", "2027-05-31T08:00", Repeticao.Mensal)]
    [InlineData("Nadar toda segunda 7h", 6, "toda segunda 7h", "2027-06-07T07:00", Repeticao.Semanal)]
    [InlineData("Check-up, dia 12 às 10h", 3, "dia 12 às 10h", "2027-03-12T10:00", Repeticao.Nenhuma)]
    [InlineData("Viajar dia 1º", 7, "dia 1º", "2027-07-01T09:00", Repeticao.Nenhuma)]
    [InlineData("Ligar amanhã 9h para a vó", 1, "amanhã 9h", "2027-01-02T09:00", Repeticao.Nenhuma)]
    [InlineData("Comprar pão hoje às 18", 1, "hoje às 18", "2027-01-01T18:00", Repeticao.Nenhuma)]
    public void Entende_a_data(string texto, int mes, string trecho, string quando, Repeticao repeticao)
    {
        var f = Frase.Ler(texto, mes, Agora)!;
        Assert.Equal((trecho, quando, repeticao), (f.Texto, Formato.Texto(f.Quando), f.Repeticao));
        Assert.Equal(trecho, texto.Substring(f.Inicio, f.Texto.Length));
    }

    [Theory]
    [InlineData("Ler 2 livros")]
    [InlineData("Pagar dia 30")]
    [InlineData("Pagar dia 0")]
    [InlineData("Almoçar ao meio-dia 12")]
    [InlineData("Correr todo dia às 25h")]
    [InlineData("Organizar toda diaria")]
    public void Ignora_o_que_nao_e_data(string texto) => Assert.Null(Frase.Ler(texto, 2, Agora));

    [Theory]
    [InlineData("Ler 2 livros, todo domingo às 18h", "Ler 2 livros")]
    [InlineData("Ligar amanhã 9h para a vó", "Ligar para a vó")]
    [InlineData("Todo dia", "Todo dia")]
    [InlineData("Ler", "Ler")]
    public void Tira_a_data_do_aviso(string texto, string limpo) => Assert.Equal(limpo, Frase.SemData(texto));

    [Fact]
    public void O_lembrete_acompanha_o_texto()
    {
        var o = new Objetivo(Guid.NewGuid(), "Ligar amanhã 9h", "", 1, Status.Pendente, 0);
        var outro = new Lembrete(Guid.NewGuid(), o.Id, new(2027, 1, 9, 9, 0, 0), Repeticao.Nenhuma);
        var criados = Frase.Aplicar(null, o, [outro], Agora);
        Assert.Equal([outro, new(Frase.IdDoLembrete(o.Id), o.Id, new(2027, 1, 2, 9, 0, 0), Repeticao.Nenhuma)], criados);

        // dias depois, corrigir outra parte do texto não empurra o "amanhã"; mudar a data, sim
        var depois = Agora.AddDays(5);
        Assert.Equal(criados, Frase.Aplicar(o, o with { Titulo = "Ligar para a vó amanhã 9h" }, criados, depois));
        Assert.Equal(new(2027, 1, 7, 10, 0, 0), Frase.Aplicar(o, o with { Titulo = "Ligar amanhã 10h" }, criados, depois)[1].DataHora);
        // apagado pela pessoa, não volta sozinho
        Assert.Equal([outro], Frase.Aplicar(o, o with { Titulo = "Ligar já, amanhã 9h" }, [outro], Agora));
        Assert.Equal([outro], Frase.Aplicar(o, o with { Titulo = "Ligar" }, criados, Agora));
        // data que já passou não cria lembrete
        Assert.Empty(Frase.Aplicar(null, o with { Titulo = "Ligar hoje 8h" }, [], Agora));

        var dia = o with { Titulo = "Pagar dia 12" };
        var emMarco = Frase.Aplicar(dia, dia with { Mes = 3 }, Frase.Aplicar(null, dia, [], Agora), Agora);
        Assert.Equal(new(2027, 3, 12, 9, 0, 0), Assert.Single(emMarco).DataHora);
    }

    [Fact]
    public void O_lembrete_apagado_volta_ao_reescrever_e_a_linha_nova_entra_no_meio()
    {
        using var pc = new Computador(new ApiFalsa());
        var a = pc.Criar("a dia 12");
        pc.Criar("c");
        Objetivo Gravar(Objetivo? antes, Objetivo o, Guid? depoisDe = null) =>
            pc.Banco.Salvar(o, Frase.Aplicar(antes, o, pc.Banco.Lembretes().Where(l => l.ObjetivoId == o.Id), Agora), depoisDe);
        a = Gravar(null, a);
        Assert.Single(pc.Banco.Lembretes());
        var semData = Gravar(a, a with { Titulo = "a" });
        Assert.Empty(pc.Banco.Lembretes());
        Gravar(semData, a);
        Assert.Single(pc.Banco.Lembretes());

        var b = Gravar(null, new(Guid.CreateVersion7(), "b", "", 3, Status.Pendente, 0), a.Id);
        Assert.Equal(["a dia 12", "b", "c"], pc.Titulos());
        Assert.Equal(b, pc.Banco.Objetivos()[1]);
        pc.Banco.Excluir(b.Id);
        pc.Banco.Salvar(b, []);
        Assert.Equal(["a dia 12", "b", "c"], pc.Titulos());
    }
}

/// <summary>Com a API de verdade. Roda quando OBJETIVOS_API_TESTE e MAILPIT_TESTE estão definidas.</summary>
public class ApiRealTeste
{
    [Fact]
    public async Task Entra_sincroniza_e_exclui_a_conta()
    {
        if (Environment.GetEnvironmentVariable("OBJETIVOS_API_TESTE") is not { } url) return;
        using var mailpit = new HttpClient { BaseAddress = new(Environment.GetEnvironmentVariable("MAILPIT_TESTE")!) };
        var email = $"teste-{Guid.NewGuid():N}@example.com";
        var api = new ClienteApi(new(url));
        using Computador a = new(api), b = new(api);
        var o = a.Criar("Ler 2 livros", 3, new Lembrete(Guid.CreateVersion7(), default, new(2027, 3, 1, 9, 0, 0), Repeticao.Diaria));
        a.Banco.MudarStatus(o, Status.EmAndamento);
        a.Banco.Escrever(new(new(2027, 3, 1), "corri"));
        b.Banco.Escrever(new(new(2027, 3, 1), "li\nnadei"));
        foreach (var pc in new[] { a, b })
        {
            await pc.Sinc.PedirCodigo(email);
            var busca = await mailpit.GetFromJsonAsync<JsonElement>($"api/v1/search?query=to:{email}&limit=1");
            await pc.Sinc.Entrar(email, busca.GetProperty("messages")[0].GetProperty("Subject").GetString()![..6]);
            Assert.Equal(Situacao.EmDia, pc.Sinc.Situacao);
        }
        Assert.Equal(a.Banco.Objetivos(), b.Banco.Objetivos());
        Assert.Equal(a.Banco.Lembretes(), b.Banco.Lembretes());
        await a.Sinc.Sincronizar();
        Assert.Equal([new(new(2027, 3, 1), "corri\nli\nnadei")], a.Banco.Dias());
        Assert.Equal(a.Banco.Dias(), b.Banco.Dias());
        var aparelhos = await a.Sinc.Aparelhos();
        Assert.Equal(2, aparelhos.Count);
        await a.Sinc.Desconectar(aparelhos.Single(x => !x.Atual).Id);
        await b.Sinc.Sincronizar();
        Assert.Equal(Situacao.SessaoEncerrada, b.Sinc.Situacao);
        var erro = await Assert.ThrowsAsync<ErroApi>(() => b.Sinc.Entrar(email, "000000"));
        Assert.Equal("codigo_invalido", erro.Codigo);
        await a.Sinc.ExcluirConta();
        Assert.False(a.Sinc.TemConta);
    }
}
