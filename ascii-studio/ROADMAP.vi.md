# ASCII Studio — Kế hoạch sản phẩm và kỹ thuật dài hạn

Ngày rà soát: 2026-10-27. Trạng thái: **kế hoạch đề xuất, chưa phải tính năng đã triển khai**.
Phạm vi: `ascii-studio/`; không thay đổi công việc Rust của repository.

## 1. Đích đến và nguyên tắc

Một công cụ sáng tạo ASCII thực sự, không chỉ một gallery có hiệu ứng.

- **Nhanh ở mặc định, sâu khi cần:** chọn ảnh → chọn một preset → tải kết quả. Không bắt người mới hiểu dithering, ramp hay gamma.
- **One-click không có nghĩa giấu lựa chọn:** nút chính dùng cấu hình gần nhất; menu bên cạnh cho phép đổi định dạng/kích thước/nền.
- **Không làm mất công:** autosave cấu hình, undo, trạng thái tải rõ ràng, không ghi đè ảnh do async race.
- **ASCII là hệ thiết kế:** chữ mono, khung terminal, art bằng ký tự, nhưng không hy sinh độ đọc, ngữ nghĩa HTML, touch target và bàn phím.
- **Local-first:** xử lý ảnh trong browser. Không tự đưa ảnh lên cloud; metadata chia sẻ không chứa ảnh gốc nếu chưa có đồng ý rõ ràng.
- **Đẹp có kiểm chứng:** phải xem screenshot thực và test export, không dùng parser WGSL thay cho kiểm chứng hình ảnh GPU.

## 2. Rà soát code hiện tại: vấn đề có bằng chứng

| Mức | Vị trí | Hiện trạng / bất tiện | Hướng xử lý |
|---|---|---|---|
| P0 | `js/main.js` | `ensureEngine` trả raw promise `engine.init()` cho lần gọi trùng; promise này có thể xong trước phần đăng ký `entry.engine`. Promise lỗi cũng chưa được reset. | Một promise bao trọn lifecycle; clear khi lỗi; request token cho navigation; nút retry. |
| P0 | `js/core/webgpu.js` | Vượt 65.536 cell thì `render` return im lặng. Không có xử lý `device.lost`. | Grid budget theo capability; cảnh báo và giảm density có kiểm soát; phục hồi hoặc thay canvas để fallback khi đã claim GPU context. |
| P0 | kiểm thử browser | Script smoke có, nhưng chưa chạy thành công vì thiếu `libnspr4.so`. Chưa có bằng chứng visual WebGPU thực. | CI có Chromium + system dependencies; kiểm tra GPU và forced-2D riêng; lưu screenshot/report. |
| P1 | `js/tools/common.js` | `sampleGrid` lấy RGB nhưng không composite alpha: ảnh PNG trong suốt có thể cho tông tối không như mong muốn. | Chọn matte/nền trước luminance, test pixel trong suốt và bán trong suốt. |
| P1 | `js/tools/image2ascii.js` | Đổi slider chạy pipeline và dựng DOM per-cell trên main thread. Có brightness và ditherStrength trong pipeline nhưng chưa có UI. | Worker, cache sampling, debounce/coalesce, Basic/Advanced, expose thông số hữu ích. |
| P1 | `js/tools/pfp.js` | Nhánh photo gọi `createImageBitmap(...).then` thiếu catch; chưa có loading/error/budget thống nhất. Chuyển sang photo không ảnh thì return, thiếu hướng dẫn rõ ràng. | Shared importer, empty state, crop có preview, stale-request guard, đóng bitmap. |
| P1 | `js/tools/textbanner.js` | Chỉ input một dòng, giới hạn 18 ký tự; hint còn nói “multiple inputs later”; copy chưa có catch/status. | Textarea nhiều dòng có giới hạn an toàn, alignment, font picker, phản hồi copy và fallback download. |
| P1 | state toàn app | Chưa có project schema, autosave, undo/redo, preset người dùng, import/export cấu hình. | Store dùng chung có version/migration + history theo thao tác. |
| P1 | preview/export | Chưa có test chứng minh preview và PNG/SVG cùng aspect, nền, glyph metrics trên các tool. Save frame dùng 2D tái dựng nên không đảm bảo pixel-identical với GPU. | Một export contract, thông báo khác biệt backend; golden fixtures và ảnh đối chiếu. |
| P2 | `js/core/atlas.js` | Font render dùng stack hệ thống, khác shell Courier; glyph Unicode có thể fallback font khác máy. | Font policy thống nhất, tùy chọn ASCII-safe, metrics đo được, font license rõ nếu bundle. |
| P2 | CSS shell | `ascii-shell.css` đang override lớp CSS cũ, còn style editorial không dùng. | Gom token, chia shell/controls/artwork, gỡ dead styles sau visual regression. |

