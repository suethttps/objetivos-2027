# Dados e sincronização

Os limites e formatos exatos estão no [contrato da API](../contracts/openapi.yaml).

## Objetivo

| Campo | Descrição |
|---|---|
| `id` | UUID gerado no aparelho |
| `titulo` | Obrigatório |
| `descricao` | Opcional |
| `mes` | 1 a 12, sempre em 2027 |
| `status` | `pendente`, `em_andamento` ou `concluido` |
| `ordem` | Posição dentro do mês |

## Lembrete

| Campo | Descrição |
|---|---|
| `id` | UUID gerado no aparelho |
| `objetivo_id` | Objetivo a que pertence |
| `data_hora` | Data e hora locais do aviso |
| `repeticao` | Nenhuma, diária, semanal ou mensal |
| `ativo` | Liga ou desliga sem excluir |

## Dia

O diário: o que a pessoa fez em cada dia de 2027.

| Campo | Descrição |
|---|---|
| `data` | Dia de 2027. Identifica o item, então há um texto por dia |
| `texto` | Livre, com quebras de linha. Vazio quer dizer nada escrito |

Objetivos e lembretes também guardam a `revisao` recebida da API e a marca de exclusão; o dia, só
a `revisao`. Nos aparelhos
ficam em SQLite; na API, em Postgres.

## Sincronização

A sincronização é feita **item por item**:

1. O app salva a mudança no aparelho e a marca como pendente.
2. Com conta e internet, envia as pendentes e a última revisão que recebeu.
3. A API grava cada uma e dá a ela uma nova revisão.
4. Na mesma resposta, a API devolve tudo o que mudou desde aquela revisão.

Regras:

- **Conflito:** se o mesmo item mudou em dois aparelhos, vale a última alteração que
  chegou à API.
- **Diário:** a regra do conflito vale para o dia inteiro. Se dois aparelhos sem internet
  escrevem no mesmo dia, fica o texto do que sincronizar por último.
- **Exclusão:** o item fica marcado como excluído, para não reaparecer por outro aparelho.
- **Objetivo excluído:** os lembretes dele são excluídos junto. Um lembrete criado depois,
  por um aparelho que ainda não sabia, volta excluído.
- **Tudo ou nada:** se um item enviado for inválido, nenhum do mesmo envio é gravado.
- **Páginas:** cada resposta traz até 500 itens. Um lembrete pode chegar antes do objetivo
  dele, então o app só deve ligar os dois depois de receber tudo.
- **Primeiro login:** os objetivos do aparelho são somados aos da conta. No diário, um dia
  escrito nos dois lados fica com o texto da conta e, abaixo, as linhas que só o aparelho
  tinha. Nada é apagado.
