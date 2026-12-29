//! The listing of llama-server b13551, read and chosen from.

use super::{
    Device, DeviceId, DeviceListing, DeviceMemory, Devices, GpuBackend, GraphicsChoice, Mib,
};

/// What `ggml_vk_print_gpu_info` writes for a device, at `--verbose`.
fn vulkan_log(index: u32, name: &str, uma: u8) -> String {
    format!(
        "0.00.049.213 D ggml_vulkan: {index} = {name} (AMD proprietary driver) | uma: {uma} | \
         rebar: 1 | fp16: 1 | bf16: 0 | fp8: 0 | fp4: 0 | warp size: 64 | shared memory: 32768 | \
         int dot: 1 | matrix cores: KHR_coopmat\n"
    )
}

fn listing(devices: &[&str], stderr: &str) -> DeviceListing {
    DeviceListing {
        stdout: format!("Available devices:\n  {}\n", devices.join("\n  ")),
        stderr: stderr.to_owned(),
    }
}

/// The machine of JAR-509: an RX 6800 XT beside the processor's graphics
/// chip, which announces the machine's memory as its own.
fn radeon_and_chip() -> Devices {
    let log =
        vulkan_log(0, "AMD Radeon(TM) Graphics", 1) + &vulkan_log(1, "AMD Radeon RX 6800 XT", 0);
    Devices::read(&listing(
        &[
            "Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)",
            "Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)",
        ],
        &log,
    ))
    .unwrap()
}

fn chosen(devices: &Devices, choice: GraphicsChoice) -> String {
    devices.place(choice).map_or_else(
        || "left to llama-server".to_owned(),
        |placement| placement.to_string(),
    )
}

#[test]
fn a_real_listing_is_read_with_its_name_in_parentheses() {
    // Captured from `llama-server --verbose --list-devices` at b13551 on
    // Mesa's software device.
    let devices = Devices::read(&DeviceListing {
        stdout: "Available devices:\n  Vulkan0: llvmpipe (LLVM 20.1.2, 256 bits) (16087 MiB, 14960 MiB free)\n".to_owned(),
        stderr: "0.00.056.429 D ggml_vulkan: Found 1 Vulkan devices:\n0.00.056.739 D ggml_vulkan: 0 = llvmpipe (LLVM 20.1.2, 256 bits) (llvmpipe) | uma: 0 | rebar: 1 | fp16: 1\n0.00.056.740 D ggml_vulkan: Warning: Device type is CPU. This is probably not the device you want.\n".to_owned(),
    })
    .unwrap();
    assert_eq!(
        devices.0,
        [Device {
            id: DeviceId {
                backend: GpuBackend::Vulkan,
                index: 0
            },
            name: "llvmpipe (LLVM 20.1.2, 256 bits)".to_owned(),
            total: Mib::new(16_087),
            free: Mib::new(14_960),
            memory: DeviceMemory::Shared,
        }]
    );
    // It computes on the processor: never a card.
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "none");
}

#[test]
fn a_dedicated_radeon_wins_over_a_chip_that_announces_more_memory() {
    let devices = radeon_and_chip();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "Vulkan1");
    assert_eq!(chosen(&devices, GraphicsChoice::Vulkan), "Vulkan1");
    assert_eq!(chosen(&devices, GraphicsChoice::Processor), "none");
}

#[test]
fn a_chip_that_shares_memory_is_taken_only_when_asked_for() {
    let devices = Devices::read(&listing(
        &["Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)"],
        &vulkan_log(0, "AMD Radeon(TM) Graphics", 1),
    ))
    .unwrap();
    assert_eq!(devices.best(), None);
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "none");
    assert_eq!(chosen(&devices, GraphicsChoice::Vulkan), "Vulkan0");
}

#[test]
fn cuda_wins_for_a_card_both_backends_list_a_few_mib_apart() {
    let devices = Devices::read(&listing(
        &[
            "CUDA0: NVIDIA GeForce RTX 4070 Ti (12281 MiB, 11000 MiB free)",
            "Vulkan0: NVIDIA GeForce RTX 4070 Ti (12282 MiB, 11500 MiB free)",
        ],
        &vulkan_log(0, "NVIDIA GeForce RTX 4070 Ti", 0),
    ))
    .unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "CUDA0");
    assert_eq!(chosen(&devices, GraphicsChoice::Vulkan), "Vulkan0");
}

