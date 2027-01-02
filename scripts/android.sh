#!/usr/bin/env bash
# Instala o app no emulador ou celular ligado ao Windows. Veja docs/desenvolvimento.md.
#   android.sh dev       compila, instala e abre
#   android.sh testes    usa o app de verdade; o que vier depois vai para o `am instrument`
set -euo pipefail
cd "$(dirname "$0")/../app/android"

pacote=app.objetivos2027
apks=app/build/outputs/apk

if [[ -n "${WSL_DISTRO_NAME:-}" ]]; then
  # o emulador roda no Windows, então o adb também é o de lá
  sdk="$(wslpath "$(cd /mnt/c && cmd.exe /c 'echo %LOCALAPPDATA%' 2>/dev/null | tr -d '\r')")/Android/Sdk"
  adb="$sdk/platform-tools/adb.exe"
  emulador="$sdk/emulator/emulator.exe"
  caminho() { wslpath -w "$1"; }
else
  adb="$ANDROID_HOME/platform-tools/adb"
  emulador="$ANDROID_HOME/emulator/emulator"
  caminho() { echo "$1"; }
fi
[[ -x "$adb" ]] || { echo "Não achei o adb em $adb. Instale o Android Studio." >&2; exit 1; }

# sem isto, o adb consome a entrada do terminal
adb() { "$adb" "$@" </dev/null; }

ligar() {
  if ! adb devices | tr -d '\r' | grep -q 'device$'; then
    echo "Ligando o celular virtual objetivos..."
    (cd "$(dirname "$emulador")" && setsid "$emulador" -avd objetivos >/dev/null 2>&1 </dev/null &)
  fi
  for _ in $(seq 90); do
    [[ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]] && return
    sleep 2
  done
  echo "O celular virtual não ligou a tempo." >&2
  exit 1
}

case "${1:-dev}" in
  dev)
    gradle :app:assembleDebug
    ligar
    adb install -r "$(caminho $apks/debug/app-debug.apk)"
    adb shell am start -n $pacote/objetivos.app.MainActivity
    ;;
  testes)
    shift
    gradle :app:assembleDebug :app:assembleDebugAndroidTest
    ligar
    adb install -r "$(caminho $apks/debug/app-debug.apk)"
    adb install -r "$(caminho $apks/androidTest/debug/app-debug-androidTest.apk)"
    saida="$(adb shell am instrument -w "$@" $pacote.test/objetivos.app.Executor | tee /dev/stderr)"
    # o `am instrument` termina sem erro mesmo quando um teste falha
    grep -q '^OK (' <<<"$saida"
    ;;
  *)
    echo "Uso: $0 dev | testes" >&2
    exit 2
    ;;
esac
