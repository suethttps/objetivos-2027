# Objetivos 2027

Aplicativo de lembretes de objetivos para 2027, organizados por mês, com apps nativos
para Android, Windows e Linux. Funciona sem internet e sem conta; a conta é opcional e
serve para ver os mesmos objetivos em todos os aparelhos.

> **Situação:** base pronta (mise, Docker e contrato da API). Nem a API nem os apps foram
> desenvolvidos ainda. O nome do projeto é provisório.

| Parte | Tecnologia | Pasta |
|---|---|---|
| API | Rust, Axum, Postgres | `api/back` |
| Android | Kotlin, Jetpack Compose | `app/android` |
| Windows | C#, WPF (proposta) | `app/windows` |
| Linux | Rust, GTK4, Relm4 | `app/linux` |

## Começando

Requisitos: `mise` e `docker` com o plugin `compose`.

```bash
mise trust             # só na primeira vez
mise install
mise run infra:up      # Postgres e Mailpit
mise run contrato:check
```

O [contrato da API](contracts/openapi.yaml) descreve as rotas que a API vai oferecer.

## Documentação

- [Arquitetura](docs/arquitetura.md): partes do sistema, pastas e decisões
- [Dados e sincronização](docs/dados-e-sincronizacao.md)
- [Login](docs/login.md): código por e-mail
- [Lembretes](docs/lembretes.md): como cada plataforma avisa
- [Ambiente de desenvolvimento](docs/desenvolvimento.md): WSL, Windows e emulador
- [Etapas](docs/etapas.md): ordem do trabalho e pontos em aberto