P0 = ổn định / chặn phát hành; P1 = trải nghiệm cốt lõi; P2 = hoàn thiện và mở rộng.
Các nhận định hiệu năng là rủi ro từ code, **chưa phải kết quả benchmark**.

## 3. Luồng sử dụng mục tiêu

### A. Người mới — làm ra tác phẩm ngay

1. Mở Image Studio có demo đẹp sẵn, nút `[ OPEN IMAGE ]` nổi bật; drop hoặc paste ảnh cũng dùng cùng importer.
2. Chọn preset: Clean / Detailed / Retro terminal / Photo / Print-safe.
3. Preview tự cập nhật, có thông tin kích thước và nút fit/100%; không phải bấm Render.
4. `[ DOWNLOAD PNG ]` tải ngay theo cấu hình mặc định; menu nhỏ cho TXT/SVG/PNG, kích thước, nền, padding.
5. Có thể bấm `[ FINE TUNE ]`, `[ COMPARE ]`, `[ RESET ]` mà không mất ảnh.

### B. Người đã biết — tùy chỉnh sâu nhưng không lạc

- Basic luôn thấy: preset, density/width, màu, contrast, download.
- Advanced nhóm: Tone / Glyphs / Dither / Composition / Export, có nhãn + mô tả ngắn.
- Mọi slider có giá trị số sửa trực tiếp, reset riêng, phím mũi tên, đơn vị rõ ràng.
- Preset hiện dấu “modified” khi chỉnh; có Save as preset, Revert; không âm thầm reset chỉnh sửa.
- Undo/redo gộp một lần kéo slider thành một bước; preview không tạo hàng trăm history entries.

### C. Quay lại làm tiếp

- Autosave project cấu hình và draft đã đồng ý lưu ở máy; báo trạng thái saving/saved/error.
- Mở lại project gần nhất; có `[ START FRESH ]` và `[ CLEAR LOCAL DATA ]`.
- Chia sẻ recipe nhỏ bằng URL (không ảnh), project đầy đủ bằng file có version.
- Không hứa khôi phục ảnh nếu người dùng chỉ lưu recipe; hiển thị “reselect source image”.

## 4. Danh mục nâng cấp theo từng công cụ

### Image Studio

**Một click:** preset curated, auto-fit, download định dạng gần nhất, reset preset.
**Tùy chỉnh:** width và cell aspect; exposure/brightness, contrast, gamma; invert ramp/màu;
ASCII-safe hoặc Unicode; custom charset được validate; dither method/strength;
mono/palette/original RGB; custom foreground/background; matte; crop và rotate.
**So sánh:** original / ASCII / split, zoom/pan, báo rows × cols, scale xuất độc lập với density.
Auto-tune chỉ là gợi ý có thể undo, không quảng bá như AI segmentation.

### Profile Studio

Preset: GitHub / terminal / neon / minimal, crop vuông và focus kéo được;
frame circle/hex/square có thông báo output canvas vẫn hình chữ nhật;
transparent hoặc matte; tên seed sửa/copy; regenerate có seed để tái lập.
Thay nền ảnh bằng heuristic hiện có phải ghi rõ giới hạn, không gọi là tách nền chính xác.
Preview và export cùng màu; các size 256/512/1024; photo mode có empty/loading/error rõ.

### Banner Studio

Multiline, alignment trái/giữa/phải; spacing và line height; font nhỏ/đậm/outline;
charset hợp lệ; báo ký tự chưa hỗ trợ thay vì đổi thành '?' mà không giải thích.
Copy plain text, Markdown code block, TXT, SVG, PNG; preset README/terminal header.
Bảo toàn khoảng trắng và xuống dòng giữa preview/copy/export.

### Shader và scenes

Preset theo field + palette + FX; randomize có seed; speed, density, glow, pointer strength;
freeze và reset camera/interaction; quality Auto / Economy / Balanced / High.
Tách animation clock khỏi wall-clock để pause thực sự dừng thời gian, resume không nhảy cảnh.
Không mở editor WGSL tự do ở giai đoạn đầu: validation, GPU budget và recovery phải vững trước.
Export tĩnh trước; recording GIF/WebM chỉ làm sau khi đo CPU/memory và kiểm tra encoder support.

