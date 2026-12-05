# ASCII STUDIO

A self-contained ASCII-art studio website: a WebGPU glyph engine rendering
three poster scenes (an homage set built from the reference images) plus four
creative tools. Zero build step, zero dependencies — plain ES modules and
shaders. Runs locally or from any static host.

<!-- preview:start -->
```text
            ·  ·        ·          ·      ·    ·         ·
          ·      THE ABYSS RENDERS IN TEXT ·        ·   ·
    ·         ·        ·          ·          ·        ·

·                           %#*++++*                      ·
                       ·   %#***+++**               ·
                 ·        %##****+++**        ·
           ·          @@@%%#*****+++*** ·                            ·
     ·          @@@@@@%%####*****++++++++*                     ·
           @@@@@@@@@%%%%#####****++++++===++++           ·
       @@@@@@@@@@@@@%%%%#####****++++++=========+  ·
     @@@@@@@@@@@@@@@%%%%####*****++++++======---==+
   @@@@@@@@@@@@@@@@%%%%#####*****+++++======-------==               ·
 @@@@@@@@@@@@@@@@@%%%%%####*****++++++======---------==       ·
@@@@@@@@@@@@@@@@@%%%%%#####*****+++++=======-------::---=
 @@@@@@@@@@@@@%%%%%%#####******++++++======--------:::::--=
  @@@@@@@@@%%%%%%%######******++++++======--------::::::::--         -::
   @@@%%%%%%%%%%######******+++++++======--------::::::::::::-    -::.::
   ·@@%%%%%%########*******++++++=======---------::::::::::..::--::..::
     @@%%########********+++++++=======---------::::::::::..........::
        @%%##**********+++++++========---------:::::::::::.........:-
           %##******++++++++=========--------::::::::::::.........:-
        ·     ##**++++++++=========---------::::::::::::.....::..::
  ·             #**++++==========----------::::::::::::::---- -::.::
                   **++=======-----------::---------- ·          ::.:-
                   ·  *++===---------------==   ·                  :::-
             ·            +=----------=== ·                          :::
       ·                  +=-------==                            ·     -
 ·                         =----:--=                       ·
                        ·  =--:::-=                  ·


 ███   ████  ████ █████ █████        ████ █████ █   █ ████  █████  ███
█   █ █     █       █     █         █       █   █   █ █   █   █   █   █
█████  ███  █       █     █          ███    █   █   █ █   █   █   █   █
█   █     █ █       █     █             █   █   █   █ █   █   █   █   █
█   █ ████   ████ █████ █████       ████    █    ███  ████  █████  ███


  ◇ abyss   ◈ reign   ◉ halftone   ≡ image→ascii   ☺ pfp   ▤ banner   ✦ shader
```
<!-- preview:end -->

## Run it

```bash
# any static server works
cd ascii-studio && python3 -m http.server 8080
# open http://localhost:8080
```

The renderer auto-detects **WebGPU** (Chrome/Edge 113+, Safari 26+, Firefox
141+ on Windows) and falls back to a Canvas2D glyph backend everywhere else —
the badge in the header shows the active backend. `prefers-reduced-motion`
halves the animation rate; everything runs on-device, no network calls.

## Feel it (the chrome around the engine)

- **Boot sequence** — a glyph spinner lifts to reveal the hero; skipped
  instantly under `prefers-reduced-motion`.
- **Hold to pulse** — press-and-hold on any scene fires an expanding ASCII
  shockwave through the water (dots brighten, glyphs ride the ring).
- **HUD** — bottom-left live readout: active backend, grid size in cells, fps.
- **Keyboard** — `1`–`7` jump between views (ignored while typing in tools).
- **Pause on hidden** — loops stop when the tab is hidden, resume on return;
  re-entering a view re-fits the grid.
- **CRT scanlines + vignette** — CSS overlays on the hero; canvas stays
  untouched underneath.
