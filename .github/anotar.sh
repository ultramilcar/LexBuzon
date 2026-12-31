#!/usr/bin/env bash
# Anota en la rama "versiones" lo recién publicado, para que los programas tengan una segunda fuente donde consultarlo.
# Uso: anotar.sh windows|android VERSION ARCHIVO
set -euo pipefail
huella=$(sha256sum "$3" | cut -d' ' -f1); origen="https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY.git"
for _ in 1 2 3 4 5; do
  rm -rf /tmp/versiones
  git clone -q --depth 1 -b versiones "$origen" /tmp/versiones 2>/dev/null || git init -q -b versiones /tmp/versiones
  printf '{"version":"%s","sha256":"%s"}\n' "$2" "$huella" > "/tmp/versiones/$1.json"
  git -C /tmp/versiones add -A
  git -C /tmp/versiones -c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com" commit -qm "$1 $2" || exit 0
  if git -C /tmp/versiones push -q "$origen" versiones; then cat "/tmp/versiones/$1.json"; exit 0; fi
  sleep 4
done
exit 1
