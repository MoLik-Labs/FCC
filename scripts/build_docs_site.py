"""Build and validate the Astro Starlight GitHub Pages documentation site."""

import argparse
import contextlib
import json
import os
import shutil
import subprocess
import time
from collections.abc import Callable, Generator
from html.parser import HTMLParser
from pathlib import Path
from typing import TYPE_CHECKING, cast
from urllib.parse import unquote, urlsplit

if TYPE_CHECKING:
    from typing import override
else:
    override = cast(Callable[[object], object], lambda method: method)

if os.name == "nt":
    import msvcrt
else:
    import fcntl


ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "docs" / "site"

# Concurrent builds (pytest-xdist workers, parallel developers) race on the
# shared docs/site working tree: every worker runs `npm run build` with cwd
# pointing at the same directory while Astro, VitePress and Pagefind rewrite
# dist/, .astro/ and node_modules/.astro. A build therefore waits for an
# exclusive lock and reuses the previous output when no source changed.
_LOCK_FILE_NAME = ".docs-build.lock"
_STAMP_FILE_NAME = ".docs-build-stamp.json"
_LOCK_TIMEOUT_SECONDS = 900.0
_GENERATED_DIRECTORIES = {"node_modules", "dist", ".astro", "cache"}
_GENERATED_FILE_NAMES = {_LOCK_FILE_NAME, _STAMP_FILE_NAME}
# sync-legacy.mjs also copies files from outside docs/site into public/.
_EXTERNAL_SOURCE_PATHS = (ROOT / "ohmymolik" / "brand" / "molik-mark.svg",)


class PageParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.ids: set[str] = set()
        self.links: list[str] = []
        self.errors: list[str] = []

    @override
    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = dict(attrs)
        identifier = values.get("id")
        if identifier:
            if identifier in self.ids:
                self.errors.append(f"duplicate id: {identifier}")
            self.ids.add(identifier)
        if tag == "img" and "alt" not in values:
            self.errors.append("image missing alt attribute")
        for attr in ("href", "src"):
            target = values.get(attr)
            if target:
                self.links.append(target)


def site_base() -> str:
    base = os.environ.get("DOCS_BASE")
    if not base and os.environ.get("GITHUB_ACTIONS"):
        repository = os.environ.get("GITHUB_REPOSITORY", "").split("/")[-1]
        base = f"/{repository}/" if repository else "/"
    return base or "/"


def validate_site(output: Path, base: str | None = None) -> None:
    base = base or site_base()
    pages = list(output.rglob("*.html"))
    if not pages:
        raise ValueError("No HTML pages in built site")
    parsed: dict[Path, PageParser] = {}
    for page in pages:
        parser = PageParser()
        parser.feed(page.read_text(encoding="utf-8"))
        if parser.errors:
            raise ValueError(f"{page}: {', '.join(parser.errors)}")
        parsed[page.resolve()] = parser
    for page, parser in parsed.items():
        for link in parser.links:
            parts = urlsplit(link)
            if parts.scheme or parts.netloc:
                continue
            if parts.path.startswith("/"):
                prefix = "/" + base.strip("/") if base.strip("/") else ""
                if prefix and not (
                    parts.path == prefix or parts.path.startswith(prefix + "/")
                ):
                    raise ValueError(f"{page}: link outside site base: {link}")
                target = (
                    output / unquote(parts.path[len(prefix) :]).lstrip("/")
                ).resolve()
            else:
                target = (
                    (page.parent / unquote(parts.path)).resolve()
                    if parts.path
                    else page
                )
            if not target.is_relative_to(output.resolve()):
                raise ValueError(f"{page}: link escapes site: {link}")
            if target.is_dir():
                target = target / "index.html"
            if not target.is_file():
                raise ValueError(f"{page}: missing local target: {link}")
            if parts.fragment and (
                target not in parsed
                or unquote(parts.fragment) not in parsed[target].ids
            ):
                raise ValueError(f"{page}: missing fragment: {link}")


