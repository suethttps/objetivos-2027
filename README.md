# Objetivos 2027

Aplicativo de lembretes de objetivos para 2027, organizados por mês, com apps nativos
para Android, Windows e Linux. Funciona sem internet e sem conta; a conta é opcional e
serve para ver os mesmos objetivos em todos os aparelhos.

> **Situação:** só documentação. Nenhum app foi desenvolvido ainda. O nome do projeto é
> provisório.

| Parte | Tecnologia | Pasta |
|---|---|---|
| API | Rust, Axum, Postgres | `api/back` |
| Android | Kotlin, Jetpack Compose | `app/android` |
| Windows | C#, WPF (proposta) | `app/windows` |
| Linux | Rust, GTK4, Relm4 | `app/linux` |

## Documentação

- [Arquitetura](docs/arquitetura.md): partes do sistema, pastas e decisões
- [Dados e sincronização](docs/dados-e-sincronizacao.md)
- [Login](docs/login.md): código por e-mail
- [Lembretes](docs/lembretes.md): como cada plataforma avisa
- [Ambiente de desenvolvimento](docs/desenvolvimento.md): WSL, Windows e emulador
- [Etapas](docs/etapas.md): ordem do trabalho e pontos em aberto
