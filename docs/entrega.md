# Entrega

## API

Roda em contêineres em um servidor próprio, em https://api-objetivos.customshop.com.br.

```mermaid
flowchart LR
    U[Apps] -- HTTPS --> N[nginx do servidor]
    N -- 127.0.0.1:3014 --> A[API]
    A --> P[(Postgres)]
```

O [deploy.yml](../.github/workflows/deploy.yml) roda quando um push na `master` muda `api/` ou
`crates/core/`. Ele testa, gera a imagem no GHCR e pede ao servidor para trocar a versão. Se a
nova não responder, o servidor volta sozinho para a anterior.

O banco não volta: as migrações precisam funcionar também com a versão anterior da API.

### Segredos do GitHub

Ficam no ambiente `producao`, que só a `master` usa.

| Segredo | O que é |
|---|---|
| `DEPLOY_HOST` | IP do servidor |
| `DEPLOY_SSH_KEY` | Chave privada só deste deploy |
| `DEPLOY_KNOWN_HOSTS` | Chave pública do servidor, como `servidor ssh-ed25519 AAAA...` |

No `authorized_keys` do servidor, a chave só pode chamar o `deploy.sh`, que só aceita o número
de um commit, `voltar` ou `reiniciar`:

```text
command="/root/objetivos2027/deploy.sh",restrict ssh-ed25519 AAAA... objetivos2027-deploy
```

### No servidor

Tudo fica em `/root/objetivos2027`. O `.env`, com a senha do banco e o segredo dos códigos, é
criado na primeira vez e só existe lá: perdê-lo é perder o acesso ao banco.

```bash
cd /root/objetivos2027
./deploy.sh voltar        # versão anterior
./deploy.sh reiniciar     # depois de mudar o .env.smtp
docker logs -f objetivos2027-api
docker exec objetivos2027-db pg_dump -U objetivos objetivos | gzip > copia.sql.gz
```

Mudanças na pasta `deploy/` não vão sozinhas: copie os arquivos para o servidor.

### E-mail

Os códigos de login saem pelo SMTP configurado em `.env.smtp`. Sem ele, o pedido de código
responde 503 e o resto funciona.

```bash
SMTP_HOST=smtp.exemplo.com
SMTP_PORT=587
SMTP_TLS=starttls
SMTP_USER=usuario
SMTP_PASSWORD=senha
MAIL_FROM=Objetivos 2027 <nao-responda@exemplo.com>
```

O domínio do remetente precisa de SPF e DKIM, ou o Gmail recusa as mensagens.

## Apps

Uma tag publica a versão em [Releases](https://github.com/suethttps/objetivos-2027/releases), com
os três instaladores e um `SHA256SUMS.txt`:

```bash
git tag v0.1.0
git push origin v0.1.0
```

| Arquivo | Conteúdo |
|---|---|
| `windows-instalador.exe` | NSIS. Instala só para a pessoa, sem pedir administrador, com o .NET junto |
| `linux-amd64.deb` | Ubuntu 24.04, Debian 13 ou mais novos |
| `android.apk` | Android 8 ou mais novo |

Para gerar um deles aqui, em `dist/`: `mise exec -- ./scripts/pacotes.sh deb 0.1.0`, ou `exe`, que
precisa do `nsis`, ou `apk`.

Os apps não se atualizam sozinhos. Instalar a versão nova por cima mantém os dados.

O Windows avisa que não conhece o instalador, porque ele não tem um certificado pago.

### Chave do APK

O Android só aceita uma atualização assinada com a mesma chave. Ela fica nos segredos
`ANDROID_CHAVE_BASE64` e `ANDROID_CHAVE_SENHA` do ambiente `lancamento`, que só as tags `v*`
usam. **Guarde uma cópia fora do GitHub**: sem ela, quem já instalou teria de desinstalar e
perder os dados do aparelho para receber uma versão nova.