def _source_fingerprint() -> tuple[float, int]:
    """Return the newest source mtime and file count under docs/site."""
    newest = 0.0
    count = 0
    for current, directory_names, file_names in os.walk(SITE):
        directory_names[:] = [
            name for name in directory_names if name not in _GENERATED_DIRECTORIES
        ]
        for name in file_names:
            if name in _GENERATED_FILE_NAMES:
                continue
            stat = (Path(current) / name).stat()
            newest = max(newest, stat.st_mtime)
            count += 1
    for source in _EXTERNAL_SOURCE_PATHS:
        if source.is_file():
            stat = source.stat()
            newest = max(newest, stat.st_mtime)
            count += 1
    return newest, count


def _load_stamp() -> dict[str, object] | None:
    try:
        stamp: object = json.loads(
            (SITE / _STAMP_FILE_NAME).read_text(encoding="utf-8")
        )
    except OSError, ValueError:
        return None
    if not isinstance(stamp, dict):
        return None
    return stamp


def _stamp_is_fresh() -> bool:
    """Whether dist/ already matches the current sources and site base."""
    stamp = _load_stamp()
    if stamp is None or not (SITE / "dist" / "index.html").is_file():
        return False
    newest, count = _source_fingerprint()
    mtime = stamp.get("mtime")
    files = stamp.get("files")
    return (
        stamp.get("base") == site_base()
        and isinstance(mtime, float)
        and mtime == newest
        and isinstance(files, int)
        and files == count
    )


def _write_stamp() -> None:
    newest, count = _source_fingerprint()
    stamp: dict[str, object] = {
        "base": site_base(),
        "mtime": newest,
        "files": count,
    }
    stamp_path = SITE / _STAMP_FILE_NAME
    temporary = stamp_path.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(stamp), encoding="utf-8")
    os.replace(temporary, stamp_path)


@contextlib.contextmanager
def _build_lock() -> Generator[None]:
    """Serialize documentation builds across processes sharing docs/site."""
    lock_path = SITE / _LOCK_FILE_NAME
    descriptor = os.open(lock_path, os.O_RDWR | os.O_CREAT, 0o644)
    deadline = time.monotonic() + _LOCK_TIMEOUT_SECONDS
    try:
        while True:
            try:
                if os.name == "nt":
                    msvcrt.locking(descriptor, msvcrt.LK_NBLCK, 1)
                else:
                    fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except OSError:
                if time.monotonic() >= deadline:
                    raise TimeoutError(
                        f"Timed out waiting for the documentation build lock: {lock_path}"
                    ) from None
                time.sleep(0.25)
        try:
            yield
        finally:
            if os.name == "nt":
                os.lseek(descriptor, 0, os.SEEK_SET)
                msvcrt.locking(descriptor, msvcrt.LK_UNLCK, 1)
            else:
                fcntl.flock(descriptor, fcntl.LOCK_UN)
    finally:
        os.close(descriptor)


def _run_site_build(npm: str) -> None:
    # Windows installs npm as a .cmd wrapper. Arguments are fixed constants.
    subprocess.run([npm, "run", "build"], cwd=SITE, check=True, shell=os.name == "nt")


def build(output: Path) -> None:
    output = output.resolve()
    if output.exists() and (not output.is_dir() or any(output.iterdir())):
        raise ValueError(f"Output must be a new or empty directory: {output}")
    npm = shutil.which("npm")
    if npm is None:
        raise FileNotFoundError("npm is required to build the documentation")
    with _build_lock():
        if not _stamp_is_fresh():
            _run_site_build(npm)
            _write_stamp()
        shutil.copytree(SITE / "dist", output, dirs_exist_ok=True)
        (output / ".nojekyll").touch()
    validate_site(output)


class BuildArgs(argparse.Namespace):
    output: Path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "site-build")
    args = parser.parse_args(namespace=BuildArgs())
    build(args.output)
    print(f"Documentation built and validated: {args.output}")


if __name__ == "__main__":
    main()