## 5. Kiến trúc đề xuất — nâng cấp dần, không rewrite vô cớ

Giữ ES modules và local-first. Chưa cần thêm framework hay backend chỉ để có UI state.

```text
js/
  app/       store, navigation, history, persistence, capability detection
  core/      grid contract, atlas, renderer adapters, timing, color pipeline
  io/        image import, project schema, recipe encoding, export service
  presets/   versioned curated presets and validation
  workers/   sampling + tone + dithering jobs
  ui/        accessible controls, notifications, preset picker, preview viewport
  tools/     tool controllers, no direct persistence/GPU ownership
```

Data flow: action → validated state → derived render job → preview + shared export result.
DOM không còn là nguồn state duy nhất. Renderer không đọc input trực tiếp.

- `ProjectV1`: version, tool, source metadata/reference, toolSettings, exportSettings, seed.
- Settings phải whitelist key, clamp ranges, enum-validate; từ chối version tương lai với thông báo rõ.
- Worker job có `requestId`; chỉ commit job mới nhất; cancel/coalesce khi kéo slider.
- Typed arrays có ownership rõ khi transfer; không detach source đang dùng cho export.
- Cache theo source + crop + cols/rows + matte; tone/color changes không decode ảnh lại.
- History chứa settings và source reference, không nhân bản bitmap lớn theo mỗi action.
- IndexedDB cho draft/media tùy chọn, localStorage chỉ preference nhỏ; xử lý quota/private-mode.
- Export nhận immutable snapshot để thay đổi UI giữa lúc xuất không trộn frame/settings.
- Runtime vẫn không phụ thuộc package kiểm thử; deploy static trước, offline service worker sau.

## 6. Trình tự code và điều kiện hoàn thành

### M0 — Khóa chất lượng và đường phục hồi (ưu tiên đầu tiên)

- Test async lifecycle, rapid navigation, init retry, shader pause/resume, visibility/resize.
- Grid budgeting + device-lost policy, thông báo backend và quality thực.
- Fix alpha/matte; test tone/dither NaN, bounds, tiny/wide/tall inputs.
- Browser CI có system deps; forced Canvas2D test độc lập với WebGPU test.
- PNG download phải decode được và có non-background pixels, không chỉ kiểm tên file.

**Done:** không lỗi console trong các luồng chính; lỗi import/GPU không khóa app;
report ghi backend thực và test GPU skipped phải hiển thị rõ, không coi fallback là GPU pass.

### M1 — State + one-click workflow

- Shared notifications/import/export; project schema và store nhỏ trước.
- Preset Image Studio + Basic/Advanced + download mặc định; reset và undo/redo.
- Xử lý file/clipboard/paste/drop thống nhất cho Image/PFP.

**Done:** có thể nhập ảnh, chọn preset, tải PNG mà không mở Advanced;
undo khôi phục giá trị trước chỉnh; clipboard bị chặn vẫn có TXT download;
không có thao tác async cũ ghi đè thao tác mới.

### M2 — Tùy chỉnh và tính nhất quán

- Mở brightness/gamma/ditherStrength, custom ramp/palette, crop/zoom/compare.
- Multiline banner + export chung; PFP crop/focus + preview có màu.
- Đồng bộ font/cell metrics và export contract.

**Done:** golden fixtures kiểm tra hình dạng, nền, kích thước, Unicode escaping;
nhập project hỏng không execute HTML/script; mọi reset/advanced control có test.

### M3 — Lưu công và hiệu năng

- Autosave/reopen, preset cá nhân, project import/export, recipe share.
- Worker + cancellation/cache; adaptive quality theo frame time, không chỉ FPS label.
- Đo cold start, input latency, main-thread tasks, memory sau 20 lần đổi ảnh/tool.

**Done:** settings round-trip giữ nguyên; quota lỗi không mất session hiện tại;
không gửi media lên network; benchmark ghi thiết bị, browser, backend, workload.

### M4 — Trải nghiệm nâng cao / phát hành

- Cleanup CSS, onboarding ngắn, keyboard help, VI/EN, contrast và reduced-motion đầy đủ.
- Visual regression desktop/mobile + accessibility audit; static staging build và release checklist.
- Sau đó mới cân nhắc batch export, recording, camera, PWA; không ép các mục này vào bản ổn định đầu tiên.

