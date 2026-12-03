"""Tests for the standalone documentation build and local-link validator."""

import concurrent.futures
import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from scripts import build_docs_site
from scripts.build_docs_site import build, validate_site

ROOT = Path(__file__).resolve().parents[2]


class DocumentationSiteTests(unittest.TestCase):
    def test_build_contains_site_without_stale_screenshots(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "site"
            build(output)
            self.assertTrue((output / "index.html").is_file())
            self.assertTrue((output / "vi.html").is_file())
            self.assertTrue((output / "molik.html").is_file())
            self.assertTrue((output / ".nojekyll").is_file())
            self.assertFalse((output / "assets" / "admin-page.png").exists())
            self.assertFalse((output / "assets" / "browser-code-session.png").exists())
            self.assertTrue((output / "assets" / "molik-mark.svg").is_file())
            self.assertTrue((output / "pagefind" / "pagefind.js").is_file())
            sitemap_index = (output / "sitemap-index.xml").read_text(encoding="utf-8")
            self.assertIn("/reference/sitemap.xml", sitemap_index)
            reference_sitemap = (output / "reference/sitemap.xml").read_text(
                encoding="utf-8"
            )
            self.assertIn("/reference/vi/", reference_sitemap)
            for page in ("reference/index.html", "reference/vi/index.html"):
                reference = (output / page).read_text(encoding="utf-8")
                self.assertIn("/v1/messages", reference)
                self.assertIn("/v1/responses", reference)
                self.assertIn("/v1/chat/completions", reference)
                self.assertIn("VitePress", reference)
                self.assertIn('rel="canonical"', reference)
                self.assertIn("data-pagefind-body", reference)
            index = (output / "llms.txt").read_text(encoding="utf-8")
            self.assertIn("guide.md", index)
            self.assertIn("vi/guide.md", index)
            self.assertIn("reference/index.md", index)
            self.assertIn("reference/vi/index.md", index)
            for source in ("index.md", "vi/index.md"):
                expected = ROOT / "docs/site/reference" / source
                published = output / "reference" / source
                self.assertEqual(
                    published.read_text(encoding="utf-8"),
                    expected.read_text(encoding="utf-8"),
                )
            docs = Path(__file__).resolve().parents[2] / "docs/site/src/content/docs"
            for output_name, source_name in (
                ("guide.md", "index.md"),
                ("vi/guide.md", "vi/index.md"),
            ):
                markdown = (output / output_name).read_text(encoding="utf-8")
                self.assertEqual(
                    markdown, (docs / source_name).read_text(encoding="utf-8")
                )
                self.assertIn("PROVIDER_MAX_CONCURRENCY", markdown)
                self.assertIn("fcc-update", markdown)
            for page in ("index.html", "vi/index.html"):
                html = (output / page).read_text(encoding="utf-8")
                self.assertIn('id="quickstart"', html)
                self.assertIn('id="security"', html)
                self.assertIn('class="start-grid"', html)
                self.assertIn('class="nb-table-scroll"', html)
                self.assertIn('role="region"', html)
                self.assertIn('tabindex="0"', html)
                self.assertIn("PROVIDER_MAX_CONCURRENCY", html)
            validate_site(output)

    def test_quick_starts_use_the_fork_and_warn_about_upstream_updater(self) -> None:
        root = Path(__file__).resolve().parents[2]
        readme = (root / "README.md").read_text(encoding="utf-8")
        quick_start = readme.split("## Quick Start", 1)[1].split(
            "## Choose A Provider", 1
        )[0]
        self.assertIn("https://github.com/MoLik-Labs/OMM.git", quick_start)
        self.assertIn("uv sync --locked", quick_start)
        self.assertIn("uv run fcc-server", quick_start)
        self.assertNotIn("raw.githubusercontent.com/Alishahryar1", quick_start)
        for name in ("index.html", "vi.html"):
            with self.subTest(page=name):
                page = (root / "docs" / "site" / name).read_text(encoding="utf-8")
                quick_start = page.split('id="quickstart"', 1)[1].split(
                    'id="first-request"', 1
                )[0]
                self.assertIn("https://github.com/MoLik-Labs/OMM.git", quick_start)
                self.assertIn("uv sync --locked", quick_start)
                self.assertIn("uv run fcc-server", quick_start)
                self.assertNotIn("raw.githubusercontent.com/Alishahryar1", quick_start)
                maintenance = page.split('id="maintenance"', 1)[1].split(
                    'id="troubleshooting"', 1
                )[0]
                self.assertIn("fcc-update", maintenance)
                self.assertIn("upstream", maintenance)
                self.assertIn(
                    "disabled" if name == "index.html" else "vô hiệu", maintenance
                )

    def test_workload_guidance_and_fork_only_commands(self) -> None:
        root = Path(__file__).resolve().parents[2]
        readme = (root / "README.md").read_text(encoding="utf-8")
        self.assertNotIn("raw.githubusercontent.com/Alishahryar1", readme)
        for name in ("index.html", "vi.html"):
            with self.subTest(page=name):
                page = (root / "docs" / "site" / name).read_text(encoding="utf-8")
                self.assertIn('id="workloads"', page)
                self.assertIn("PROVIDER_MAX_CONCURRENCY", page)
                self.assertIn("Catppuccin Mocha", page)
                self.assertIn("Nord", page)
                self.assertIn("Dracula", page)

    def test_bilingual_guides_offer_reading_themes(self) -> None:
        root = Path(__file__).resolve().parents[2] / "docs" / "site"
        for name in ("index.html", "vi.html"):
            with self.subTest(page=name):
                page = (root / name).read_text(encoding="utf-8")
                self.assertIn('id="reading-theme"', page)
                for value in ("light", "forest", "catppuccin-mocha"):
                    self.assertIn(f'value="{value}"', page)

    def test_molik_gallery_tracks_the_rust_theme_tokens(self) -> None:
        import re

        root = Path(__file__).resolve().parents[2]
        rust = (root / "ohmymolik/rust/src/theme.rs").read_text(encoding="utf-8")
        gallery = (root / "docs/site/molik.html").read_text(encoding="utf-8")
        blocks = list(
            re.finditer(r'Theme \{\s*name: "([a-z-]+)",(.*?)\n    \}', rust, re.S)
        )
        self.assertEqual(len(blocks), 5)
        for block in blocks:
            name = block.group(1)
            with self.subTest(theme=name):
                self.assertIn(f'id="{name}"', gallery)
                for match in re.finditer(r'([a-z]+): "(#[A-F0-9]{6})"', block.group(2)):
                    self.assertIn(
                        f"{match.group(1)} <code>{match.group(2)}</code>", gallery
                    )

    def test_mcp_setup_is_linked_and_describes_its_boundary(self) -> None:
        root = Path(__file__).resolve().parents[2] / "docs" / "site"
        for name in ("index.html", "vi.html"):
            with self.subTest(page=name):
                self.assertIn(
                    'href="molik.html#mcp-stdio"',
                    (root / name).read_text(encoding="utf-8"),
                )
        guide = (root / "molik.html").read_text(encoding="utf-8")
        self.assertIn('id="mcp-stdio"', guide)
        self.assertIn("2025-06-18", guide)
        self.assertIn("not a sandbox", guide)
        self.assertIn('"mcp", "serve", "--workspace"', guide)

    def test_missing_target_fragment_duplicate_id_and_alt_are_rejected(self) -> None:
        examples = (
            '<a href="missing.html">missing</a>',
            '<a href="#unknown">missing fragment</a>',
            '<p id="same"></p><p id="same"></p>',
            '<img src="img.png">',
            '<a href="../outside">escape</a>',
        )
        for html in examples:
            with self.subTest(html=html), tempfile.TemporaryDirectory() as temp:
                output = Path(temp)
                (output / "index.html").write_text(html, encoding="utf-8")
                with self.assertRaises(ValueError):
                    validate_site(output)

    def test_nonempty_output_is_never_overwritten(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp)
            existing = output / "keep.txt"
            existing.write_text("keep", encoding="utf-8")
            with self.assertRaises(ValueError):
                build(output)
            self.assertEqual(existing.read_text(encoding="utf-8"), "keep")


class DocumentationBuildConcurrencyTests(unittest.TestCase):
    """Concurrent builds must serialize and reuse one npm run per source state."""

    @staticmethod
    def _fake_site(root: Path) -> Path:
        site = root / "site"
        (site / "dist").mkdir(parents=True)
        (site / "dist" / "index.html").write_text(
            '<!doctype html><html><body><h1 id="top">Docs</h1></body></html>',
            encoding="utf-8",
        )
        return site

    def test_lock_is_exclusive_and_times_out_waiters(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            site = Path(temp)
            with (
                mock.patch.object(build_docs_site, "SITE", site),
                mock.patch.object(build_docs_site, "_LOCK_TIMEOUT_SECONDS", 0.5),
                build_docs_site._build_lock(),
                self.assertRaises(TimeoutError),
                build_docs_site._build_lock(),
            ):
                pass  # pragma: no cover - the outer lock must be held

    def test_concurrent_builds_run_the_site_build_once(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            site = self._fake_site(root)
            outputs = [root / "out-a", root / "out-b", root / "out-c"]
            calls: list[str] = []

            def fake_run(npm: str) -> None:
                calls.append(npm)
                time.sleep(0.3)

            with (
                mock.patch.object(build_docs_site, "SITE", site),
                mock.patch.object(build_docs_site, "_run_site_build", fake_run),
                concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool,
            ):
                futures = [pool.submit(build, output) for output in outputs]
                for future in futures:
                    future.result(timeout=60)
            self.assertEqual(len(calls), 1)
            for output in outputs:
                self.assertTrue((output / "index.html").is_file())
                self.assertTrue((output / ".nojekyll").is_file())
            self.assertTrue((site / build_docs_site._STAMP_FILE_NAME).is_file())

    def test_source_changes_and_base_changes_invalidate_the_stamp(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            site = self._fake_site(root)
            outputs = [root / name for name in ("out-a", "out-b", "out-c", "out-d")]
            calls: list[str] = []

            def fake_run(npm: str) -> None:
                calls.append(npm)

            with (
                mock.patch.object(build_docs_site, "SITE", site),
                mock.patch.object(build_docs_site, "_run_site_build", fake_run),
            ):
                build(outputs[0])
                build(outputs[1])
                self.assertEqual(len(calls), 1)
                sources = site / "src"
                sources.mkdir()
                changed = sources / "page.md"
                changed.write_text("changed", encoding="utf-8")
                os.utime(changed, (2_000_000_000, 2_000_000_000))
                build(outputs[2])
                self.assertEqual(len(calls), 2)
                with mock.patch.dict(os.environ, {"DOCS_BASE": "/other/"}):
                    build(outputs[3])
                self.assertEqual(len(calls), 3)
            for output in outputs:
                self.assertTrue((output / "index.html").is_file())

    def test_stale_stamp_without_dist_triggers_a_rebuild(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            site = self._fake_site(root)
            calls: list[str] = []

            def fake_run(npm: str) -> None:
                calls.append(npm)
                (site / "dist" / "index.html").write_text(
                    '<!doctype html><html><body><h1 id="top">Docs</h1></body></html>',
                    encoding="utf-8",
                )

            with (
                mock.patch.object(build_docs_site, "SITE", site),
                mock.patch.object(build_docs_site, "_run_site_build", fake_run),
            ):
                build(root / "out-a")
                self.assertEqual(len(calls), 1)
                (site / "dist" / "index.html").unlink()
                build(root / "out-b")
                self.assertEqual(len(calls), 2)


if __name__ == "__main__":
    unittest.main()
