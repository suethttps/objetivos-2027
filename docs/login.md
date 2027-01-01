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
- Há limite de envios por e-mail e por endereço IP.
- A resposta ao pedido de código é a mesma, exista a conta ou não.
- A API guarda só o hash do código e da sessão.
- A pessoa pode desconectar um aparelho ou excluir a conta e os dados dela.

## Onde cada app guarda a sessão

| App | Local |
|---|---|
| Android | Protegida por chave do Keystore |
| Windows | Gerenciador de Credenciais |
| Linux | Secret Service |

## Envio de e-mail

- **Desenvolvimento:** Mailpit no Docker, que captura as mensagens sem enviá-las.
- **Produção:** serviço SMTP e domínio, **ainda não escolhidos**.
