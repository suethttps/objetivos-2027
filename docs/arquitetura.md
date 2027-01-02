# Arquitetura

## Visão geral

Três apps nativos independentes e uma API. Cada app guarda os dados no próprio aparelho;
a API só é usada por quem entra na conta.

```mermaid
flowchart LR
    A["Android<br/>Kotlin + Compose"] --> API
    W["Windows<br/>C# + WPF"] --> API
    L["Linux<br/>Rust + GTK4"] --> API
    API["API<br/>Rust + Axum"] --> PG[("Postgres")]
    API -->|código de login| SMTP["Serviço de e-mail"]
```

## Pastas

| Pasta | Conteúdo |
|---|---|
| `api/back/` | API: contas, objetivos, lembretes e sincronização |
| `app/android/` | App Android |
| `app/windows/` | App Windows |
| `app/linux/` | App Linux |
| `crates/core/` | Modelos e regras em Rust usados pela API e pelo app Linux |
| `contracts/` | [Contrato OpenAPI](../contracts/openapi.yaml) da API e, depois, casos de teste comuns aos três apps |
| `deploy/` | Publicação da API: [entrega](entrega.md) |
| `docs/` | Documentação |
| `scripts/` | Scripts chamados pelas tarefas do mise |
| `refs/` | Referências locais para assistentes de IA; o conteúdo fica fora do git |

A organização das pastas segue a do projeto buildframes. Só isso vem de lá: os apps, os
dados e o login são próprios deste projeto.

## Decisões

| Decisão | Motivo |
|---|---|
| Um app nativo por plataforma, sem Tauri | Escolha do projeto. Custo aceito: cada tela é feita três vezes |
| Dados primeiro no aparelho | Funciona sem internet e sem conta |
| Conta opcional | Serve só para sincronizar |
| Conflitos resolvidos pela API | Evita repetir a regra em três linguagens |
| Clientes C# e Kotlin escritos à mão | São poucas rotas; um teste confere contra a API real |
| Jetpack Compose no Android | Visual próprio sem depender das telas prontas do sistema |
| WPF no Windows | Maduro e compilável no WSL |
| Visual de caderno | Cada mês abre em duas páginas, objetivos e diário, com cor e desenho próprios. Tudo é escrito direto na linha |
| GTK4 com Relm4 no Linux | Visual nativo e componentes prontos, como calendário |
