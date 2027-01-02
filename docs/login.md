# Login

A conta é opcional e não tem senha: a pessoa digita no app um código recebido por e-mail.

```mermaid
sequenceDiagram
    participant P as App
    participant API
    participant E as E-mail
    P->>API: pede o código para um e-mail
    API->>E: envia 6 dígitos
    P->>API: envia o código digitado
    API-->>P: sessão do aparelho
```

Se a conta não existir, ela é criada ao confirmar o código.

## Regras

- O código vale 10 minutos, serve uma vez e aceita até 5 tentativas.
- Por hora, são até 5 envios para cada e-mail e 30 para cada endereço IP (no IPv6, cada
  rede /64).
- A resposta ao pedido de código é a mesma, exista a conta ou não.
- A API guarda só o hash da sessão e um HMAC do código, feito com a chave
  `SEGREDO_CODIGOS`.
- A sessão não vence. Cada conta tem até 100 aparelhos; depois disso, sai o que não é
  usado há mais tempo.
- A pessoa pode desconectar um aparelho ou excluir a conta e os dados dela.

## Onde cada app guarda a sessão

| App | Local |
|---|---|
| Android | Arquivo cifrado com uma chave do Keystore, fora das cópias de segurança |
| Windows | Gerenciador de Credenciais |
| Linux | Secret Service. Sem ele, como no WSL, um arquivo que só o usuário lê |

## Envio de e-mail

- **Desenvolvimento:** Mailpit no Docker, que captura as mensagens sem enviá-las.
- **Produção:** SMTP configurado [no servidor](entrega.md#e-mail).
