//! Which lines of llama-server's output reach the log: the placement of the
//! model and the speeds, never a request.

use super::is_reported;

#[test]
fn the_placement_of_the_model_is_reported() {
    for line in [
        "I load_tensors: offloaded 33/33 layers to GPU",
        "I common_moe_cache_fit:   --moe-cache-mib        : 8192",
        "I llama_moe_cache: CUDA0 cache = 8192.00 MiB",
        "I common_params_fit_impl: projected to use 5681 MiB of device memory vs. 7107 MiB of free device memory",
        "I common_params_fit_impl:   - CUDA0 (NVIDIA GeForce RTX 4060): 26 layers,   4897 MiB used,   2209 MiB free",
        "I llama_kv_cache: size =  544.00 MiB ( 32768 cells,   8 layers,  1/1 seqs), K (q8_0):  272.00 MiB, V (q8_0):  272.00 MiB",
        "I sched_reserve:      CUDA0 compute buffer size =   224.02 MiB",
        "E ggml_backend_cuda_buffer_type_alloc_buffer: allocating 3945.31 MiB on device 0: cudaMalloc failed: out of memory",
    ] {
        assert!(is_reported(line), "{line}");
    }
}

#[test]
fn the_speed_of_an_answer_is_reported() {
    let line = "I slot print_timing: id  0 | task 12 |        eval time =    1500.00 ms /    60 tokens (   25.00 ms per token,    40.00 tokens per second)";
    assert!(is_reported(line));
}

#[test]
fn a_failed_request_is_not_reported() {
    for line in [
        "E srv    send_error: task id = 3, error: the request quotes « mon mot de passe »",
        "I srv    load_model: loading model 'C:\\Users\\someone\\model.gguf'",
        "W srv  server_setup: security: no API key is set",
    ] {
        assert!(!is_reported(line), "{line}");
    }
}

#[test]
fn a_line_without_a_level_letter_is_not_reported() {
    for line in [
        "load_tensors: offloaded 33/33 layers to GPU",
        "0.00.904.860 I load_tensors: offloaded 33/33 layers to GPU",
        "D load_tensors: layer   0 assigned to device CUDA0",
        "",
    ] {
        assert!(!is_reported(line), "{line}");
    }
}
