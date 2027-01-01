# Dados e sincronização

Desenho inicial, a confirmar no desenvolvimento da API.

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

Os dois também guardam a `revisao` recebida da API e a marca de exclusão. Nos aparelhos
ficam em SQLite; na API, em Postgres.

## Sincronização

A sincronização é feita **item por item**:

1. O app salva a mudança no aparelho e a marca como pendente.
2. Com conta e internet, envia as pendentes.
3. A API grava cada uma e dá a ela uma nova revisão.
4. O app pede o que mudou desde a última revisão que recebeu.

Regras:

- **Conflito:** se o mesmo item mudou em dois aparelhos, vale a última alteração que
  chegou à API.
- **Exclusão:** o item fica marcado como excluído, para não reaparecer por outro aparelho.
- **Primeiro login:** os objetivos do aparelho são somados aos da conta. Nada é apagado.
