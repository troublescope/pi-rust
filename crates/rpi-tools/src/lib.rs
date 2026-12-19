//! Mirrors `packages/agent/src/harness` (tools + env + session + compaction).
//!
//! M4 scope: `ExecutionEnv` trait + `OsExecutionEnv` + `InMemoryExecutionEnv` +
//! file-mutation-queue + read/write/edit/bash tools + edit-diff + utils
//! (truncate, shell-output, image, path-utils). Session/compaction arrive in M5
//! (these live in `pi-harness`, not here).
//!
//! Workspace dep chain: `pi-telemetry → pi-ai → pi-agent → pi-tools →
//! pi-harness → pi-cli`. `pi-tools` depends on `pi-agent` (for the `AgentTool`
//! trait) and `pi-ai` (for `Tool`/content types).

#![forbid(unsafe_code)]

use std::path::PathBuf;

/// True when running inside Termux on Android (`TERMUX_VERSION` is set and non-empty).
pub fn is_termux() -> bool {
    std::env::var_os("TERMUX_VERSION").is_some_and(|value| !value.is_empty())
}

/// Locate an executable on `PATH` without spawning a shell.
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Resolve a POSIX shell for the current environment.
///
/// Prefers `$PREFIX/bin/bash` (Termux) and `$PREFIX/bin/sh`, then `$SHELL`,
/// then `bash`/`sh` looked up on `PATH`. Never assumes `/bin/*` exists.
pub fn resolve_posix_shell() -> Option<PathBuf> {
    if let Some(prefix) = std::env::var_os("PREFIX") {
        let prefix = PathBuf::from(prefix);
        for name in ["bash", "sh"] {
            let candidate = prefix.join("bin").join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(shell) = std::env::var_os("SHELL") {
        let shell = PathBuf::from(shell);
        if shell.is_absolute() && shell.is_file() {
            return Some(shell);
        }
    }
    find_on_path("bash")
        .or_else(|| find_on_path("sh"))
        .and_then(|found| {
            if found.is_absolute() {
                Some(found)
            } else {
                std::env::current_dir().ok().map(|cwd| cwd.join(found))
            }
        })
}

mod clixml;
pub mod env;
pub mod error;
pub mod file_io;
pub mod file_mutation_queue;
pub mod image;
pub mod image_processing;
pub mod in_memory;
pub mod os_env;
pub mod output_decode;
pub mod path_utils;
pub mod shell_output;
pub mod truncate;

pub mod utils {
    pub mod git;
    pub mod open_browser;
}

pub mod tools;
pub use tools::{
    create_bash_tool, create_edit_tool, create_powershell_tool, create_read_tool,
    create_write_tool, BashExecution, BashPrepare, BashToolOptions, ExecutionToolContext,
    ProcessedImage, ReadImageProcessor, ReadToolOptions,
};

pub use env::{
    ExecutionEnv, FileContent, FileInfo, FileKind, FileSystem, Shell, ShellExecOptions,
    ShellOutput, WriterLease,
};
pub use error::{
    io_to_file_code, io_to_file_error, ExecutionError, ExecutionErrorCode, FileError, FileErrorCode,
};
pub use file_mutation_queue::{
    get_mutation_queue_key, with_file_mutation_queue, MutatingEnv, MutationQueueRegistry,
};
pub use image::{detect_supported_image_mime_type, encode_base64};
pub use in_memory::{InMemoryExecutionEnv, ShellScript};
pub use os_env::{is_host_private_env, OsExecutionEnv, HOST_PRIVATE_ENV};
pub use path_utils::{normalize_tool_path, resolve_read_tool_path, resolve_tool_path};
pub use truncate::{
    format_size, split_lines_for_counting, truncate_head, truncate_line, truncate_tail,
    TruncateLineOutput, TruncationLimit, TruncationOptions, TruncationResult, DEFAULT_MAX_BYTES,
    DEFAULT_MAX_LINES,
};
