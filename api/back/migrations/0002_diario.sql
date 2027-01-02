-- O que a pessoa fez em cada dia. A data é a identidade: um dia sem texto fica vazio, não some.
create table dias (
    conta_id uuid not null references contas on delete cascade,
    data date not null check (data between '2027-01-01' and '2027-12-31'),
    texto text not null,
    revisao bigint not null,
    primary key (conta_id, data)
);
create index on dias (conta_id, revisao);
