use oh_my_molik::workspace::Workspace;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static COUNT: AtomicU64 = AtomicU64::new(0);
fn temp() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "molik-workspace-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
fn reads_bounded_files_and_rejects_escape_and_git() {
    let root = temp();
    fs::write(root.join("hello.txt"), "safe text").unwrap();
    fs::write(root.join("large"), vec![b'x'; 65537]).unwrap();
    fs::write(root.join("binary"), b"\0").unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    assert!(Workspace::new(&root.join(".git")).is_err());
    let w = Workspace::new(&root).unwrap();
    assert_eq!(w.call("read_file", r#"{"path":"hello.txt"}"#), "safe text");
    for path in [
        "../outside",
        "/etc/passwd",
        ".git/config",
        ".GIT/config",
        ".git./config",
        ".git::$DATA",
        "large",
        "binary",
    ] {
        let args = serde_json::json!({"path":path}).to_string();
        assert!(w.call("read_file", &args).starts_with("error:"), "{path}");
    }
    assert!(w
        .call("read_file", r#"{"path":"hello.txt","extra":true}"#)
        .starts_with("error:"));
    let listing = w.call("list_files", r#"{"path":"."}"#);
    assert!(listing.contains("hello.txt"));
    assert!(!listing.contains(".git"));
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn refuses_symlink_paths() {
    use std::os::unix::fs::symlink;
    let root = temp();
    symlink("/etc/passwd", root.join("link")).unwrap();
    let w = Workspace::new(&root).unwrap();
    assert!(w
        .call("read_file", r#"{"path":"link"}"#)
        .starts_with("error:"));
    assert!(w
        .try_call(
            "read_file_range",
            r#"{"path":"link","start_line":1,"line_count":1}"#
        )
        .is_err());
    assert!(w
        .try_call("read_file_chunk", r#"{"path":"link","byte_offset":0}"#)
        .is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn paginated_read_supports_large_files_and_preserves_line_numbers() {
    let root = temp();
    let content = (1..=7000)
        .map(|n| format!("line {n:04} 🦊\r\n"))
        .collect::<String>();
    assert!(content.len() > 65536);
    fs::write(root.join("large.txt"), content).unwrap();
    let w = Workspace::new(&root).unwrap();
    let page: serde_json::Value = serde_json::from_str(
        &w.try_call(
            "read_file_range",
            r#"{"path":"large.txt","start_line":4500,"line_count":2}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        page["lines"],
        serde_json::json!([
            {"line":4500,"text":"line 4500 🦊"},
            {"line":4501,"text":"line 4501 🦊"}
        ])
    );
    assert_eq!(page["next_line"], 4502);
    let last: serde_json::Value = serde_json::from_str(
        &w.try_call(
            "read_file_range",
            r#"{"path":"large.txt","start_line":7000,"line_count":2}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(last["lines"][0]["line"], 7000);
    assert!(last["next_line"].is_null());
    let past: serde_json::Value = serde_json::from_str(
        &w.try_call(
            "read_file_range",
            r#"{"path":"large.txt","start_line":7001,"line_count":2}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(past["lines"].as_array().unwrap().is_empty());
    assert!(past["next_line"].is_null());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn paginated_read_enforces_bounds_and_safety() {
    let root = temp();
    fs::write(root.join("sample"), "a\nb\nc").unwrap();
    fs::write(root.join("wide"), "x".repeat(8193)).unwrap();
    fs::write(root.join("binary"), b"bad\0data").unwrap();
    fs::write(root.join("invalid"), b"\xff\n").unwrap();
    fs::write(
        root.join("huge"),
        format!("{}\ntarget", "a".repeat(4 * 1024 * 1024)),
    )
    .unwrap();
    let w = Workspace::new(&root).unwrap();
    for args in [
        r#"{"path":"sample","start_line":0,"line_count":1}"#,
        r#"{"path":"sample","start_line":1,"line_count":0}"#,
        r#"{"path":"sample","start_line":1,"line_count":201}"#,
        r#"{"path":"sample","start_line":1.1,"line_count":1}"#,
        r#"{"path":"sample","start_line":1,"line_count":1,"extra":true}"#,
        r#"{"path":"../outside","start_line":1,"line_count":1}"#,
        r#"{"path":"wide","start_line":1,"line_count":1}"#,
        r#"{"path":"binary","start_line":1,"line_count":1}"#,
        r#"{"path":"invalid","start_line":1,"line_count":1}"#,
        r#"{"path":"huge","start_line":2,"line_count":1}"#,
    ] {
        assert!(w.try_call("read_file_range", args).is_err(), "{args}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn range_pages_limit_encoded_result_and_never_lose_a_line() {
    let root = temp();
    // JSON will expand each control character by a factor of six.
    let a = "\u{1}".repeat(6000);
    let b = "b".repeat(3000);
    fs::write(root.join("escaped"), format!("{a}\n{b}\nend")).unwrap();
    let w = Workspace::new(&root).unwrap();
    let first = w
        .try_call(
            "read_file_range",
            r#"{"path":"escaped","start_line":1,"line_count":3}"#,
        )
        .unwrap();
    assert!(first.len() <= 64 * 1024);
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["lines"].as_array().unwrap().len(), 1);
    assert_eq!(first["next_line"], 2);
    let next: serde_json::Value = serde_json::from_str(
        &w.try_call(
            "read_file_range",
            r#"{"path":"escaped","start_line":2,"line_count":3}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(next["lines"][0]["text"], b);
    assert_eq!(next["lines"][1]["text"], "end");
    assert!(next["next_line"].is_null());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn chunk_read_continues_beyond_four_megabytes_without_splitting_unicode() {
    let root = temp();
    let mut content = "a".repeat(4 * 1024 * 1024 + 8191);
    content.push('🦊');
    content.push_str("done");
    fs::write(root.join("big"), &content).unwrap();
    let w = Workspace::new(&root).unwrap();
    let args = serde_json::json!({"path":"big","byte_offset":4 * 1024 * 1024});
    let first = w.try_call("read_file_chunk", &args.to_string()).unwrap();
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["byte_offset"], 4 * 1024 * 1024);
    assert_eq!(first["text"].as_str().unwrap().len(), 8191);
    let next = first["next_offset"].as_u64().unwrap();
    assert_eq!(next, 4 * 1024 * 1024 + 8191);
    let last: serde_json::Value = serde_json::from_str(
        &w.try_call(
            "read_file_chunk",
            &serde_json::json!({"path":"big","byte_offset":next}).to_string(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(last["text"], "🦊done");
    assert!(last["next_offset"].is_null());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn chunk_read_checks_offsets_utf8_binary_and_arguments() {
    let root = temp();
    fs::write(root.join("unicode"), "a🦊b").unwrap();
    fs::write(root.join("invalid"), b"bad\xff").unwrap();
    fs::write(root.join("binary"), b"hi\0").unwrap();
    let w = Workspace::new(&root).unwrap();
    for args in [
        r#"{"path":"unicode","byte_offset":2}"#,
        r#"{"path":"unicode","byte_offset":7}"#,
        r#"{"path":"invalid","byte_offset":0}"#,
        r#"{"path":"binary","byte_offset":0}"#,
        r#"{"path":"../secret","byte_offset":0}"#,
        r#"{"path":"unicode","byte_offset":-1}"#,
        r#"{"path":"unicode","byte_offset":0,"extra":true}"#,
        r#"{"path":"unicode"}"#,
    ] {
        assert!(w.try_call("read_file_chunk", args).is_err(), "{args}");
    }
    let eof: serde_json::Value = serde_json::from_str(
        &w.try_call("read_file_chunk", r#"{"path":"unicode","byte_offset":6}"#)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(eof["text"], "");
    assert!(eof["next_offset"].is_null());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn chunk_pages_roundtrip_unicode_and_keep_encoded_response_bounded() {
    let root = temp();
    for symbol in ["é", "文", "🦊"] {
        for split in 0..4 {
            let content = format!(
                "{}{}{}",
                "\u{1}".repeat(8192 - split),
                symbol,
                "z".repeat(8195)
            );
            fs::write(root.join("case"), &content).unwrap();
            let w = Workspace::new(&root).unwrap();
            let mut offset = 0u64;
            let mut observed = String::new();
            for _ in 0..4 {
                let result = w
                    .try_call(
                        "read_file_chunk",
                        &serde_json::json!({"path":"case","byte_offset":offset}).to_string(),
                    )
                    .unwrap();
                assert!(result.len() <= 64 * 1024);
                let result: serde_json::Value = serde_json::from_str(&result).unwrap();
                let text = result["text"].as_str().unwrap();
                observed.push_str(text);
                if let Some(next) = result["next_offset"].as_u64() {
                    assert!(next > offset);
                    assert_eq!(next - offset, text.len() as u64);
                    offset = next;
                } else {
                    break;
                }
            }
            assert_eq!(observed, content, "symbol {symbol} split {split}");
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn chunk_rejects_truncated_utf8_at_page_boundary() {
    let root = temp();
    let mut bytes = vec![b'a'; 8191];
    bytes.push(0xf0);
    fs::write(root.join("incomplete"), bytes).unwrap();
    let w = Workspace::new(&root).unwrap();
    assert!(w
        .try_call(
            "read_file_chunk",
            r#"{"path":"incomplete","byte_offset":0}"#
        )
        .is_err());
    fs::remove_dir_all(root).unwrap();
}
