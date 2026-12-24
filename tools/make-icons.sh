#!/bin/bash
# Runs tools/make-icons.py (every icon copy the builds use, from the masters in icons/) in a
# throw-away container with Pillow, so nothing is installed on this computer.
#   tools/make-icons.sh [--check]
set -euo pipefail
cd "$(dirname "$0")/.."
docker run --rm -v "$PWD":/b -w /b -e HOME=/tmp --user "$(id -u):$(id -g)" python:3.12-slim \
  sh -c 'pip install -q --user --disable-pip-version-check pillow 2>&1 | grep -v "^$" | grep -vi warning || true; python3 tools/make-icons.py "$@"' sh "$@"
