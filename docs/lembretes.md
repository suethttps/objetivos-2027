# Lembretes

Cada app agenda os próprios avisos, sem depender da API nem da internet. A meta é avisar
mesmo com o app fechado.

| Plataforma | Como | Atenção |
|---|---|---|
| Android | `AlarmManager`, só com o próximo aviso; ao tocar, ele agenda o seguinte | Sem a permissão de hora exata, que a pessoa liga na janela do objetivo, pode atrasar. É refeito quando o aparelho reinicia ou muda de hora |
| Windows | Notificação agendada no sistema | Os que se repetem ficam agendados por 60 dias; cada abertura do app renova o prazo |
| Linux | Temporizador do systemd chama o app com `--remind` | Exige uma sessão gráfica com serviço de notificações |

Objetivos concluídos não avisam.

Quando a sincronização traz mudanças, o app refaz os agendamentos do aparelho.

Com o mesmo objetivo em vários aparelhos, todos avisam. Evitar avisos repetidos é um
ponto em aberto.

## Data escrita no texto

A data escrita no título cria o lembrete, sem abrir outra janela:

| Texto | Lembrete |
|---|---|
| `todo domingo às 18h`, `toda terça-feira 7:30` | Toda semana |
| `todo dia 7h`, `todos os dias às 7h` | Todo dia |
| `todo dia 5` | Todo mês, no dia 5 |
| `dia 12 às 10h` | Uma vez, no dia 12 do mês do objetivo |
| `hoje às 18h`, `amanhã 9h` | Uma vez, contando do dia em que foi escrito |

- Sem hora, vale 9h. Só a primeira data do texto conta.
- O que se repete começa no mês do objetivo e vai até ele ser concluído.
- Mudar a data no texto muda o lembrete, e tirá-la apaga o lembrete. Mudar o resto do texto
  não mexe nele, nem traz de volta um lembrete apagado à mão.
- Esse lembrete tem um id calculado a partir do id do objetivo. Todos os
  apps usam a mesma conta, para não criar um segundo lembrete. Os exemplos que os testes dos
  apps conferem ficam em `contracts/casos`.
- O aviso mostra o texto sem a data.

Outros lembretes do mesmo objetivo continuam possíveis pela janela de detalhes.

## Onde testar

- **Android:** emulador no dia a dia. Celular real antes de cada versão, porque alguns
  fabricantes atrasam apps em segundo plano. Verificado no emulador: o aviso aparece com o app
  fechado, e o alarme volta depois de reiniciar.
- **Windows:** no próprio Windows. Verificado: o aviso aparece com o app fechado.
- **Linux:** em um Linux com área de trabalho ou máquina virtual. O WSL não mostra
  notificações. Nele foi verificado, com um serviço de notificações de teste, que o systemd
  chama o app fechado na hora certa e que o clique abre o mês.
