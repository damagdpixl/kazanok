#!/usr/bin/env bash
# Push local PC edits (recipes you changed in Obsidian) to the homelab vault, newest wins.
# Run by hand after editing a recipe, or schedule it if you start editing often on the PC.
set -euo pipefail

REMOTE_HOST="${REMOTE_HOST:-hpt630}"
REMOTE_DIR="/home/damagdpixl/Documents/Obsidian Vault/00 Cooking"
LOCAL_DIR="/c/Users/Admin/Documents/Obsidian/Default/00 Cooking"

tar -C "$LOCAL_DIR" -cf - --exclude='*.bak' . \
  | ssh -o BatchMode=yes -o ConnectTimeout=10 "$REMOTE_HOST" "tar -C '$REMOTE_DIR' -xf - --keep-newer-files || [ \$? -eq 2 ]"
