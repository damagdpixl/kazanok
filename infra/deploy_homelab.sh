#!/usr/bin/env bash
# Ship Cooker to the homelab: build here, run there. The t630 does not compile anything.
#
#   bash infra/deploy_homelab.sh            # build server (+ocr if missing), save, load, restart
#   bash infra/deploy_homelab.sh --ocr      # force-rebuild the OCR image too
#
# Images are built on this PC with the same Dockerfiles the homelab uses, then streamed over ssh
# (`docker save | ssh docker load`). The homelab starts them with --no-build.
set -euo pipefail

HOST="${HOST:-hpt630}"
DIR=/DATA/AppData/cooker
cd "$(dirname "$0")/.."

echo "== build (PC)"
docker build -q -f infra/Dockerfile.server -t cooker-server:local .
if [ "${1:-}" = "--ocr" ] || ! docker image inspect cooker-ocr:local >/dev/null 2>&1; then
  docker build -q -f infra/Dockerfile.ocr -t cooker-ocr:local .
fi

echo "== vault"
rsync -a --delete "$HOME/Documents/Obsidian/Default/00 Cooking/" "$HOST:$DIR/vault/" || echo "vault: rsync failed (folder missing?)"

echo "== ship"
docker save cooker-server:local cooker-ocr:local \
  | ssh -o BatchMode=yes "$HOST" 'docker load' | tail -2

echo "== restart on $HOST"
ssh -o BatchMode=yes "$HOST" "cd $DIR && docker compose -f docker-compose.homelab.yml up -d --no-build --force-recreate cooker ocr"
sleep 4
ssh -o BatchMode=yes "$HOST" 'curl -s -m 5 http://127.0.0.1:8790/api/health; echo'
