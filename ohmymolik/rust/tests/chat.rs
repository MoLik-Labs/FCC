use oh_my_molik::chat::{parse_response, request_body, validate_endpoint};
use oh_my_molik::ModelReply;
use serde_json::json;

#[test]
fn endpoint_policy_disallows_credentials_and_ambiguity_but_not_remote() {
    for url in [
        "http://localhost:8082/v1/chat/completions",
        "https://example.com/v1/chat/completions",
        "https://[::1]:8080/a",
    ] {
        assert!(validate_endpoint(url).is_ok());
    }
    for url in [
        "file:///etc/passwd",
        "https://user:pass@example.com/a",
        "https://example.com/?token=x",
        "https://example.com/#frag",
        "https://example.com\\@evil/a",
        "https://example.com/\nheader",
        "https:///missing",
    ] {
        assert!(validate_endpoint(url).is_err(), "{url}");
    }
}

#[test]
fn parse_checks_protocol_and_refuses_incomplete_or_mixed_results() {
    let parse = |value: serde_json::Value| parse_response(value.to_string().as_bytes());
    let choice =
        |reason: &str, message| json!({"choices":[{"finish_reason":reason,"message":message}]});
    assert_eq!(
        parse(choice("stop", json!({"role":"assistant","content":"ok"}))),
        Ok(ModelReply::Final("ok".into()))
    );
    for value in [
        json!({"choices":[]}),
        choice("length", json!({"role":"assistant","content":"partial"})),
        choice(
            "content_filter",
            json!({"role":"assistant","content":"filtered"}),
        ),
        choice("stop", json!({"role":"user","content":"bad"})),
        choice("stop", json!({"role":"assistant","content":""})),
        choice(
            "stop",
            json!({"role":"assistant","content":"x","tool_calls":[{}]}),
        ),
        choice(
            "tool_calls",
            json!({"role":"assistant","content":"text","tool_calls":[{}]}),
        ),
        choice(
            "tool_calls",
            json!({"role":"assistant","tool_calls":[{"id":"x","type":"bad"}]}),
        ),
    ] {
        assert!(parse(value).is_err());
    }
    assert!(request_body("", &[], false, false).is_err());
}

#[test]
fn chat_advertises_paginated_read_schema() {
    let request: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], false, false).unwrap()).unwrap();
    let range = request["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["function"]["name"] == "read_file_range")
        .unwrap();
    assert_eq!(
        range["function"]["parameters"]["required"],
        json!(["path", "start_line", "line_count"])
    );
    assert_eq!(
        range["function"]["parameters"]["additionalProperties"],
        false
    );
}

#[test]
fn chat_advertises_byte_chunk_schema() {
    let request: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], false, false).unwrap()).unwrap();
    let chunk = request["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["function"]["name"] == "read_file_chunk")
        .unwrap();
    assert_eq!(
        chunk["function"]["parameters"]["required"],
        json!(["path", "byte_offset"])
    );
    assert_eq!(
        chunk["function"]["parameters"]["additionalProperties"],
        false
    );
}

#[test]
#[test]
fn run_command_is_advertised_only_when_execution_is_allowed() {
    let plain: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], false, false).unwrap()).unwrap();
    let tools = plain["tools"].as_array().unwrap();
    assert!(tools.iter().all(|t| t["function"]["name"] != "run_command"));
    let prompt = plain["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("Never claim to have modified or executed"));

    let executing: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], false, true).unwrap()).unwrap();
    let tools = executing["tools"].as_array().unwrap();
    let exec = tools
        .iter()
        .find(|t| t["function"]["name"] == "run_command")
        .expect("run_command must be advertised when execution is allowed");
    assert_eq!(
        exec["function"]["parameters"]["required"],
        json!(["argv", "cwd", "timeout_ms"])
    );
    let prompt = executing["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("empty environment"));
}

fn edit_tool_is_advertised_only_when_editing_is_allowed() {
    let plain: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], false, false).unwrap()).unwrap();
    let tools = plain["tools"].as_array().unwrap();
    assert!(tools.iter().all(|t| t["function"]["name"] != "edit_file"));
    let prompt = plain["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("Never claim to have modified"));

    let editing: serde_json::Value =
        serde_json::from_slice(&request_body("test", &[], true, false).unwrap()).unwrap();
    let tools = editing["tools"].as_array().unwrap();
    let edit = tools
        .iter()
        .find(|t| t["function"]["name"] == "edit_file")
        .expect("edit_file must be advertised when editing is allowed");
    assert_eq!(
        edit["function"]["parameters"]["required"],
        json!(["path", "old_text", "new_text", "expected_sha256"])
    );
    let prompt = editing["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("expected_sha256"));
}