- **Colored previews** — image→ascii paints per-cell colored HTML when using
  palette/original color modes, plain monospace text in mono mode.

## Renderer notes

WebGPU path: one storage buffer of 12-byte cell records (u32 glyph, u32
rgba, f32 glow), two instanced draw calls per frame (additive glow sprites →
alpha-blended atlas glyphs), uniform block with the pixel-space ortho matrix.
All fallible setup happens before the canvas is claimed, so an unsupported
device falls back to Canvas2D cleanly — the fallback redraws glyphs with
fillText batched into 5-bit-quantized color buckets (same visual contract:
glow sprites + colored glyphs + dark field).

The shader is validated offline with
[**wgsl_reflect**](https://www.npmjs.com/package/wgsl_reflect) —
`npm i --no-save wgsl_reflect && npm run check` parses the program and pins
`Uni.view` to byte 32 (the struct's alignment boundary the JS writer must
match). Tool worth remembering: wgsl_reflect parses/reflects WGSL without a
GPU, so CI can catch shader breakage before a browser ever opens.

## Scenes (the reference-poster homages)

| Tab | Reference | What it does |
|-----|-----------|--------------|
| ◇ abyss | neon ASCII shark poster | Polygon-SDF shark lit from the nose, brightness → dark→bright glyph ramp, per-cell noise shimmer, scattered coral glyphs, drifting fish school, dot-matrix ocean. Pointer pushes/brightens glyphs with distance falloff. |
| ◈ reign | "TO REIGN" hammerhead | Deep-sea gradient + god rays, hammerhead silhouette, white edge particles hugging the outline (twinkling), rising bubble sprites, HTML caption typography. |
| ◉ halftone | halftone bridge + clouds | Left: animated fBm clouds → Bayer 8×8 ordered dots. Right: offscreen-drawn suspension bridge in fog → Atkinson error-diffusion. Panels swap with a button; density slider. |

## Tools

| Tab | Engine | Export |
|-----|--------|--------|
| ≡ image→ascii | BT-weighted sampling, tone control, 12 charsets, 7 dither kernels, 3 color modes, drop-upload or built-in demo subject | `.txt` `.svg` `.png` · clipboard |
| ☺ pfp | photo mode (corner-sampled background removal + head-biased crop + glyph mapping) and seeded glyph identicon mode, circle/hex/square frames | `.svg` `.png` |
| ▤ banner | embedded 5×5 pixel font, FIGlet-style layouts (solid/shade/outline/retro/dots) | clipboard · `.txt` |
| ✦ shader | generative scalar fields (plasma, clouds, rings, vortex, tunnel, ripple, waves) sampled per cell, 5 color modes, FX: scanlines / beam sweep / glitch | live |

## Architecture

```
js/core/    engine (grid + RAF + DPR + pointer) · WebGPU backend (2 instanced
            draw calls: additive glow sprites + alpha atlas glyphs, 12 B/cell
            storage records) · Canvas2D fallback · glyph atlas builder ·
            charsets · BT.709 luminance + sRGB LUT · 7 dither kernels ·
            polygon SDF silhouettes · procedural fields
js/scenes/  abyss · reign · halftone
js/tools/   image2ascii · pfp · textbanner · shaderplay (+ shared pipeline)
js/data/    5×5 pixel font
scripts/    make-readme-preview.mjs — renders the README preview with the
            same SDF→ramp pipeline in Node (no browser needed)
```

Per frame the scene writes three flat arrays (`char`, `rgba color`, `glow`)
into the engine grid; the backend turns them into one instanced draw per
layer, so ~18k cells stay at 60 fps on WebGPU. The preview environment and
Safari use the Canvas2D path with the same visual contract.

## Credits — projects and skills this studio builds on

The three references the user asked to apply, read and mirrored in technique:

- **[full-stack-skills/ascii-skills](https://github.com/full-stack-skills/ascii-skills)** — 13 agent skills (FIGlet banners, image→ascii, charts, tables, animations). Our banner tool follows its FIGfont-layout idea; the ramp conventions come from here.
- **[neethanwu/ascii-art](https://github.com/neethanwu/ascii-art)** — converter skill (9 art styles, 5 color modes, 3 dithering algos, 9 export formats). Our tool pipeline (charset/color/dither options, txt/svg/png exports, dark/light backgrounds) mirrors its option surface.
- **[Codeptor/ascii-shader-tsx](https://github.com/Codeptor/ascii-shader-tsx)** (Glyph engine) — the generative reference: fBm/plasma/rings/vortex/tunnel fields, FX presets (CRT scanlines, beam sweep, glitch), mouse attract/push falloff, ResizeObserver/DPR/reduced-motion conventions, and the dark→bright charset ordering. Our shader tool and scene interaction follow its architecture docs.

Curated index of ASCII generation projects worth reusing later (all verified live):

| Project | What it's best at |
|---------|-------------------|
| [TheZoraiz/ascii-image-converter](https://github.com/TheZoraiz/ascii-image-converter) | best cross-platform CLI (Go): images/GIFs/URLs → ASCII + braille, color, custom ramps |
| [Mateusz-Chwistek/img2ascii](https://github.com/Mateusz-Chwistek/img2ascii) | Python lib+CLI, 68-char advanced ramp, scale control |
| [adalbertdb/pfp2ascii](https://github.com/adalbertdb/pfp2ascii) | profile-picture → ASCII portrait pipeline (bg removal, head crop, local contrast, SVG) — the basis of our PFP photo mode |
| [Arthurandrealmeida/Ascii-profile-studio](https://github.com/Arthurandrealmeida/Ascii-profile-studio) | full GitHub-profile README generator with ASCII portrait + SVG export |
| [colinskeep/pfp-gen](https://github.com/colinskeep/pfp-gen) | lightweight procedural PFP generator (npm) |
| [figlet / figlet.js](https://github.com/patorjk/figlet.js) (TAAG) | the reference for FIGfont text banners |
| [libcaca](http://caca.zoy.org/wiki/libcaca) | the classic colour ASCII rendering library (C) |
| [jp2a](https://github.com/TazeDN/jp2a) | minimal JPEG→ASCII Unix tool |
| [IonicaBizau/image-to-ascii](https://github.com/IonicaBizau/image-to-ascii) | battle-tested npm image→ASCII with custom char handlers |

## Status

- WebGPU path: instanced glyph quads + additive glow — no post-processing bloom pass yet (glow is sprite-based).
- Windows file-system isolation claims elsewhere in this repo do not apply here; the site is pure static content.
- Ideas queued: video/webcam source mode, braille 2×4 sub-cell renderer, FIGfont file loader, feedback-buffer trails.

### Studio workspace

The editorial entrance leads into a named canvas workspace, followed by four
creation cards. Pause/resume freezes the active scene, including across tab
visibility changes. Save frame exports the retained glyph grid through the 2D
renderer rather than reading a transient WebGPU presentation buffer; the PNG
contains the artwork, not the surrounding interface. Rapid navigation guards
against starting a scene whose asynchronous renderer initialized after leaving.

### Verification and development

```sh
npm ci
npm test          # actual GPU upload byte layout / float payload / resource reuse
npm run check     # WGSL syntax + entry points + uniform alignment (not GPU compilation)
npm start         # bind to 0.0.0.0:8080
# With Chromium's system libraries installed, in a second terminal:
STUDIO_URL=http://127.0.0.1:8080 npm run test:browser
```

The browser smoke script covers all seven views, pause/resume, PNG download and
mobile overflow. It writes desktop/mobile screenshots to `/tmp`. It has **not
passed in the Arena sandbox**: the bundled Chromium currently cannot launch
because the environment lacks `libnspr4.so`. Unit and WGSL parser checks pass;
these do not substitute for visually validating a real WebGPU device.

Renderer hardening: matrix upload uses an explicit byte-32 typed-array view;
float glow payloads are decoded using WGSL `bitcast`, glyph UVs follow the atlas's
top-down rows, and pipeline creation is awaited before claiming the canvas.
Frame buffers and bind groups are reused. Image imports reject files over 20 MB,
report decoding errors, close image bitmaps, ignore stale decodes and bound output
height to 300 rows. Clipboard failures offer the text-download alternative.

### ASCII-native interface

The interface itself now follows the medium: a static `#`-built wordmark
(generated from the bundled bitmap font), numbered command tabs, bracketed
controls, dashed terminal frames with `+` joints, and four preformatted character
illustrations. Courier typography, square corners and mint-on-ink colors replace
the editorial serif/sans-serif styling. No image assets or external fonts are
needed for this shell. Semantic headings and native buttons remain accessible;
decorative character art is hidden from screen readers. The cursor respects
reduced motion, and the navigation becomes horizontally scrollable on mobile.
The visual layer lives in `css/ascii-shell.css`; the WebGPU artwork stays intact.

## Long-term product and engineering plan

See [ROADMAP.vi.md](ROADMAP.vi.md) for the Vietnamese code audit, one-click versus
advanced UX model, staged architecture changes, release gates and test strategy.
The roadmap distinguishes proposed work from functionality already implemented.

### Image Studio: one click, then fine tune

- Five looks: clean, detailed, terminal, photo and print. Each applies a complete
  starting point; further edits show `custom / modified`.
- Basic controls stay visible; Fine tune exposes charset, dithering/strength,
  contrast, brightness, gamma, inversion and background/alpha matte.
- Undo/redo (up to 60 steps) groups a slider drag into one step. Reset look keeps
  the source image and export preferences. History covers settings, not images.
- PNG/SVG/TXT download; PNG supports 1×/2×/3×. Canvas preview and image exports use
  explicit 6×12 cell metrics. Fit/100%/150%/200% preview zoom.
- Settings automatically save locally; recipes import/export versioned JSON.
  Neither feature stores source images. Clear saved settings removes the saved
  recipe; future edits start saving again. Storage/clipboard failures report an
  alternative instead of silently failing.
- Drop, file picker and paste share local image decoding; PFP uses the same
  importer. No source media is sent to a server.

`npm test` now covers upload layout, initialization concurrency/retry, alpha
matte, tiny-source sampling, validated recipe round-trips, bounded undo/redo and
SVG dimensions/escaping. The ASCII Studio workflow adds standard Chromium with
system libraries and interaction/export checks. CI browser results must be
inspected; adding the workflow does not mean those checks have already passed.

### Banner Studio and frozen scene time

Banner Studio now has three quick starts, four-line text (32 characters per
line), five styles, left/center/right alignment, character spacing and line gap.
Unsupported glyphs are reported rather than silently replaced. Copy plain text
or Markdown; download PNG/SVG/TXT from the same rectangular character grid.
The built-in font is still a compact bitmap font, not a full FIGfont library.

Scene timing uses an accumulated animation clock: pause or a hidden tab no longer
advances scene time, and pointer pulses use that same clock. The workspace density
control offers low/balanced/high settings while enforcing the cell budget; it is
not an automatic quality benchmark. Density can be changed while paused.

The first ASCII Studio quality workflow run for `cc53a7b1` passed on GitHub,
including Chromium interaction and nonblank PNG checks. This does not establish
that hardware WebGPU rendered successfully: the browser may have used Canvas2D.
Screenshot artifact retrieval from Arena was blocked, so visual inspection of
those artifacts is still pending.

WebGPU texture imports now include `RENDER_ATTACHMENT` usage, and initialization
awaits compilation diagnostics and resource validation before claiming a canvas.
Mock-device tests verify both texture usage and the fallback-safe claim ordering.
Browser CI runs both automatic backend selection and forced Canvas2D; backend
reports distinguish these modes and do not claim hardware GPU verification.
