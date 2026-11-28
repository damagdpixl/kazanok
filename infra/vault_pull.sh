#!/usr/bin/env bash
# Pull the vault from the homelab into the PC's Obsidian folder, newest-file-wins.
#
# Why this exists: the app now runs on the homelab and writes 🛒Список покупок.md into the
# server-side vault copy. The PC copy is the one Obsidian/LiveSync shows on desktop, so it has
# to be refreshed. `--keep-newer-files` means a local edit that is newer is never clobbered;
# push local edits back with infra/vault_push.sh.
#
# Scheduled as task "cooker-vault-pull" every 15 minutes.
set -euo pipefail

REMOTE_HOST="${REMOTE_HOST:-hpt630}"
REMOTE_DIR="/home/damagdpixl/Documents/Obsidian Vault/00 Cooking"
LOCAL_DIR="/c/Users/Admin/Documents/Obsidian/Default/00 Cooking"

mkdir -p "$LOCAL_DIR"
ssh -o BatchMode=yes -o ConnectTimeout=10 "$REMOTE_HOST" "tar -C '$REMOTE_DIR' -cf - ." \
  | tar -C "$LOCAL_DIR" -xf - --keep-newer-files || [ $? -eq 2 ]   # 2 = "nothing newer to take"
