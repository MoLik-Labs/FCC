# syntax=docker/dockerfile:1
# Oh My Molik gateway — production image tuned for Render and plain Docker hosts:
# pinned interpreter, bytecode precompiled at build time, uv cache mounts,
# non-root runtime user and an unauthenticated health endpoint probe.

FROM ghcr.io/astral-sh/uv:python3.14-bookworm-slim AS build

# hatch-vcs needs git metadata to compute the version; outside a clone (Render
# build cache, registry mirrors) this fallback keeps the build deterministic.
# Override with --build-arg when a different version should be baked in.
ARG SETUPTOOLS_SCM_PRETEND_VERSION_FOR_FREE_CLAUDE_CODE=6.19.38
ENV SETUPTOOLS_SCM_PRETEND_VERSION_FOR_FREE_CLAUDE_CODE=${SETUPTOOLS_SCM_PRETEND_VERSION_FOR_FREE_CLAUDE_CODE} \
    SETUPTOOLS_SCM_PRETEND_VERSION=${SETUPTOOLS_SCM_PRETEND_VERSION_FOR_FREE_CLAUDE_CODE} \
    UV_COMPILE_BYTECODE=1 \
    UV_PYTHON=3.14.10 \
    UV_PYTHON_DOWNLOADS=1 \
    UV_LINK_MODE=copy \
    UV_PROJECT_ENVIRONMENT=/app/.venv

WORKDIR /app

# The project pins exactly Python 3.14.10; provision it up
# front so dependency layers stay cacheable regardless of base image patch.
RUN uv python install 3.14.10

# Dependency-only layer: reinstalling from a locked tree changes nothing here.
COPY pyproject.toml uv.lock README.md LICENSE ./
COPY scripts/update ./scripts/update
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev --no-install-project

# Project layer: an editable sync keeps one source of truth in /app/src.
COPY src ./src
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --locked --no-dev && uv cache prune

FROM ghcr.io/astral-sh/uv:python3.14-bookworm-slim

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
