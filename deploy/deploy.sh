#!/usr/bin/env bash
# Roda NO SERVIDOR. Troca a versão da API e volta sozinho para a anterior se a nova não responder.
#
#   ./deploy.sh <commit>    sobe a imagem daquele commit
#   ./deploy.sh voltar      volta para a versão anterior
#   ./deploy.sh reiniciar   relê o .env.smtp
#
# A chave do GitHub só pode chamar este script (veja docs/entrega.md): o que ela pede chega em
# SSH_ORIGINAL_COMMAND, e o token para baixar a imagem, na entrada.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

REPOSITORIO=ghcr.io/suethttps/objetivos-api
HISTORICO=.historico # versões que subiram com sucesso; a atual é a última linha
SAUDE=http://127.0.0.1:3014/api/health

pedido="${SSH_ORIGINAL_COMMAND:-${1:-}}"
[[ "$pedido" =~ ^([0-9a-f]{40}|voltar|reiniciar)$ ]] || { echo "uso: deploy.sh <commit> | voltar | reiniciar" >&2; exit 2; }
exec 9> .trava
flock -w 300 9

touch "$HISTORICO"
if [[ ! -f .env ]]; then
  (umask 077 && printf 'POSTGRES_PASSWORD=%s\nSEGREDO_CODIGOS=%s\n' "$(openssl rand -hex 24)" "$(openssl rand -hex 32)" > .env)
fi
if [[ ! -f .env.smtp ]]; then
  # sem e-mail configurado a API sobe igual: só o pedido de código falha
  (umask 077 && printf 'SMTP_HOST=nao-configurado.invalid\nSMTP_PORT=587\nMAIL_FROM=nao-responda@nao-configurado.invalid\n' > .env.smtp)
fi

atual="$(tail -n 1 "$HISTORICO")"
case "$pedido" in
  voltar)
    novo="$(tail -n 2 "$HISTORICO" | head -n 1)"
    [[ "$novo" != "$atual" ]] || { echo "Não há versão anterior." >&2; exit 1; }
    ;;
  reiniciar) novo="$atual"; [[ -n "$novo" ]] || { echo "Nada no ar." >&2; exit 1; } ;;
  *) novo="$pedido" ;;
esac

baixar() {
  docker image inspect "$REPOSITORIO:$1" > /dev/null 2>&1 && return
  # credenciais só desta execução, longe das dos outros projetos do servidor
  local credenciais r=0
  credenciais="$(mktemp -d)"
  if [[ -n "${SSH_ORIGINAL_COMMAND:-}" ]]; then
    docker --config "$credenciais" login ghcr.io -u github --password-stdin > /dev/null 2>&1 || r=1
  fi
  [[ $r != 0 ]] || docker --config "$credenciais" pull -q "$REPOSITORIO:$1" > /dev/null || r=1
  rm -rf "$credenciais"
  return $r
}

subir() {
  IMAGEM="$REPOSITORIO:$1" docker compose -p objetivos2027-prod up -d --force-recreate --no-deps api || return 1
  for _ in $(seq 30); do
    curl -fsS -m 3 -o /dev/null "$SAUDE" 2> /dev/null && return
    sleep 1
  done
  return 1
}

baixar "$novo" || { echo "Não consegui baixar a versão $novo." >&2; exit 1; }
IMAGEM="$REPOSITORIO:$novo" docker compose -p objetivos2027-prod up -d --wait db

if subir "$novo"; then
  if [[ "$pedido" == voltar ]]; then
    sed -i '$d' "$HISTORICO"
  elif [[ "$novo" != "$atual" ]]; then
    echo "$novo" >> "$HISTORICO"
  fi
  # guarda as 3 últimas imagens, e só mexe nas deste projeto
  docker images "$REPOSITORIO" --format '{{.Tag}}' | grep -vxF -f <(tail -n 3 "$HISTORICO") \
    | sed "s|^|$REPOSITORIO:|" | xargs -r docker rmi > /dev/null 2>&1 || true
  echo "No ar: $novo"
  exit 0
fi

# o log do GitHub é público: os detalhes ficam só no servidor
echo "A versão $novo não respondeu. Veja no servidor: docker logs objetivos2027-api" >&2
docker logs --tail 200 objetivos2027-api > ultima-falha.log 2>&1 || true
if [[ -n "$atual" && "$atual" != "$novo" ]]; then
  subir "$atual" && echo "Voltei para $atual" >&2 || echo "ATENÇÃO: a versão anterior também não respondeu." >&2
fi
exit 1
