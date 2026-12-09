#!/usr/bin/env bash

set -euo pipefail

repo="$(git rev-parse --show-toplevel)"
pushd "$repo" >/dev/null

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT

python_files=()
shell_files=()
changed_files=()
while IFS= read -r fname; do
  changed_files+=("$fname")
  fullpath="$tmpdir/$fname"
  case "$fname" in
    *.py) python_files+=("$fullpath") ;;
    *.sh) shell_files+=("$fullpath") ;;
  esac
done < <(git diff --cached --name-only --diff-filter=ACMR)

if ((${#changed_files[@]} == 0)); then
  exit 0
fi
git checkout-index --prefix="$tmpdir"/ -af

if ((${#python_files[@]})); then
  requirements="$repo/ublue/skillet/tools/requirements-ci.txt"
  uv run --no-project --with-requirements "$requirements" ruff check \
    --config "$repo/.ruff.toml" --no-fix --diff "${python_files[@]}"
  uv run --no-project --with-requirements "$requirements" ruff format \
    --config "$repo/.ruff.toml" --diff "${python_files[@]}"
  uv run --no-project --with-requirements "$requirements" mypy \
    --ignore-missing-imports "${python_files[@]}"
fi

if ((${#shell_files[@]})); then
  shellcheck -x "${shell_files[@]}"
fi
