//! Read-only best-effort workspace inspection. Not an OS sandbox.
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

const MAX_FILE: u64 = 64 * 1024;
const MAX_ENTRIES: usize = 200;
const MAX_SCAN: u64 = 4 * 1024 * 1024;
// JSON escaping may expand each byte up to sixfold. Keep within Session's 64 KiB result limit.
const MAX_PAGE_BYTES: usize = 8 * 1024;
const MAX_PAGE_LINES: u64 = 200;

/// A single source of truth for the Chat and MCP tool schemas.
pub fn tool_specs() -> Vec<Value> {
    vec![
        json!({"name":"list_files", "description":"List entries in a workspace-relative directory", "parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}}),
        json!({"name":"read_file", "description":"Read a UTF-8 file up to 64 KiB in the selected workspace", "parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false}}),
        json!({"name":"read_file_range", "description":"Read a numbered page of UTF-8 lines. Use next_line to continue; scanning is capped at the first 4 MiB.", "parameters":{"type":"object","properties":{"path":{"type":"string"},"start_line":{"type":"integer","minimum":1},"line_count":{"type":"integer","minimum":1,"maximum":200}},"required":["path","start_line","line_count"],"additionalProperties":false}}),
        json!({"name":"read_file_chunk", "description":"Read up to 8 KiB of UTF-8 text at a byte offset. Start at zero and use next_offset to continue, even beyond 4 MiB. The offset must be a UTF-8 character boundary.", "parameters":{"type":"object","properties":{"path":{"type":"string"},"byte_offset":{"type":"integer","minimum":0}},"required":["path","byte_offset"],"additionalProperties":false}}),
    ]
}

pub(crate) fn valid_tool_arguments(name: &str, value: &Value) -> bool {
    let Some(args) = value.as_object() else {
        return false;
    };
    if args.get("path").and_then(Value::as_str).is_none() {
        return false;
    }
    match name {
        "read_file" | "list_files" => args.len() == 1,
        "read_file_chunk" => {
            args.len() == 2 && args.get("byte_offset").and_then(Value::as_u64).is_some()
        }
        "read_file_range" => {
            args.len() == 3
                && args
                    .get("start_line")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| n > 0)
                && args
                    .get("line_count")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| (1..=MAX_PAGE_LINES).contains(&n))
        }
        _ => false,
    }
}

fn is_git_metadata(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    let name = name
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.']);
    name.eq_ignore_ascii_case(".git")
}

pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    pub fn new(root: &Path) -> Result<Self, &'static str> {
        let root = fs::canonicalize(root).map_err(|_| "cannot resolve workspace")?;
        if root
            .components()
            .any(|part| matches!(part, Component::Normal(name) if is_git_metadata(name)))
        {
            return Err("workspace cannot be inside git metadata");
        }
        if !root.is_dir() {
            return Err("workspace must be an existing directory");
        }
        Ok(Self { root })
    }

    fn resolve(&self, path: &str) -> Result<PathBuf, &'static str> {
        if path.is_empty() || path.len() > 4096 || path.contains('\0') {
            return Err("invalid workspace path");
        }
        let mut result = self.root.clone();
        for part in Path::new(path).components() {
            match part {
                Component::CurDir => {}
                Component::Normal(name) => {
                    if is_git_metadata(name) {
                        return Err("git metadata is not available");
                    }
                    result.push(name);
                    let metadata =
                        fs::symlink_metadata(&result).map_err(|_| "path is unavailable")?;
                    if metadata.file_type().is_symlink() {
                        return Err("symlinks are not supported");
                    }
                }
                _ => return Err("path must be relative and cannot traverse parents"),
            }
        }
        Ok(result)
    }

    /// Model-visible failures are intentionally generic; file names and content
    /// returned by successful calls will be sent to the selected model endpoint.
    pub fn call(&self, name: &str, arguments: &str) -> String {
        self.try_call(name, arguments)
            .unwrap_or_else(|error| format!("error: {error}"))
    }

    /// Structured result for protocol adapters; unlike `call`, file content
    /// beginning with `error:` cannot be mistaken for an execution failure.
    pub fn try_call(&self, name: &str, arguments: &str) -> Result<String, &'static str> {
        let args: Value = serde_json::from_str(arguments).map_err(|_| "invalid tool arguments")?;
        if !valid_tool_arguments(name, &args) {
            return Err("invalid tool arguments");
        }
        let path = args["path"].as_str().ok_or("invalid tool arguments")?;
        if name == "read_file_chunk" {
            return self.read_chunk(path, args["byte_offset"].as_u64().unwrap());
        }
        if name == "read_file_range" {
            return self.read_range(
                path,
                args["start_line"].as_u64().unwrap(),
                args["line_count"].as_u64().unwrap(),
            );
        }
        self.call_path(name, path)
    }

    fn read_chunk(&self, path: &str, offset: u64) -> Result<String, &'static str> {
        let resolved = self.resolve(path)?;
        let info = fs::symlink_metadata(&resolved).map_err(|_| "path is unavailable")?;
        if !info.file_type().is_file() {
            return Err("path is not a regular file");
        }
        let mut file = File::open(resolved).map_err(|_| "cannot open file")?;
        if offset > file.metadata().map_err(|_| "cannot inspect file")?.len() {
            return Err("byte offset exceeds file size");
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|_| "cannot seek file")?;
        // Four lookahead bytes let us distinguish a split character from a malformed one.
        let mut bytes = Vec::new();
        file.take((MAX_PAGE_BYTES + 4) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "cannot read file")?;
        let candidate = bytes.len().min(MAX_PAGE_BYTES);
        let end = match std::str::from_utf8(&bytes[..candidate]) {
            Ok(_) => candidate,
            Err(e) if e.error_len().is_none() && candidate == MAX_PAGE_BYTES => {
                let valid = e.valid_up_to();
                // The incomplete final codepoint must be complete and valid in the lookahead.
                let suffix = &bytes[valid..];
                if !(1..=suffix.len().min(4)).any(|n| std::str::from_utf8(&suffix[..n]).is_ok()) {
                    return Err("file is not UTF-8 text");
                }
                valid
            }
            Err(_) => return Err("file is not UTF-8 text"),
        };
        if bytes[..end].contains(&0) {
            return Err("file is not UTF-8 text");
        }
        let text = std::str::from_utf8(&bytes[..end]).map_err(|_| "file is not UTF-8 text")?;
        let next = if bytes.len() > end {
            Some(
                offset
                    .checked_add(end as u64)
                    .ok_or("byte offset overflow")?,
            )
        } else {
            None
        };
        Ok(json!({"byte_offset":offset,"text":text,"next_offset":next}).to_string())
    }

    fn read_range(&self, path: &str, start: u64, count: u64) -> Result<String, &'static str> {
        let resolved = self.resolve(path)?;
        let info = fs::symlink_metadata(&resolved).map_err(|_| "path is unavailable")?;
        if !info.file_type().is_file() {
            return Err("path is not a regular file");
        }
        let file = File::open(resolved).map_err(|_| "cannot open file")?;
        let mut reader = BufReader::new(file.take(MAX_SCAN + 1));
        let mut bytes = Vec::new();
        let mut scanned = 0u64;
        let mut current = 1u64;
        let mut page_bytes = 0usize;
        let mut lines = Vec::new();
        let mut next = None;
        loop {
            bytes.clear();
            let size = reader
                .read_until(b'\n', &mut bytes)
                .map_err(|_| "cannot read file")?;
            if size == 0 {
                break;
            }
            scanned += size as u64;
            if scanned > MAX_SCAN {
                return Err("file range exceeds scan limit");
            }
            if current >= start {
                if bytes.last() == Some(&b'\n') {
                    bytes.pop();
                    if bytes.last() == Some(&b'\r') {
                        bytes.pop();
                    }
                }
                if bytes.len() > MAX_PAGE_BYTES {
                    return Err("line exceeds page size limit");
                }
                if bytes.contains(&0) {
                    return Err("file is not UTF-8 text");
                }
                let text = std::str::from_utf8(&bytes).map_err(|_| "file is not UTF-8 text")?;
                if page_bytes + bytes.len() > MAX_PAGE_BYTES {
                    next = Some(current);
                    break;
                }
                page_bytes += bytes.len();
                lines.push(json!({"line":current,"text":text}));
                if lines.len() as u64 == count {
                    if !reader
                        .fill_buf()
                        .map_err(|_| "cannot read file")?
                        .is_empty()
                    {
                        next = Some(current + 1);
                    }
                    break;
                }
            }
            current += 1;
        }
        Ok(json!({"lines":lines,"next_line":next}).to_string())
    }

    pub(crate) fn call_path(&self, name: &str, path: &str) -> Result<String, &'static str> {
        let resolved = self.resolve(path)?;
        match name {
            "read_file" => {
                let info = fs::symlink_metadata(&resolved).map_err(|_| "path is unavailable")?;
                if !info.file_type().is_file() {
                    return Err("path is not a regular file");
                }
                let file = File::open(resolved).map_err(|_| "cannot open file")?;
                let mut bytes = Vec::new();
                file.take(MAX_FILE + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| "cannot read file")?;
                if bytes.len() as u64 > MAX_FILE {
                    return Err("file exceeds size limit");
                }
                if bytes.contains(&0) {
                    return Err("file is not UTF-8 text");
                }
                String::from_utf8(bytes).map_err(|_| "file is not UTF-8 text")
            }
            "list_files" => {
                let dir = fs::read_dir(resolved).map_err(|_| "cannot read directory")?;
                let mut entries = Vec::new();
                let mut truncated = false;
                for entry in dir {
                    let entry = entry.map_err(|_| "cannot read directory")?;
                    if entries.len() >= MAX_ENTRIES {
                        truncated = true;
                        break;
                    }
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if is_git_metadata(entry.file_name().as_os_str()) {
                        continue;
                    }
                    let kind = entry.file_type().map_err(|_| "cannot inspect entry")?;
                    let kind = if kind.is_symlink() {
                        "symlink"
                    } else if kind.is_dir() {
                        "directory"
                    } else if kind.is_file() {
                        "file"
                    } else {
                        "other"
                    };
                    entries.push(json!({"name":name,"type":kind}));
                }
                entries.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                Ok(json!({"entries":entries,"truncated":truncated}).to_string())
            }
            _ => Err("unknown tool"),
        }
    }
}
