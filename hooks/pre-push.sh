#!/usr/bin/env bash

set -euo pipefail

repo="$(git rev-parse --show-toplevel)"
pushd "$repo" >/dev/null
requirements="ublue/skillet/tools/requirements-ci.txt"

uv run --no-project --with-requirements "$requirements" ruff check \
  --config .ruff.toml --diff . ublue/skillet/tools \
  ublue/skillet/integration_tests/quantum-trial-guest.py
uv run --no-project --with-requirements "$requirements" ruff format \
  --config .ruff.toml --diff . ublue/skillet/tools \
  ublue/skillet/integration_tests/quantum-trial-guest.py
uv run --no-project --with-requirements "$requirements" mypy \
  --ignore-missing-imports ublue/skillet/crates/homeassistant ublue/skillet/tools
uv run --no-project --with-requirements "$requirements" python -m unittest \
  discover -s ublue/skillet/tools/tests -p 'test_*.py'
uv run --no-project --with-requirements "$requirements" python -m unittest \
  discover -s ublue/skillet/crates/homeassistant/tests -p 'test_*.py'
git ls-files -z -- '*.sh' | xargs -0 -r shellcheck -x
popd >/dev/null
