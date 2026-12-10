// Data leaf: Microsoft's ONNX Runtime release the app ships (JAR-178), with
// the license and third-party notices its MIT license requires with a copy
// (JAR-219), each checked by SHA-256.
//
// It imports nothing: the fetch (`../onnxruntime.mjs`) and the bundle's
// configuration read it, and a test can judge it on its own (JAR-288, the
// `squares` model: a release is data, its fetch is the edge).

/**
 * Microsoft's release of ONNX Runtime the app ships (JAR-178): 1.31.0, the
 * first the wake word's models run on. The archive is checked by its
 * publish digest; each file inside is checked too, measured from that archive.
 *
 * `files` are the files the Windows bundle ships and copies into
 * `crates/jarvis-shell/src-tauri/resources/` (JAR-219): the DLL, and the
 * license and third-party notices the MIT license requires with a copy.
 */
export const RELEASE = {
  version: "1.31.0",
  name: "onnxruntime-win-x64-1.31.0",
  url: "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/onnxruntime-win-x64-1.31.0.zip",
  sha256: "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
  files: [
    {
      variable: "JARVIS_ORT_DLL",
      name: "onnxruntime.dll",
      entry: "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll",
      sha256: "0c42dc4e278f0968fdf9ebf1b1e54a74c657a9942e70803e453c91993451cf4c",
    },
    {
      variable: "JARVIS_ORT_LICENSE",
      name: "onnxruntime-LICENSE",
      entry: "onnxruntime-win-x64-1.31.0/LICENSE",
      sha256: "c250d6278f0b47a6439fb7592b08b58a55eb9f535aa49a1db63211c3f982b674",
    },
    {
      variable: "JARVIS_ORT_NOTICES",
      name: "onnxruntime-ThirdPartyNotices.txt",
      entry: "onnxruntime-win-x64-1.31.0/ThirdPartyNotices.txt",
      sha256: "c53a76501ef60db6f865f20599f220761201ac4057683acefdab37d861b86622",
    },
  ],
};
