create table contas (
    id uuid primary key,
    email text not null unique,
    criada_em timestamptz not null default now(),
    -- última revisão usada; cresce a cada item gravado
    revisao bigint not null default 0
);

-- Um código por e-mail: pedir outro substitui o anterior.
create table codigos (
    email text primary key,
    hash bytea not null,
    tentativas int not null default 0,
    expira_em timestamptz not null
);

-- Pedidos recentes, só para limitar os envios.
create table pedidos_codigo (
    id bigint generated always as identity primary key,
    email text not null,
    origem text not null,
    criado_em timestamptz not null default now()
);
create index on pedidos_codigo (email, criado_em);
create index on pedidos_codigo (origem, criado_em);
create index on pedidos_codigo (criado_em);

-- Cada sessão é um aparelho conectado.
create table sessoes (
    id uuid primary key,
    conta_id uuid not null references contas on delete cascade,
    token_hash bytea not null unique,
    nome text not null,
    plataforma text not null check (plataforma in ('android', 'windows', 'linux')),
    usada_em timestamptz not null default now()
);
create index on sessoes (conta_id, usada_em);

-- Os ids vêm dos aparelhos, então só são únicos dentro da conta.
create table objetivos (
    conta_id uuid not null references contas on delete cascade,
    id uuid not null,
    titulo text not null,
    descricao text not null,
    mes int not null check (mes between 1 and 12),
    status text not null check (status in ('pendente', 'em_andamento', 'concluido')),
    ordem int not null check (ordem >= 0),
    excluido boolean not null,
    revisao bigint not null,
    primary key (conta_id, id)
);
create index on objetivos (conta_id, revisao);

create table lembretes (
    conta_id uuid not null references contas on delete cascade,
    id uuid not null,
    objetivo_id uuid not null,
    -- hora local de quem recebe o aviso, sem fuso
    data_hora timestamp not null,
    repeticao text not null check (repeticao in ('nenhuma', 'diaria', 'semanal', 'mensal')),
    ativo boolean not null,
    excluido boolean not null,
    revisao bigint not null,
    primary key (conta_id, id),
    foreign key (conta_id, objetivo_id) references objetivos (conta_id, id) on delete cascade
);
create index on lembretes (conta_id, revisao);
create index on lembretes (conta_id, objetivo_id);
