# Đặc tả chạy lệnh và cô lập (P5) — bản nháp thiết kế

Trạng thái: **spec, chưa hiện thực**. Không có tool chạy lệnh nào được quảng
cáo cho model cho đến khi ít nhất rung isolation đầu tiên tồn tại và được
kiểm chứng. `--help` hiện nói thật: "Command execution is not implemented."

## 1. Hợp đồng tool

`run_command` — mutation access, cần phê duyệt riêng theo policy execution
(không dùng chung consent của edit):

- Tham số (tất cả bắt buộc, `additionalProperties: false`):
  - `argv`: mảng 1–8 chuỗi, mỗi chuỗi ≤ 4096 byte, không chứa NUL. Phần tử
    đầu là tên thực thi, **không qua shell** (không `sh -c`, không nối ống
    do model viết).
  - `cwd`: thư mục workspace-relative (dùng `resolve()` hiện có, chặn
    traversal/symlink như các tool đọc).
  - `timeout_ms`: 100–120000.
- Environment: **không kế thừa**. Mỗi process nhận env đếm được — khởi điểm
  rỗng, bổ sung qua allowlist cấu hình tĩnh (`PATH` chỉ khi người dùng bật
  rung đó). Không bao giờ truyền `OMM_API_KEY` hoặc biến từ shell của CLI.
- stdin của process: đóng ngay từ đầu. stdout/stderr: chụp có giới hạn
  16 KiB mỗi luồng, đánh dấu `truncated` khi vượt; không chụp env/argv vào
  kết quả nhiều hơn mức cần để tái hiện lệnh.
- Kết quả: `{"exit": <code|null>, "signal": <name|null>, "timed_out": bool,
  "duration_ms": n, "stdout": "...", "stderr": "...", "stdout_truncated":
  bool, "stderr_truncated": bool}`. Kill cả process-group khi timeout.

## 2. Thang isolation và nguyên tắc fail-closed

Không regex, không prefix chuỗi, không danh sách đen làm "sandbox". Mỗi rung
là primitive của OS; rung khai báo trong capability matrix và phải đo được
bằng test breakout:

| Rung | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Không shell, exec trực tiếp | ✓ | ✓ | ✓ |
| cwd khoá trong workspace | ✓ | ✓ | ✓ |
| Kill process-group (timeout) | `setpgid`+`SIGKILL` | `setpgid`+`SIGKILL` | Job Object |
| Resource caps | `setrlimit` (CPU/AS/NOFILE/FSIZE) | `setrlimit` | Job memory/IO |
| Network deny mặc định | `CLONE_NEWNET` | **không có primitive khả dụng** — khai báo unsupported | **không có primitive khả dụng** — khai báo unsupported |
| Filesystem read-only ngoài cwd | mount namespace + bind read-only | Seatbelt (dùng được nhưng deprecated) | restricted token (một phần) |
| Container | n/b nếu runtime có mặt | không | không |

Quy tắc:

- Rung không khả dụng trên nền tảng → `run_command` **từ chối thực thi** với
  lỗi nêu rõ rung thiếu; không bao giờ chạy với ít isolation hơn mà vẫn báo
  thành công ("unsupported không giả vờ an toàn").
- Network-deny là rung bắt buộc cho lệnh do model đề xuất; nếu OS không có
  primitive (macOS/Windows trong bảng trên) thì tool mặc định **tắt hoàn
  toàn** trên nền tảng đó trừ khi người dùng bật `--allow-unsafe-execution`
  (flag riêng, in cảnh báo residual risk ra stderr khi bật).
- Phê duyệt execution tách khỏi edit: preview liệt kê argv, cwd, env keys,
  timeout; `--ask-exec` hỏi từng call, deny mặc định như `--ask-edit`.

## 3. Cancellation và cleanup

- Linux/macOS: child đặt vào process-group riêng (`setpgid(0,0)` ngay khi
  spawn); timeout/cancel → `SIGKILL` cả group, rồi `waitpid` tái hậu kế.
- Windows: child gắn Job Object với `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`;
  đóng handle là kill toàn cây.
- Không tái sử dụng process; mỗi call một process, zombie được thu bằng
  wait chặn có timeout.

## 4. Residual risk (khai báo, không giấu)

- Không phải sandbox kernel-grade: namespace/Job chỉ giảm bề mặt; root trong
  namespace user vẫn có thể phá bộ nhớ của chính nó. Người dùng phải chạy CLI
  với user thường; CLI từ chối chạy tool này khi euid==0.
- macOS/Windows thiếu network-deny nguyên bản → tool tắt trừ khi unsafe flag.
- TOCTOU vẫn tồn tại ở mức thư mục (file swap giữa check và exec) — chấp
  nhận, ghi trong verification sau khi hiện thực.
- argv không qua shell loại bỏ injection shell nhưng không loại injection
  cờ (`--flag` do model đặt) — preview là lớp phòng duy nhất, phê duyệt là
  bắt buộc.

## 5. Thứ tự hiện thực dự kiến

1. Rung 1–3 (exec trực tiếp, cwd, process-group kill) + capability detection
   fail-closed + tests timeout/cancel/output-cap.
2. Rung resource caps theo OS + tests.
3. Rung network/filesystem Linux (user namespace) + test breakout hai chiều.
4. Seatbelt/Job Object cho macOS/Windows hoặc khai báo unsupported.
5. Ma trận e2e per-OS trong CI + mục verification.md.

## 6. Ghi chú đóng P4

- Nhiều file: mỗi `edit_file` là một call độc lập có SHA-256 precondition
  riêng — đó chính là cơ chế conflict; không có transaction toàn repo và
  không quảng cáo như vậy. Đặt nhiều call trong một batch vẫn bị Session
  giới hạn và phê duyệt từng call.
