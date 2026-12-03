# syntax=docker/dockerfile:1
# Oh My Molik gateway — production image tuned for Render and plain Docker hosts:
# pinned interpreter, bytecode precompiled at build time, uv cache mounts,
# non-root runtime user and an unauthenticated health endpoint probe.

# The interpreter comes from the official patch-pinned image instead of a
# managed download: the uv image bundles an older uv whose python manifests
# predate this patch release.
FROM ghcr.io/astral-sh/uv:latest AS uv
FROM python:3.14.10-slim-bookworm AS build

COPY --from=uv /uv /uvx /usr/local/bin/

# hatch-vcs needs git metadata to compute the version; outside a clone (Render
# build cache, registry mirrors) this fallback keeps the build deterministic.
# Override with --build-arg when a different version should be baked in.
ARG SETUPTOOLS_SCM_PRETEND_VERSION_FOR_OH_MY_MOLIK=6.19.38
ENV SETUPTOOLS_SCM_PRETEND_VERSION_FOR_OH_MY_MOLIK=${SETUPTOOLS_SCM_PRETEND_VERSION_FOR_OH_MY_MOLIK} \
    SETUPTOOLS_SCM_PRETEND_VERSION=${SETUPTOOLS_SCM_PRETEND_VERSION_FOR_OH_MY_MOLIK} \
    UV_COMPILE_BYTECODE=1 \
    UV_PYTHON=/usr/local/bin/python3.14 \
    UV_PYTHON_DOWNLOADS=0 \
    UV_LINK_MODE=copy \
    UV_PROJECT_ENVIRONMENT=/app/.venv

WORKDIR /app

# Dependency-only layer: reinstalling from a locked tree changes nothing here.
COPY pyproject.toml uv.lock README.md LICENSE ./
COPY scripts/update ./scripts/update
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev --no-install-project

# Project layer: an editable sync keeps one source of truth in /app/src.
COPY src ./src
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev && uv cache prune

FROM python:3.14.10-slim-bookworm

ENV PATH="/app/.venv/bin:$PATH" \
    PYTHONUNBUFFERED=1 \
    HOME=/home/omm \
    HOST=0.0.0.0

RUN useradd --create-home --uid 10001 omm
COPY --from=build --chown=omm:omm /app /app
USER omm

# Render injects PORT; the gateway reads it directly (default 8082 locally).
EXPOSE 8082
HEALTHCHECK --interval=30s --timeout=5s --start-period=25s --retries=3 \
    CMD python -c "import os, urllib.request; urllib.request.urlopen('http://127.0.0.1:%s/admin/api/status' % os.environ.get('PORT', '8082'), timeout=4)"

CMD ["fcc-server"]
