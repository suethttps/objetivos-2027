# Ambiente de desenvolvimento

O projeto fica no WSL, em `~/pessoal_workspace`, e não em `/mnt/c`, onde a compilação é
bem mais lenta. O mise cuidará das versões e tarefas. **O `mise.toml` ainda não existe**:
os comandos abaixo são os planejados.

| Parte | Compila em | Testa em |
|---|---|---|
| API | WSL | WSL, com Postgres e Mailpit no Docker |
| Android | WSL, com Gradle | Emulador no Windows ou celular |
| Windows | WSL, com o .NET SDK | Windows |
| Linux | WSL | Janela pelo WSLg |

## Windows: `mise run windows:dev`

Compila o `.exe` no WSL, copia para uma pasta do Windows e abre o app.

- **Verificado:** o WSL executa programas do Windows.
- **Falta verificar:** compilar o WPF no WSL. O projeto precisará de
  `EnableWindowsTargeting`.

Para depurar com breakpoints ou usar o editor visual, usar o Visual Studio no Windows.

## Android: `mise run android:dev`

Abre o emulador no Windows, compila no WSL e instala com o `adb.exe` do Windows. Esse
fluxo **ainda não foi testado**.

Preparação, uma única vez: instalar o Android Studio no Windows e criar um celular virtual
chamado `objetivos` no *Device Manager*. Depois, o emulador abre sozinho pelo PowerShell:

```powershell
& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd objetivos
```

No emulador, a API fica em `http://10.0.2.2:8080`.

## Linux

Pacotes necessários, ainda não instalados:

```bash
sudo apt install build-essential pkgconf libgtk-4-dev libadwaita-1-dev
```

## Memória

A máquina tem cerca de 16 GB, com 7 GB para o WSL. O emulador costuma usar de 2 a 4 GB. Se
pesar, feche-o durante compilações grandes.
