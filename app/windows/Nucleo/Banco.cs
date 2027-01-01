using Microsoft.Data.Sqlite;

namespace Objetivos.Nucleo;

/// <summary>Itens a enviar e a versão local de cada um no momento em que foram lidos.</summary>
public record Envio(PedidoSincronizacao Pedido, IReadOnlyDictionary<Guid, long> Versoes, IReadOnlyDictionary<DateOnly, long> VersoesDias);

/// <summary>
/// Dados deste computador, em SQLite. Cada mudança local ganha uma versão em <c>pendente</c>;
/// zero quer dizer que a API já tem o item. Se a pessoa edita durante um envio, a versão
/// muda e o item continua pendente.
/// </summary>
public sealed class Banco
{
    private readonly string _conexao;
    private readonly Lock _trava = new();

    /// <summary>Os dados mudaram. Verdadeiro se foi a pessoa; falso se veio da API.</summary>
    public event Action<bool>? Mudou;

    public Banco(string arquivo)
    {
        _conexao = new SqliteConnectionStringBuilder { DataSource = arquivo, ForeignKeys = false }.ToString();
        Usar(c => Executar(c, """
            create table if not exists objetivos (
                id text primary key, titulo text not null, descricao text not null, mes int not null,
                status text not null, ordem int not null, excluido int not null, pendente int not null);
            create table if not exists lembretes (
                id text primary key, objetivo_id text not null, data_hora text not null,
                repeticao text not null, ativo int not null, excluido int not null, pendente int not null);
            create index if not exists lembretes_objetivo on lembretes (objetivo_id);
            -- somar: escrito antes de entrar na conta, espera o texto dela para juntar os dois
            create table if not exists dias (data text primary key, texto text not null, somar int not null, pendente int not null);
            create table if not exists ajustes (chave text primary key, valor text not null);
            """));
    }

    // ---------- leitura ----------

    public List<Objetivo> Objetivos() => Usar(c => LerObjetivos(c, "where not excluido order by mes, ordem, id"));

    /// <summary>Lembretes que valem, de objetivos que existem.</summary>
    public List<Lembrete> Lembretes() => Usar(c => LerLembretes(c,
        "where not excluido and objetivo_id in (select id from objetivos where not excluido) order by data_hora, id"));

    public string? Ajuste(string chave) =>
        Usar(c => Comando(c, "select valor from ajustes where chave = $1", chave).ExecuteScalar() as string);

    /// <summary>Os dias com algo escrito, em ordem.</summary>
    public List<Dia> Dias() => Usar(c => LerDias(c, "where texto <> '' order by data"));

    // ---------- mudanças da pessoa ----------

    public void Escrever(Dia d)
    {
        Usar(c => Gravar(c, d));
        Mudou?.Invoke(true);
    }


    /// <summary>
    /// Grava o objetivo e a lista completa dos lembretes dele. Os que saíram da lista são excluídos.
    /// Um objetivo novo fica logo depois de <paramref name="depoisDe"/> ou, sem ele, no fim do mês.
    /// </summary>
    public Objetivo Salvar(Objetivo o, IReadOnlyList<Lembrete> lembretes, Guid? depoisDe = null)
    {
        Usar(c =>
        {
            var antes = LerObjetivos(c, "where id = $1", o.Id).FirstOrDefault();
            // novo no mês: vai para o fim da lista
            if (antes is null || antes.Mes != o.Mes)
                o = o with { Ordem = Convert.ToInt32(Comando(c, "select coalesce(max(ordem) + 1, 0) from objetivos where mes = $1 and not excluido", o.Mes).ExecuteScalar()) };
            Gravar(c, o);
            if (antes is null && depoisDe is not null)
            {
                var mes = LerObjetivos(c, "where mes = $1 and not excluido and id <> $2 order by ordem, id", o.Mes, o.Id);
                var lugar = mes.FindIndex(x => x.Id == depoisDe) + 1;
                if (lugar > 0)
                {
                    mes.Insert(lugar, o);
                    for (var i = 0; i < mes.Count; i++) Gravar(c, mes[i] with { Ordem = i });
                    o = o with { Ordem = lugar };
                }
            }
            foreach (var l in lembretes) Gravar(c, l with { ObjetivoId = o.Id });
            var ficam = lembretes.Select(l => l.Id).ToHashSet();
            foreach (var l in LerLembretes(c, "where objetivo_id = $1 and not excluido", o.Id).Where(l => !ficam.Contains(l.Id)))
                Gravar(c, l with { Excluido = true });
        });
        Mudou?.Invoke(true);
        return o;
    }

