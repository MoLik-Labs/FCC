use std::process::Command;

#[test]
fn help_version_and_invalid_arguments_are_truthful() {
    let bin = env!("CARGO_BIN_EXE_oh-my-molik");
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(text.contains("--allow-edit"));
    assert!(text.contains("--ask-edit"));
    assert!(text.contains("--allow-unsafe-execution"));
    assert!(text.contains("SHA-256"));
    assert!(
        text.contains("Network and filesystem isolation are not implemented"),
        "{text}"
    );
    assert!(text.contains("The MCP server always stays read-only"));
    let version = Command::new(bin).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert!(String::from_utf8(version.stdout).unwrap().contains("0.1.0"));
    assert_eq!(
        Command::new(bin).arg("bogus").status().unwrap().code(),
        Some(2)
    );
    let duplicate = Command::new(bin)
        .args([
            "run",
            "--endpoint",
            "http://127.0.0.1:9",
            "--model",
            "m",
            "--workspace",
            ".",
            "--allow-edit",
            "--allow-edit",
        ])
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate --allow-edit"));
    let duplicate = Command::new(bin)
        .args([
            "run",
            "--endpoint",
            "http://127.0.0.1:9",
            "--model",
            "m",
            "--workspace",
            ".",
            "--ask-edit",
            "--ask-edit",
        ])
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate --ask-edit"));
    let duplicate = Command::new(bin)
        .args([
            "run",
            "--endpoint",
            "http://127.0.0.1:9",
            "--model",
            "m",
            "--workspace",
            ".",
            "--allow-unsafe-execution",
            "--allow-unsafe-execution",
        ])
        .output()
        .unwrap();
    assert_eq!(duplicate.status.code(), Some(1));
    let text = String::from_utf8_lossy(&duplicate.stderr);
    assert!(text.contains("duplicate --allow-unsafe-execution"));
    let exclusive = Command::new(bin)
        .args([
            "run",
            "--endpoint",
            "http://127.0.0.1:9",
            "--model",
            "m",
            "--workspace",
            ".",
            "--allow-edit",
            "--ask-edit",
            "prompt",
        ])
        .output()
        .unwrap();
    assert_eq!(exclusive.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&exclusive.stderr).contains("mutually exclusive"));
    let conflicting = Command::new(bin)
        .args([
            "run",
            "--endpoint",
            "http://127.0.0.1:9",
            "--model",
            "m",
            "--workspace",
            ".",
            "--ask-edit",
            "--prompt-stdin",
        ])
        .output()
        .unwrap();
    assert_eq!(conflicting.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&conflicting.stderr).contains("do not combine"));
}

#[test]
fn theme_commands_list_and_inspect_without_claiming_to_set_a_theme() {
    let bin = env!("CARGO_BIN_EXE_oh-my-molik");
    let output = Command::new(bin).args(["theme", "list"]).output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.lines().any(|line| line == "forest"));
    assert!(text.lines().any(|line| line == "catppuccin-mocha"));
    let output = Command::new(bin)
        .args(["theme", "show", "catppuccin-mocha"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("#1E1E2E"));
    assert_eq!(
        Command::new(bin)
            .args(["theme", "show", "missing"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        Command::new(bin)
            .args(["theme", "show", "forest", "extra"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}
