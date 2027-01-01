# Lembretes

Cada app agenda os próprios avisos, sem depender da API nem da internet. A meta é avisar
mesmo com o app fechado.

| Plataforma | Como | Atenção |
|---|---|---|
| Android | `AlarmManager` | Hora exata pode exigir permissão. Os alarmes precisam ser refeitos quando o aparelho reinicia |
| Windows | Notificação agendada no sistema | A confirmar com o app WPF instalado |
| Linux | Temporizador do systemd chama o app com `--remind` | Exige uma sessão gráfica com serviço de notificações |

Quando a sincronização traz mudanças, o app refaz os agendamentos do aparelho.

Com o mesmo objetivo em vários aparelhos, todos avisam. Evitar avisos repetidos é um
ponto em aberto.

## Onde testar

- **Android:** emulador no dia a dia. Celular real antes de cada versão, porque alguns
  fabricantes atrasam apps em segundo plano.
- **Windows:** com o app instalado, no próprio Windows.
- **Linux:** em um Linux com área de trabalho ou máquina virtual. No WSL verificado não
  havia serviço de notificações.
