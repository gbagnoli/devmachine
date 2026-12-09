#!/usr/bin/env bash

set -euo pipefail

repo="$(git rev-parse --show-toplevel)"
pushd "$repo" >/dev/null
requirements="skillet/tools/requirements-ci.txt"

uv run --no-project --with-requirements "$requirements" ruff check \
  --config .ruff.toml --diff . skillet/tools \
  skillet/integration_tests/quantum-trial-guest.py
uv run --no-project --with-requirements "$requirements" ruff format \
  --config .ruff.toml --diff . skillet/tools \
  skillet/integration_tests/quantum-trial-guest.py
uv run --no-project --with-requirements "$requirements" mypy \
  --ignore-missing-imports skillet/crates/homeassistant skillet/tools
uv run --no-project --with-requirements "$requirements" python -m unittest \
  discover -s skillet/tools/tests -p 'test_*.py'
uv run --no-project --with-requirements "$requirements" python -m unittest \
  discover -s skillet/crates/homeassistant/tests -p 'test_*.py'
git ls-files -z -- '*.sh' | xargs -0 -r shellcheck -x
popd >/dev/null