    public void MudarStatus(Objetivo o, Status status)
    {
        Usar(c => Gravar(c, o with { Status = status }));
        Mudou?.Invoke(true);
    }

    public void Excluir(Guid id)
    {
        Usar(c =>
        {
            foreach (var o in LerObjetivos(c, "where id = $1", id)) Gravar(c, o with { Excluido = true });
            foreach (var l in LerLembretes(c, "where objetivo_id = $1 and not excluido", id)) Gravar(c, l with { Excluido = true });
        });
        Mudou?.Invoke(true);
    }

    /// <summary>Troca o objetivo de lugar com o vizinho: -1 sobe, 1 desce.</summary>
    public void Mover(Objetivo o, int passo)
    {
        Usar(c =>
        {
            var mes = LerObjetivos(c, "where mes = $1 and not excluido order by ordem, id", o.Mes);
            var de = mes.FindIndex(x => x.Id == o.Id);
            var para = de + passo;
            if (de < 0 || para < 0 || para >= mes.Count) return;
            (mes[de], mes[para]) = (mes[para], mes[de]);
            for (var i = 0; i < mes.Count; i++) Gravar(c, mes[i] with { Ordem = i });
        });
        Mudou?.Invoke(true);
    }

    // ---------- sincronização ----------

    public bool TemPendentes => Usar(c => Comando(c,
        "select exists(select 1 from objetivos where pendente > 0) or exists(select 1 from lembretes where pendente > 0) or exists(select 1 from dias where pendente > 0)")
        .ExecuteScalar() is 1L);

    public Envio LerPendentes(int max = 500) => Usar(c =>
    {
        var versoes = new Dictionary<Guid, long>();
        List<Guid> Ids(string tabela)
        {
            using var r = Comando(c, $"select id, pendente from {tabela} where pendente > 0 order by pendente limit {max}").ExecuteReader();
            var ids = new List<Guid>();
            while (r.Read()) { ids.Add(r.GetGuid(0)); versoes[r.GetGuid(0)] = r.GetInt64(1); }
            return ids;
        }
        var objetivos = Ids("objetivos").Select(id => LerObjetivos(c, "where id = $1", id)[0]).ToList();
        // um lembrete só pode ir depois do objetivo dele: com muitos objetivos, espera a próxima volta
        var lembretes = objetivos.Count == max ? [] : Ids("lembretes").Select(id => LerLembretes(c, "where id = $1", id)[0]).ToList();
        var versoesDias = new Dictionary<DateOnly, long>();
        using (var r = Comando(c, $"select data, pendente from dias where pendente > 0 and not somar order by pendente limit {max}").ExecuteReader())
            while (r.Read()) versoesDias[Formato.LerData(r.GetString(0))] = r.GetInt64(1);
        var dias = versoesDias.Keys.Select(d => LerDias(c, "where data = $1", Formato.Texto(d))[0]).ToList();
        return new Envio(new(Revisao(c), objetivos, lembretes, dias), versoes, versoesDias);
    });