## 7. Mục tiêu hiệu năng và chất lượng (chưa phải cam kết đã đạt)

| Chỉ số | Mục tiêu ban đầu | Cách xác nhận |
|---|---|---|
| Tool có kết quả hữu ích | Demo xuất hiện không cần cấu hình | E2E fresh session, không dựa ảnh upload |
| Slider → preview | p95 ≤ 150 ms ở ảnh downsample 640px / 120 cols | Benchmark cố định, tách desktop/mobile |
| Scene balanced | ≥ 50 FPS desktop; ≥ 30 FPS thiết bị di động tham chiếu | Profile 30 giây/backend, không đếm hidden tab |
| Memory | Không tăng không giới hạn khi đổi ảnh/tool | 20 chu kỳ, kiểm bitmap/buffer/URL/listener |
| Touch/keyboard | Touch targets chính ~44px; thao tác chính không cần chuột | Manual audit + browser tests |
| Tính bền | Refresh không mất settings đã báo saved | E2E storage/reload và quota failure |
| Xuất ảnh | Kích thước/nền đúng, không trống | Decode PNG/SVG fixture + visual checks |

Nếu chưa đạt, giảm workload hoặc điều chỉnh thiết kế dựa số đo; không hi sinh ổn định để giữ nhãn “60fps”.

## 8. Cách chia PR / commit và tự rà soát liên tục

Mỗi lát cắt = một hành vi nhìn thấy được + test + README cập nhật. Không gộp toàn roadmap
vào một patch khổng lồ. Khi tiếp tục ở session này vẫn chỉ làm trên branch hiện tại;
những lát cắt dưới đây là nhóm commit logic, không phải yêu cầu tạo branch khác.

1. Lifecycle + failure tests → 2. renderer recovery/budgets → 3. shared importer/exporter
→ 4. project/store → 5. presets/basic-advanced → 6. undo/reset → 7. advanced tools
→ 8. persistence → 9. workers/perf → 10. visual/accessibility release gate.

Sau mỗi lát cắt hỏi: có bớt click thật không? Có undo/reset không? Khi lỗi người dùng làm gì?
Có giữ tùy chỉnh cũ không? Có dùng được bằng bàn phím/mobile không? Preview/export có khớp?
Bằng chứng test đang nói về parser, mock hay browser/GPU thật? Không ghi “hoàn thiện hoàn toàn”
khi còn gate chưa qua.

## 9. Không làm trước khi có nhu cầu và bằng chứng

Không thêm đăng nhập, database, subscription, cloud upload, AI API, gallery công khai hoặc
collaboration chỉ để làm app lớn hơn. Không tự triển khai Vercel hay gửi ảnh người dùng
sang ứng dụng đã kết nối. Batch/recording cần memory budget và hủy tác vụ trước.
Không sửa/merge PR Rust trong phạm vi roadmap ASCII này.

**Bước code tiếp theo được đề xuất:** M0 lifecycle và test lỗi trước; sau đó làm trọn
một lát cắt Image Studio (preset → fine tune → export → undo) để có chuẩn trải nghiệm
thực tế, rồi nhân rộng sang ba tool còn lại.

## Tiến độ triển khai — đợt đầu sau kế hoạch

Đã code và unit-test: initializer chia sẻ toàn bộ registration/retry; grid budget
trước cấp phát; alpha matte; shared image importer/PFP empty state; Image Studio
preset + Basic/Advanced + history + settings validation/local save + recipe I/O;
PNG/SVG/TXT, scale/zoom; brightness/gamma/dither strength. Settings-only history
không undo ảnh gốc. Chưa có worker, crop/compare, custom ramp, IndexedDB media,
GPU device-lost recovery hoặc xác nhận visual GPU thực. Có workflow browser riêng
và test nonblank PNG/persistence nhưng cần xem kết quả chạy CI trước khi nghiệm thu.

Đợt kế tiếp: Banner Studio multiline/alignment/spacing, ba quick starts,
copy Markdown và export ảnh; animation clock dừng thật khi pause; density
low/balanced/high và test clock/banner. CI `ASCII Studio quality` tại commit
`cc53a7b1` đã success (run 47534941752). Chưa xác nhận hardware WebGPU hoặc xem
screenshot artifact do endpoint tải artifact bị chặn từ sandbox.
