#!/usr/bin/env bash
# Gera os arquivos para baixar, em dist/. Veja docs/entrega.md.
#   pacotes.sh deb|exe|apk 1.2.3
set -euo pipefail
cd "$(dirname "$0")/.."

tipo="${1:-}" versao="${2:-}"
[[ "$versao" =~ ^[0-9]{1,2}\.[0-9]{1,2}\.[0-9]{1,2}$ ]] || { echo "Uso: $0 deb|exe|apk 1.2.3" >&2; exit 2; }
mkdir -p dist
saida="$PWD/dist/Objetivos2027-$versao"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT

case "$tipo" in
  deb)
    cargo build --release --locked -p objetivos2027
    raiz="$temp/debian/objetivos2027"
    install -Dm755 target/release/objetivos2027 "$raiz/usr/bin/objetivos2027"
    strip "$raiz/usr/bin/objetivos2027"
    install -Dm644 app/linux/pacote/objetivos2027.desktop "$raiz/usr/share/applications/objetivos2027.desktop"
    install -Dm644 app/linux/app/icones/objetivos2027.svg "$raiz/usr/share/icons/hicolor/scalable/apps/objetivos2027.svg"
    # descobre de quais pacotes o programa depende, e em qual versão
    echo "Source: objetivos2027" > "$temp/debian/control"
    depende="$(cd "$temp" && dpkg-shlibdeps -O debian/objetivos2027/usr/bin/objetivos2027 2> /dev/null | sed 's/^shlibs:Depends=//')"
    [[ -n "$depende" ]] || { echo "Não consegui listar as dependências." >&2; exit 1; }
    mkdir "$raiz/DEBIAN"
    cat > "$raiz/DEBIAN/control" <<FIM
Package: objetivos2027
Version: $versao
Architecture: amd64
Maintainer: suethttps <suethttps@users.noreply.github.com>
Installed-Size: $(du -sk "$raiz/usr" | cut -f1)
Depends: $depende
Recommends: systemd, gnome-keyring | kwalletmanager
Section: utils
Priority: optional
Homepage: https://github.com/suethttps/objetivos-2027
Description: Caderno de objetivos para 2027
 Objetivos organizados por mês, com lembretes e diário. Funciona sem internet e sem conta.
FIM
    dpkg-deb --root-owner-group --build "$raiz" "$saida-linux-amd64.deb"
    ;;
  exe)
    dotnet publish app/windows/App -c Release -p:Version="$versao" -p:DebugType=none -o "$temp/app" -v quiet
    makensis -V2 -WX -DVERSAO="$versao" -DORIGEM="$temp/app" -DSAIDA="$saida-windows-instalador.exe" app/windows/instalador.nsi
    ;;
  apk)
    (cd app/android && gradle :app:assembleRelease -PversaoApp="$versao")
    cp app/android/app/build/outputs/apk/release/app-release.apk "$saida-android.apk"
    ;;
  *) echo "Uso: $0 deb|exe|apk 1.2.3" >&2; exit 2 ;;
esac
ls -lh "$saida"*
