// Data leaf: the llama.cpp release the Windows installer ships (ADR-0070),
// with the files of each archive the application needs and the
// notice the bundle must carry.
//
// It imports nothing: the fetch and the staging (`../llama-server.mjs`) read
// it, and a test can judge it on its own.

/** The Rust target the sidecar is named for (`llama-server-<triple>.exe`). */
export const TRIPLE = "x86_64-pc-windows-msvc";

/**
 * llama.cpp build b13551 (2026-12-20), CUDA 13.5, and the cudart bundle its
 * releases publish for it. b13551 includes Muse Glimmer 1.5 vision support
 * (llama.cpp #35153, #35195) and `--moe-cache-fit` (ADR-0117). CUDA 13.5 for
 * Blackwell cards (sm_120): the release workflow's default architecture
 * list holds `120a-real` only from CUDA 12.8 on, and the 12.4 build stops at
 * `90-virtual`, a PTX the driver would have to compile for the card at its
 * first start (`ggml/src/ggml-cuda/CMakeLists.txt`; ADR-0070). A
 * CUDA 13.x application runs on a Windows NVIDIA driver 580 or later (NVIDIA's
 * CUDA Toolkit release notes, table 2: CUDA 13.0 is the R580 branch, and
 * "existing CUDA 13.x applications run on drivers >=580"); `jarvis-model` says so
 * when llama-server cannot start for lack of it. The cudart archive has no
 * version in its name: the digest is what pins it.
 */
export const RELEASE = {
  tag: "b13551",
  cuda: "13.5",
  archives: [
    {
      name: "llama-b13551-bin-win-cuda-13.5-x64.zip",
      url: "https://github.com/ggml-org/llama.cpp/releases/download/b13551/llama-b13551-bin-win-cuda-13.5-x64.zip",
      sha256: "4d1b31eda0b33210f3b35a779b6e572f762c55fd638b5b329d5eaf2aa4f9bcaf",
      // What the application needs of the archive: the server's launcher and
      // its library, the ggml backends (CUDA, and the CPU ones it falls back
      // on), and the OpenMP runtime and its license. Not the other tools.
      entries: [
        "llama-server.exe",
        "llama-server-impl.dll",
        "llama-common.dll",
        "llama.dll",
        "mtmd.dll",
        "ggml.dll",
        "ggml-base.dll",
        "ggml-cuda.dll",
        "ggml-rpc.dll",
        "libomp.dll",
        "ggml-cpu-alderlake.dll",
        "ggml-cpu-cannonlake.dll",
        "ggml-cpu-cascadelake.dll",
        "ggml-cpu-cooperlake.dll",
        "ggml-cpu-haswell.dll",
        "ggml-cpu-icelake.dll",
        "ggml-cpu-ivybridge.dll",
        "ggml-cpu-piledriver.dll",
        "ggml-cpu-sandybridge.dll",
        "ggml-cpu-sapphirerapids.dll",
        "ggml-cpu-skylakex.dll",
        "ggml-cpu-sse42.dll",
        "ggml-cpu-x64.dll",
        "ggml-cpu-zen4.dll",
        "LICENSE-LLVM-OpenMP",
      ],
    },
    {
      name: "cudart-llama-bin-win-cuda-13.5-x64.zip",
      url: "https://github.com/ggml-org/llama.cpp/releases/download/b13551/cudart-llama-bin-win-cuda-13.5-x64.zip",
      sha256: "c2bf4cc202bfbaaa7a0b75f5082457c3811326947bb216059b72839d844e9cba",
      // The three files of NVIDIA CUDA Toolkit EULA, Attachment A, that
      // llama-server loads: the CUDA runtime and cuBLAS.
      entries: ["cudart64_13.dll", "cublas64_13.dll", "cublasLt64_13.dll"],
    },
    {
      // Only the matching dynamic backend. The base libraries remain those
      // of the CUDA archive, so each machine loads one copy of ggml.
      name: "llama-b13551-bin-win-vulkan-x64.zip",
      url: "https://github.com/ggml-org/llama.cpp/releases/download/b13551/llama-b13551-bin-win-vulkan-x64.zip",
      sha256: "b6dd8f6cd0e05e83de28c798c44dcf0003b1f72fcf5c44852a6d31798d159a48",
      entries: ["ggml-vulkan.dll"],
    },
  ],
  /** The OpenMP license, which keeps the name the bundle gives it. */
  licenseEntry: "LICENSE-LLVM-OpenMP",
  licenseName: "llama-server-LICENSE-LLVM-OpenMP",
  /** The notice the repository holds (llama.cpp's MIT license, NVIDIA's terms). */
  notice: "notices/llama-server-NOTICE.txt",
  noticeName: "llama-server-NOTICE.txt",
};
