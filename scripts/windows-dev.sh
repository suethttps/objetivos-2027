#!/usr/bin/env bash
# Compila o app Windows no WSL, copia para a pasta do usuário no Windows e abre.
# Argumentos vão para o app, como: mise run windows:dev -- --dados 'C:\temp\teste'
set -euo pipefail
cd "$(dirname "$0")/.."

dotnet build app/windows/App -v quiet

perfil=$(cd /mnt/c && /mnt/c/Windows/System32/cmd.exe /c 'echo %USERPROFILE%' </dev/null | tr -d '\r')
destino="$(wslpath "$perfil")/Objetivos2027-dev"
# o Windows não deixa trocar arquivos de um app aberto
if (cd /mnt/c && /mnt/c/Windows/System32/taskkill.exe /IM Objetivos2027.exe </dev/null >/dev/null 2>&1); then sleep 2; fi
mkdir -p "$destino"
rsync -rt --delete app/windows/App/bin/Debug/net10.0-windows10.0.19041.0/win-x64/ "$destino/"
echo "Abrindo $perfil\\Objetivos2027-dev\\Objetivos2027.exe"
cd "$destino"
nohup ./Objetivos2027.exe "$@" </dev/null >/dev/null 2>&1 &
