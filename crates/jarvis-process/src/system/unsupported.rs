//! A system with no adapter: the build stops here, by name, instead of
//! failing later on a missing `Current`.

compile_error!(
    "jarvis-process supports Windows, Linux and macOS only (ADR-0014): add an adapter in src/system/ that implements `System`"
);
