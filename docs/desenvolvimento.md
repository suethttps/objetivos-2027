# Ambiente de desenvolvimento

O projeto fica no WSL, em `~/pessoal_workspace`, e não em `/mnt/c`, onde a compilação é
bem mais lenta. O mise cuida das versões e tarefas.

## Tarefas disponíveis

| Comando | O que faz |
|---|---|
| `mise run api:dev` | Sobe a infra e roda a API, reiniciando ao salvar |
| `mise run windows:dev` | Compila o app Windows e abre no Windows |
| `mise run windows:check` | Compila o app Windows sem abrir |
| `mise run windows:tests` | Testes do app Windows |
| `mise run linux:dev` | Compila e abre o app Linux |
| `mise run linux:check` | Lint do app Linux |
| `mise run linux:tests` | Usa o app Linux sozinho, em uma janela que abre por cerca de 20 segundos |
| `mise run android:dev` | Compila o app Android e abre no emulador ou celular |
| `mise run android:check` | Lint do app Android e testes dos dados dele |
| `mise run android:tests` | Usa o app Android sozinho, no emulador ou celular, por cerca de 1 minuto |
| `mise run check` | Formatação, lint da API e dos dados do app Linux, e contrato |
| `mise run tests` | Testes da API, com um banco temporário para cada um, e dos dados do app Linux |
| `mise run infra:up` | Sobe Postgres e Mailpit |
| `mise run infra:db` | Sobe só o Postgres |
| `mise run infra:down` | Derruba os dois e mantém os dados do banco |
| `mise run infra:reset` | Derruba e **apaga** os dados do banco, depois de confirmar |
| `mise run infra:logs` | Acompanha os logs |
| `mise run db:psql` | Abre o banco no terminal |
| `mise run contrato:check` | Valida o contrato da API |

| Serviço | Endereço |
|---|---|
| API | http://localhost:8080/api/health |
| Postgres | `postgres://objetivos:objetivos@localhost:5433/objetivos` |
| Mailpit, e-mails capturados | http://localhost:8026 |
| Mailpit, SMTP | `localhost:1026` |

Os serviços só aceitam conexões desta máquina. As portas diferem das usadas pelo
buildframes, para os dois projetos rodarem juntos. Para mudar algum valor, copie
`.env-example` para `.env`.

O CI do GitHub roda as verificações e os testes da API e dos apps em cada PR e na `master`.

## Variáveis da API

Os valores de desenvolvimento estão no `mise.toml`. Nos apps, a versão de desenvolvimento usa a
API desta máquina, e a de publicação, a do servidor.

| Variável | Descrição |
|---|---|
| `DATABASE_URL` | Conexão com o Postgres. Obrigatória |
| `SEGREDO_CODIGOS` | Chave que protege os códigos no banco, com 32 caracteres ou mais. Obrigatória e secreta em produção |
| `API_ENDERECO` | Endereço e porta. Padrão `127.0.0.1:8080` |
| `PROXY_CONFIAVEL` | `on` só atrás de um proxy que acrescente o IP em `X-Forwarded-For`. Padrão `off` |
| `SMTP_HOST`, `SMTP_PORT`, `MAIL_FROM` | Servidor e remetente do e-mail. Obrigatórias |
| `SMTP_TLS` | `starttls` (padrão), `tls` ou `off` |
| `SMTP_USER`, `SMTP_PASSWORD` | Acesso ao servidor de e-mail, se ele exigir |
| `RUST_LOG` | Nível dos logs |

## Onde cada parte compila

| Parte | Compila em | Testa em |
|---|---|---|
| API | WSL | WSL, com Postgres e Mailpit no Docker |
| Android | WSL, com Gradle | Emulador no Windows ou celular |
| Windows | WSL, com o .NET SDK | Windows |
| Linux | WSL | Janela pelo WSLg |

## Windows: `mise run windows:dev`

Compila o `.exe` no WSL, copia para uma pasta do Windows e abre o app.

O app fica em `%USERPROFILE%\Objetivos2027-dev` e leva o .NET junto, então nada precisa ser
instalado no Windows. Os dados ficam em `%LOCALAPPDATA%\Objetivos2027`.

| Opção | O que faz |
|---|---|
| `--dados PASTA` | Usa outra pasta de dados e outra sessão, para testes |
| `--desinstalar` | Cancela os avisos agendados e sai |
| Variável `OBJETIVOS_API` | Endereço da API. Padrão `http://localhost:8080` |

| Pasta | Conteúdo |
|---|---|
| `app/windows/App` | O caderno, avisos e cofre do Windows. Cores e desenhos dos meses em `Folhas.cs` |
| `app/windows/Nucleo` | Dados locais, sincronização, agenda, listas coladas e datas escritas no texto, sem depender do Windows |
| `app/windows/Testes` | Testes do núcleo, que rodam no WSL |

Um dos testes usa a API real e só roda com ela no ar e estas variáveis definidas:
`OBJETIVOS_API_TESTE=http://localhost:8080 MAILPIT_TESTE=http://localhost:8026`.

Para depurar com breakpoints ou usar o editor visual, usar o Visual Studio no Windows.

## Android: `mise run android:dev`

Compila no WSL, abre o emulador no Windows, se não houver um aparelho ligado, e instala com o
`adb.exe` do Windows.

Preparação, uma única vez:

1. Instalar o Android Studio no Windows e criar um celular virtual chamado `objetivos` no
   *Device Manager*.
2. No WSL, pôr as [ferramentas de linha de comando](https://developer.android.com/studio#command-line-tools-only)
   em `~/Android/Sdk/cmdline-tools/latest` e instalar o que a compilação usa:

```bash
mise exec -- ~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager \
  "platforms;android-37.2" "build-tools;36.1.0" "platform-tools"
```

A variável `OBJETIVOS_API`, na compilação, muda o endereço da API. O padrão,
`http://10.0.2.2:8080`, é o computador visto pelo emulador.

Os testes usam dados separados dos seus. O de login só vai até o fim com a API no ar:

```bash
mise run android:tests -e api http://10.0.2.2:8080 -e mailpit http://10.0.2.2:8026
```

| Pasta | Conteúdo |
|---|---|
| `app/android/app` | O caderno, avisos e cofre do Android |
| `app/android/nucleo` | Dados locais, sincronização, agenda, listas coladas e datas escritas no texto, sem depender do Android |

## Linux: `mise run linux:dev`

Pacotes necessários, uma única vez:

```bash
sudo apt install build-essential pkgconf libgtk-4-dev libadwaita-1-dev
```

No WSL, a janela aparece no Windows. Os dados ficam em `~/.local/share/objetivos2027`. As
opções `--dados` e `--desinstalar` e a variável `OBJETIVOS_API` são as mesmas do Windows:

```bash
mise run linux:dev --dados /tmp/teste
```

| Pasta | Conteúdo |
|---|---|
| `app/linux/app` | O caderno, avisos e cofre do Linux |
| `app/linux/nucleo` | Dados locais, sincronização, agenda, listas coladas e datas escritas no texto, sem depender do GTK |
| `contracts/folhas.json` | Cores e desenhos dos meses |

## Memória

A máquina tem cerca de 16 GB, com 7 GB para o WSL. O emulador costuma usar de 2 a 4 GB. Se
pesar, feche-o durante compilações grandes.