    public void Aplicar(RespostaSincronizacao r, Envio enviado)
    {
        Usar(c =>
        {
            foreach (var tabela in new[] { "objetivos", "lembretes" })
                foreach (var (id, versao) in enviado.Versoes)
                    Executar(c, $"update {tabela} set pendente = 0 where id = $1 and pendente = $2", id, versao);
            foreach (var (data, versao) in enviado.VersoesDias)
                Executar(c, "update dias set pendente = 0 where data = $1 and pendente = $2", Formato.Texto(data), versao);
            // o que a pessoa mudou enquanto isso ainda vai ser enviado, então não é substituído
            foreach (var o in r.Objetivos.Where(o => !Pendente(c, "objetivos", o.Id))) Gravar(c, o, 0);
            foreach (var l in r.Lembretes.Where(l => !Pendente(c, "lembretes", l.Id))) Gravar(c, l, 0);
            foreach (var d in r.Dias) Receber(c, d);
            // recebeu tudo: o que não tinha par na conta já pode ir
            if (!r.TemMais) Executar(c, "update dias set somar = 0 where somar");
            Ajustar(c, "revisao", r.Revisao.ToString());
        });
        if (r.Objetivos.Count + r.Lembretes.Count + r.Dias.Count > 0) Mudou?.Invoke(false);
    }

    /// <summary>
    /// Liga os dados a uma conta. De volta à mesma conta, continua de onde parou; em outra, os
    /// objetivos e o diário deste computador são somados aos dela.
    /// </summary>
    public void EntrarNaConta(string email, bool contaCriada) => Usar(c =>
    {
        var mesma = !contaCriada && Comando(c, "select valor from ajustes where chave = 'email'").ExecuteScalar() as string == email;
        Ajustar(c, "email", email);
        if (!mesma) Recomecar(c);
    });

    /// <summary>A API não conhece a revisão daqui: reenvia tudo e recebe tudo.</summary>
    public void RecomecarDoZero() => Usar(Recomecar);

    private static void Recomecar(SqliteConnection c)
    {
        Executar(c, "delete from lembretes where excluido; delete from objetivos where excluido;");
        Executar(c, "delete from lembretes where objetivo_id not in (select id from objetivos)");
        Ajustar(c, "revisao", "0");
        Executar(c, "update objetivos set pendente = $1", ProximaVersao(c));
        Executar(c, "update lembretes set pendente = $1", ProximaVersao(c));
        Executar(c, "delete from dias where texto = ''");
        Executar(c, "update dias set somar = 1, pendente = $1", ProximaVersao(c));
    }

    // ---------- SQL ----------

    private static long Revisao(SqliteConnection c) =>
        long.Parse(Comando(c, "select valor from ajustes where chave = 'revisao'").ExecuteScalar() as string ?? "0");

    private static bool Pendente(SqliteConnection c, string tabela, Guid id) =>
        Comando(c, $"select 1 from {tabela} where id = $1 and pendente > 0", id).ExecuteScalar() is not null;

    private static long ProximaVersao(SqliteConnection c)
    {
        var v = long.Parse(Comando(c, "select valor from ajustes where chave = 'versao'").ExecuteScalar() as string ?? "0") + 1;
        Ajustar(c, "versao", v.ToString());
        return v;
    }

    private static void Ajustar(SqliteConnection c, string chave, string valor) =>
        Executar(c, "insert into ajustes values ($1, $2) on conflict do update set valor = excluded.valor", chave, valor);

    /// <summary>Sem <paramref name="pendente"/>, é mudança da pessoa; um item que ficou igual não é reenviado.</summary>
    private static void Gravar(SqliteConnection c, Objetivo o, long? pendente = null)
    {
        if (pendente is null && LerObjetivos(c, "where id = $1", o.Id).FirstOrDefault() == o) return;
        Executar(c, "insert or replace into objetivos values ($1, $2, $3, $4, $5, $6, $7, $8)",
            o.Id, o.Titulo, o.Descricao, o.Mes, Formato.Texto(o.Status), o.Ordem, o.Excluido, pendente ?? ProximaVersao(c));
    }

    private static void Gravar(SqliteConnection c, Lembrete l, long? pendente = null)
    {
        if (pendente is null && LerLembretes(c, "where id = $1", l.Id).FirstOrDefault() == l) return;
        Executar(c, "insert or replace into lembretes values ($1, $2, $3, $4, $5, $6, $7)",
            l.Id, l.ObjetivoId, Formato.Texto(l.DataHora), Formato.Texto(l.Repeticao), l.Ativo, l.Excluido, pendente ?? ProximaVersao(c));
    }

