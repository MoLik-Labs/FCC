use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn accept_with_timeout(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                // Windows hands out accepted sockets in the listener's
                // non-blocking mode, which would turn an early read into a
                // spurious WouldBlock; Unix blocks already, so restore that.
                stream.set_nonblocking(false).unwrap();
                return stream;
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                thread::sleep(Duration::from_millis(10))
            }
            Err(error) => panic!("failed to accept mock request: {error}"),
        }
    }
}

fn request(mut stream: &TcpStream) -> (String, Vec<u8>) {
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let split = loop {
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0);
        raw.extend_from_slice(&buf[..n]);
        if let Some(i) = raw.windows(4).position(|b| b == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let headers = String::from_utf8(raw[..split].to_vec()).unwrap();
    let length: usize = headers
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|s| s.trim().parse().unwrap())
        })
        .unwrap();
    while raw.len() - split < length {
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0);
        raw.extend_from_slice(&buf[..n]);
    }
    (headers, raw[split..split + length].to_vec())
}
fn respond(mut stream: &TcpStream, status: &str, body: &str, extra: &str) {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}", body.len()).unwrap();
}

#[test]
fn cli_executes_read_only_loop_against_mock_endpoint() {
    let root = std::env::temp_dir().join(format!("molik-run-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("hello.txt"), "workspace secret sample").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        for turn in 0..2 {
            let stream = accept_with_timeout(&listener);
            let (headers, body) = request(&stream);
            assert!(headers
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key"));
            let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(value["model"], "example");
            assert_eq!(
                value["messages"][1]["content"],
                "inspect \"quoted\" \\ slash\nsecond line 🦊"
            );
            assert_eq!(value["stream"], false);
            assert!(value["tools"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t["function"]["name"] != "edit_file"));
            assert!(value["tools"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t["function"]["name"] != "run_command"));
            let reply = if turn == 0 {
                serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"call1","type":"function","function":{"name":"read_file","arguments":"{\"path\":\"hello.txt\"}"}}]}}]})
            } else {
                assert_eq!(value["messages"][3]["content"], "workspace secret sample");
                serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"Finished safely.\u{1b}[31m"}}]})
            };
            respond(&stream, "200 OK", &reply.to_string(), "");
        }
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/v1/chat/completions"),
            "--model",
            "example",
            "--workspace",
            root.to_str().unwrap(),
            "--prompt-stdin",
        ])
        .env("OMM_API_KEY", "test-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("inspect \"quoted\" \\ slash\nsecond line 🦊".as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    server.join().unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Finished safely.�[31m\n"
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("test-key"));
}

#[test]
fn redirect_does_not_leak_credentials() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let redirect = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect_port = redirect.local_addr().unwrap().port();
    redirect.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let stream = accept_with_timeout(&listener);
        let _ = request(&stream);
        respond(
            &stream,
            "302 Found",
            "",
            &format!("Location: http://127.0.0.1:{redirect_port}/\r\n"),
        );
    });
    let out = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/"),
            "--model",
            "m",
            "--workspace",
            ".",
            "test",
        ])
        .env("OMM_API_KEY", "test-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("HTTP 302"));
    assert!(redirect.accept().is_err());
}

