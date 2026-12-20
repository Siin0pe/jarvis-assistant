//! The lines of `llama-server`'s error output that reach Jarvis's log: where
//! the model sits (layers on the GPU, memory of each device, what
//! `--fit` decided) and the speed of each answer.
//!
//! Every other line stays out of the log, as it may hold user content: at
//! its default verbosity llama-server prints the message of a failed request
//! (`send_error`'s `SRV_ERR("task id = %d, error: %s")`, `server-context.cpp`),
//! which can quote the request. A line is logged only when its source is one
//! of [`REPORTED`], whose messages are figures, device names and file sizes.
//!
//! The launch sets the line's shape (`--log-prefix --no-log-timestamps
//! --log-colors off`, [`LOG_FORMAT_ARGS`]): a level letter, a space, then the
//! source and `:` (`I load_tensors: offloaded 33/33 layers to GPU`,
//! `common/log.cpp`). A line of another shape is not logged.

/// The arguments that give each line of llama-server's output the shape this
/// module reads.
pub(crate) const LOG_FORMAT_ARGS: [&str; 4] =
    ["--log-prefix", "--no-log-timestamps", "--log-colors", "off"];

/// The sources whose lines are logged, as llama.cpp names them at the start
/// of a message.
const REPORTED: [&str; 12] = [
    // The CUDA devices found, with their memory.
    "ggml_cuda_init:",
    // What `--fit` and `--moe-cache-fit` measured and decided, per device.
    "common_params_fit_impl:",
    "common_fit_params:",
    "common_moe_cache_fit:",
    "common_memory_breakdown_print:",
    // The layers and MoE cache put on the GPU and the size of each buffer.
    "load_tensors:",
    "llama_moe_cache:",
    "llama_kv_cache:",
    "llama_memory_recurrent:",
    "sched_reserve:",
    // A buffer that did not fit on the GPU.
    "ggml_backend_cuda_buffer_type_alloc_buffer:",
    // The speed of an answer: prompt and generation, tokens per second.
    "slot print_timing:",
];

/// Whether `line` of llama-server's error output goes to the log.
pub(crate) fn is_reported(line: &str) -> bool {
    let Some(message) = ["I ", "W ", "E "]
        .iter()
        .find_map(|level| line.strip_prefix(level))
    else {
        return false;
    };
    REPORTED.iter().any(|source| message.starts_with(source))
}

/// Logs `line` of llama-server's error output when [`is_reported`] lets it
/// through. Called on the task that reads the output, once per line.
pub(crate) fn report(line: &str) {
    if is_reported(line) {
        tracing::info!(target: "llama_server", "{line}");
    }
}

#[cfg(test)]
mod tests;