    private static void Gravar(SqliteConnection c, Dia d)
    {
        if ((LerDias(c, "where data = $1", Formato.Texto(d.Data)).FirstOrDefault()?.Texto ?? "") == d.Texto) return;
        Executar(c, """
            insert into dias values ($1, $2, 0, $3)
            on conflict do update set texto = excluded.texto, pendente = excluded.pendente
            """, Formato.Texto(d.Data), d.Texto, ProximaVersao(c));
    }

    private static void Receber(SqliteConnection c, Dia d)
    {
        var data = Formato.Texto(d.Data);
        if (Comando(c, "select 1 from dias where data = $1 and somar", data).ExecuteScalar() is not null)
        {
            var junto = Somar(d.Texto, LerDias(c, "where data = $1", data)[0].Texto);
            Executar(c, "update dias set texto = $2, somar = 0, pendente = $3 where data = $1", data, junto, junto == d.Texto ? 0 : ProximaVersao(c));
        }
        else if (Comando(c, "select 1 from dias where data = $1 and pendente > 0", data).ExecuteScalar() is null)
            Executar(c, "insert or replace into dias values ($1, $2, 0, 0)", data, d.Texto);
    }

    /// <summary>O texto da conta e, abaixo, as linhas daqui que ele ainda não tem.</summary>
    private static string Somar(string daConta, string daqui)
    {
        var linhas = daConta.Split('\n');
        var novas = daqui.Split('\n').Where(l => !linhas.Contains(l));
        var junto = string.Join('\n', (daConta.Length == 0 ? [] : linhas).Concat(novas));
        return junto[..Math.Min(junto.Length, Dia.MaxTexto)];
    }

    private static List<Dia> LerDias(SqliteConnection c, string filtro, params object[] valores)
    {
        using var r = Comando(c, "select data, texto from dias " + filtro, valores).ExecuteReader();
        var lista = new List<Dia>();
        while (r.Read()) lista.Add(new(Formato.LerData(r.GetString(0)), r.GetString(1)));
        return lista;
    }

    private static List<Objetivo> LerObjetivos(SqliteConnection c, string filtro, params object[] valores)
    {
        using var r = Comando(c, "select id, titulo, descricao, mes, status, ordem, excluido from objetivos " + filtro, valores).ExecuteReader();
        var lista = new List<Objetivo>();
        while (r.Read())
            lista.Add(new(r.GetGuid(0), r.GetString(1), r.GetString(2), r.GetInt32(3), Formato.Ler<Status>(r.GetString(4)), r.GetInt32(5), r.GetBoolean(6)));
        return lista;
    }

    private static List<Lembrete> LerLembretes(SqliteConnection c, string filtro, params object[] valores)
    {
        using var r = Comando(c, "select id, objetivo_id, data_hora, repeticao, ativo, excluido from lembretes " + filtro, valores).ExecuteReader();
        var lista = new List<Lembrete>();
        while (r.Read())
            lista.Add(new(r.GetGuid(0), r.GetGuid(1), Formato.LerDataHora(r.GetString(2)), Formato.Ler<Repeticao>(r.GetString(3)), r.GetBoolean(4), r.GetBoolean(5)));
        return lista;
    }

    private static SqliteCommand Comando(SqliteConnection c, string sql, params object[] valores)
    {
        var cmd = c.CreateCommand();
        cmd.CommandText = sql;
        for (var i = 0; i < valores.Length; i++) cmd.Parameters.AddWithValue($"${i + 1}", valores[i]);
        return cmd;
    }

    private static void Executar(SqliteConnection c, string sql, params object[] valores) => Comando(c, sql, valores).ExecuteNonQuery();

    private void Usar(Action<SqliteConnection> acao) => Usar(c => { acao(c); return 0; });

    /// <summary>Abre o banco e faz tudo numa transação: ou grava tudo, ou nada.</summary>
    private T Usar<T>(Func<SqliteConnection, T> acao)
    {
        lock (_trava)
        {
            using var c = new SqliteConnection(_conexao);
            c.Open();
            Executar(c, "begin immediate");
            try
            {
                var r = acao(c);
                Executar(c, "commit");
                return r;
            }
            catch
            {
                Executar(c, "rollback");
                throw;
            }
        }
    }
}