#[test]
fn cli_model_can_page_through_large_workspace_file() {
    let root = std::env::temp_dir().join(format!("molik-run-range-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let contents = (1..=5000)
        .map(|n| format!("line {n:04} sample text\n"))
        .collect::<String>();
    assert!(contents.len() > 65536);
    fs::write(root.join("large.txt"), contents).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        for turn in 0..2 {
            let stream = accept_with_timeout(&listener);
            let (_, body) = request(&stream);
            let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let reply = if turn == 0 {
                assert!(value["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|tool| tool["function"]["name"] == "read_file_range"));
                serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"range","type":"function","function":{"name":"read_file_range","arguments":"{\"path\":\"large.txt\",\"start_line\":4000,\"line_count\":2}"}}]}}]})
            } else {
                let result: serde_json::Value =
                    serde_json::from_str(value["messages"][3]["content"].as_str().unwrap())
                        .unwrap();
                assert_eq!(result["lines"][0]["text"], "line 4000 sample text");
                assert_eq!(result["next_line"], 4002);
                serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"Read the requested lines."}}]})
            };
            respond(&stream, "200 OK", &reply.to_string(), "");
        }
    });
    let output = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/"),
            "--model",
            "test",
            "--workspace",
            root.to_str().unwrap(),
            "inspect",
        ])
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .env_remove("OMM_API_KEY")
        .output()
        .unwrap();
    server.join().unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Read the requested lines.\n"
    );
}

#[test]
fn allow_edit_runs_hash_preconditioned_edit_through_approval() {
    use oh_my_molik::sha256;
    let root = std::env::temp_dir().join(format!("molik-edit-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let original = "plan: write the test\nstatus: secret sample\n";
    fs::write(root.join("plan.txt"), original).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let digest = sha256::hex_lowercase(&sha256::digest(original.as_bytes()));
    let edit_arguments = serde_json::json!({
        "path": "plan.txt",
        "old_text": "secret sample",
        "new_text": "redacted",
        "expected_sha256": digest,
    })
    .to_string();
    let server = thread::spawn(move || {
        for turn in 0..2 {
            let stream = accept_with_timeout(&listener);
            let (headers, body) = request(&stream);
            assert!(headers
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key"));
            let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let reply = if turn == 0 {
                assert!(value["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["function"]["name"] == "edit_file"));
                assert!(value["messages"][0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("expected_sha256"));
                serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"edit1","type":"function","function":{"name":"edit_file","arguments":edit_arguments}}]}}]})
            } else {
                let result = value["messages"][3]["content"].as_str().unwrap();
                let evidence: serde_json::Value = serde_json::from_str(result).unwrap();
                assert_eq!(evidence["applied"], serde_json::json!(true));
                assert_eq!(evidence["path"], serde_json::json!("plan.txt"));
                serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"Edited and finished."}}]})
            };
            respond(&stream, "200 OK", &reply.to_string(), "");
        }
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/v1/chat/completions"),
            "--model",
            "example",
            "--workspace",
            root.to_str().unwrap(),
            "--allow-edit",
            "--prompt-stdin",
        ])
        .env("OMM_API_KEY", "test-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"update the plan file")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    server.join().unwrap();
    let updated = fs::read(root.join("plan.txt")).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(updated, b"plan: write the test\nstatus: redacted\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Approving edit_file"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("edit preview plan.txt"), "{stderr}");
    assert!(stderr.contains("replace 13 bytes with 8 bytes"), "{stderr}");
    assert!(stderr.contains("-status: secret sample"), "{stderr}");
    assert!(stderr.contains("+redacted"), "{stderr}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Edited and finished.\n"
    );
}

