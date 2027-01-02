# Objetivos 2027

Aplicativo de objetivos para 2027, organizados por mês, com lembretes e diário. Tem apps
nativos para Android, Windows e Linux. Funciona sem internet e sem conta; a conta é
opcional e serve para ver os mesmos objetivos em todos os aparelhos.

**[Baixar para Windows, Android ou Linux](https://github.com/suethttps/objetivos-2027/releases/latest)**

> O nome do projeto é provisório.

| Parte | Tecnologia | Pasta |
|---|---|---|
| API | Rust, Axum, Postgres | `api/back` |
| Android | Kotlin, Jetpack Compose | `app/android` |
| Windows | C#, WPF | `app/windows` |
| Linux | Rust, GTK4, Relm4 | `app/linux` |

## Começando

Requisitos: `mise` e `docker` com o plugin `compose`.

```bash
mise trust             # só na primeira vez
mise install
mise run api:dev       # sobe Postgres e Mailpit e roda a API
mise run windows:dev   # em outro terminal: abre o app no Windows
mise run linux:dev     # ou o app Linux, que precisa do GTK4
mise run android:dev   # ou o app Android, que precisa do SDK e do emulador
```

A API fica em http://localhost:8080 e os códigos de login aparecem no Mailpit, em
http://localhost:8026. As rotas estão no [contrato da API](contracts/openapi.yaml).

## Documentação

- [Arquitetura](docs/arquitetura.md): partes do sistema, pastas e decisões
- [Dados e sincronização](docs/dados-e-sincronizacao.md)
- [Login](docs/login.md): código por e-mail
- [Lembretes](docs/lembretes.md): como cada plataforma avisa
- [Ambiente de desenvolvimento](docs/desenvolvimento.md): WSL, Windows e emulador
- [Entrega](docs/entrega.md): servidor da API e instaladores
- [Etapas](docs/etapas.md): ordem do trabalho e pontos em aberto