#[test]
fn the_most_memory_wins_whatever_the_vendor() {
    let devices = Devices::read(&listing(
        &[
            "CUDA0: NVIDIA GeForce RTX 4060 (8187 MiB, 7000 MiB free)",
            "Vulkan0: NVIDIA GeForce RTX 4060 (8187 MiB, 7000 MiB free)",
            "Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)",
        ],
        &(vulkan_log(0, "NVIDIA GeForce RTX 4060", 0) + &vulkan_log(1, "AMD Radeon RX 6800 XT", 0)),
    ))
    .unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "Vulkan1");
    assert_eq!(chosen(&devices, GraphicsChoice::Cuda), "CUDA0");
}

#[test]
fn the_second_nvidia_card_is_named_by_its_own_number() {
    let devices = Devices::read(&listing(
        &[
            "CUDA0: NVIDIA GeForce RTX 3060 (12287 MiB, 11000 MiB free)",
            "CUDA1: NVIDIA GeForce RTX 4090 (24563 MiB, 23000 MiB free)",
        ],
        "",
    ))
    .unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "CUDA1");
}

#[test]
fn two_equal_cards_give_the_first() {
    let devices = Devices::read(&listing(
        &[
            "Vulkan0: AMD Radeon RX 7900 XTX (24560 MiB, 20000 MiB free)",
            "Vulkan1: AMD Radeon RX 7900 XTX (24560 MiB, 24000 MiB free)",
        ],
        &(vulkan_log(0, "AMD Radeon RX 7900 XTX", 0) + &vulkan_log(1, "AMD Radeon RX 7900 XTX", 0)),
    ))
    .unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "Vulkan0");
}

/// Logs that say nothing Jarvis reads of whose memory the devices count: no
/// line, another word, another value.
fn unreadable_logs() -> [String; 3] {
    let log =
        vulkan_log(0, "AMD Radeon(TM) Graphics", 1) + &vulkan_log(1, "NVIDIA GeForce RTX 4080", 0);
    [
        String::new(),
        log.replace("uma:", "unified memory:"),
        log.replace("uma: 1", "uma: yes")
            .replace("uma: 0", "uma: no"),
    ]
}

#[test]
fn a_device_of_unknown_memory_never_beats_a_known_card() {
    for log in unreadable_logs() {
        let devices = Devices::read(&listing(
            &[
                "CUDA0: NVIDIA GeForce RTX 4080 (16375 MiB, 15000 MiB free)",
                "Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)",
                "Vulkan1: NVIDIA GeForce RTX 4080 (16376 MiB, 15000 MiB free)",
            ],
            &log,
        ))
        .unwrap();
        assert_eq!(
            chosen(&devices, GraphicsChoice::Automatic),
            "CUDA0",
            "{log}"
        );
    }
}

#[test]
fn devices_of_unknown_memory_alone_are_left_to_llama_server() {
    for log in unreadable_logs() {
        let devices = Devices::read(&listing(
            &[
                "Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)",
                "Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)",
            ],
            &log,
        ))
        .unwrap();
        // The journey sizes no model on a memory that may be the machine's.
        assert_eq!(devices.best(), None, "{log}");
        assert_eq!(
            chosen(&devices, GraphicsChoice::Automatic),
            "left to llama-server",
            "{log}"
        );
        assert_eq!(chosen(&devices, GraphicsChoice::Processor), "none");
    }
}

#[test]
fn a_card_known_as_dedicated_wins_over_an_unknown_one_of_its_backend() {
    let devices = Devices::read(&listing(
        &[
            "Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)",
            "Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)",
        ],
        &vulkan_log(1, "AMD Radeon RX 6800 XT", 0),
    ))
    .unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "Vulkan1");
    assert_eq!(chosen(&devices, GraphicsChoice::Vulkan), "Vulkan1");
}

#[test]
fn a_backend_the_machine_lacks_is_served_as_automatic() {
    assert_eq!(chosen(&radeon_and_chip(), GraphicsChoice::Cuda), "Vulkan1");
}

#[test]
fn a_machine_without_a_device_runs_on_the_processor() {
    let devices = Devices::read(&listing(&["(none)"], "")).unwrap();
    assert_eq!(chosen(&devices, GraphicsChoice::Automatic), "none");
}

#[test]
fn what_is_not_a_known_listing_decides_nothing() {
    for stdout in [
        "",
        "error: invalid argument: --list-devices",
        "Available devices:\n  ROCm0: AMD Radeon RX 6800 XT (16368 MiB, 16000 MiB free)\n",
        "Available devices:\n  CUDAx: Bad (64 MiB, 10 MiB free)\n",
        "Available devices:\n  CUDA0: Bad (many MiB, 10 MiB free)\n",
    ] {
        let listing = DeviceListing {
            stdout: stdout.to_owned(),
            stderr: String::new(),
        };
        assert_eq!(Devices::read(&listing), None, "{stdout}");
    }
}