#[test]
fn ask_edit_denies_by_default_and_applies_only_explicit_yes() {
    use oh_my_molik::sha256;
    let root = std::env::temp_dir().join(format!("molik-ask-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let original = "alpha\nbeta\n";
    fs::write(root.join("plan.txt"), original).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let digest = sha256::hex_lowercase(&sha256::digest(original.as_bytes()));
    let first_arguments = serde_json::json!({
        "path": "plan.txt",
        "old_text": "alpha",
        "new_text": "ALPHA",
        "expected_sha256": digest,
    })
    .to_string();
    let second_arguments = serde_json::json!({
        "path": "plan.txt",
        "old_text": "beta",
        "new_text": "BETA",
        "expected_sha256": digest,
    })
    .to_string();
    let server = thread::spawn(move || {
        for turn in 0..3 {
            let stream = accept_with_timeout(&listener);
            let (_headers, body) = request(&stream);
            let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let reply = match turn {
                0 => {
                    serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"ask1","type":"function","function":{"name":"edit_file","arguments":first_arguments}}]}}]})
                }
                1 => {
                    let result = value["messages"][3]["content"].as_str().unwrap();
                    assert_eq!(result, "Tool call denied by user.");
                    serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"ask2","type":"function","function":{"name":"edit_file","arguments":second_arguments}}]}}]})
                }
                _ => {
                    let result = value["messages"][5]["content"].as_str().unwrap();
                    let evidence: serde_json::Value = serde_json::from_str(result).unwrap();
                    assert_eq!(evidence["applied"], serde_json::json!(true));
                    assert_eq!(evidence["path"], serde_json::json!("plan.txt"));
                    serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"Interactive flow done."}}]})
                }
            };
            respond(&stream, "200 OK", &reply.to_string(), "");
        }
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/v1/chat/completions"),
            "--model",
            "example",
            "--workspace",
            root.to_str().unwrap(),
            "--ask-edit",
            "try the plan edits",
        ])
        .env("OMM_API_KEY", "test-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"\ny\n").unwrap();
    let output = child.wait_with_output().unwrap();
    server.join().unwrap();
    let updated = fs::read(root.join("plan.txt")).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(updated, b"alpha\nBETA\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("edit preview plan.txt"), "{stderr}");
    assert!(stderr.contains("Approve this call? [y/N]"), "{stderr}");
    assert!(stderr.contains("Denied; the model is told"), "{stderr}");
    assert!(
        stderr.contains("Approved; the call will run now"),
        "{stderr}"
    );
    assert!(stderr.contains("-alpha"), "{stderr}");
    assert!(stderr.contains("+BETA"), "{stderr}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Interactive flow done.\n"
    );
}

#[cfg(unix)]
#[test]
fn allow_unsafe_execution_runs_commands_through_approval() {
    let root = std::env::temp_dir().join(format!("molik-exec-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let exec_arguments = serde_json::json!({
        "argv": ["echo", "harness"],
        "cwd": ".",
        "timeout_ms": 1000,
    })
    .to_string();
    let server = thread::spawn(move || {
        for turn in 0..2 {
            let stream = accept_with_timeout(&listener);
            let (_headers, body) = request(&stream);
            let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let reply = if turn == 0 {
                let tools = value["tools"].as_array().unwrap();
                assert!(tools.iter().any(|t| t["function"]["name"] == "run_command"));
                assert!(!tools.iter().any(|t| t["function"]["name"] == "edit_file"));
                serde_json::json!({"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"exec1","type":"function","function":{"name":"run_command","arguments":exec_arguments}}]}}]})
            } else {
                let result = value["messages"][3]["content"].as_str().unwrap();
                let evidence: serde_json::Value = serde_json::from_str(result).unwrap();
                assert_eq!(evidence["exit"], serde_json::json!(0), "{result}");
                assert_eq!(
                    evidence["stdout"],
                    serde_json::json!("harness\n"),
                    "{result}"
                );
                serde_json::json!({"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"Executed and finished."}}]})
            };
            respond(&stream, "200 OK", &reply.to_string(), "");
        }
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_oh-my-molik"))
        .args([
            "run",
            "--endpoint",
            &format!("http://127.0.0.1:{port}/v1/chat/completions"),
            "--model",
            "example",
            "--workspace",
            root.to_str().unwrap(),
            "--allow-unsafe-execution",
            "run the echo harness",
        ])
        .env("OMM_API_KEY", "test-key")
        .env("NO_PROXY", "127.0.0.1,localhost")
        .env("no_proxy", "127.0.0.1,localhost")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"").unwrap();
    let output = child.wait_with_output().unwrap();
    server.join().unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no network or filesystem isolation"),
        "{stderr}"
    );
    assert!(stderr.contains("exec preview argv="), "{stderr}");
    assert!(stderr.contains("Approving run_command"), "{stderr}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Executed and finished.\n"
    );
}
