//! What a thread's priority is, shared by the module of each system.

/// The nice value a voice thread asks for on Linux: 10 steps above a
/// program at the default 0, the gap the bench measured with the load
/// niced to 10 and the voice at 0 (ADR-0032).
pub const VOICE_NICE: i32 = -10;

/// A thread's scheduling priority, as its system states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Priority {
    /// Windows: the priority relative to the process's class
    /// (`GetThreadPriority`): 0 is normal, 1 above normal.
    Relative(i32),
    /// Linux: the nice value, from -20 (first served) to 19.
    Nice(i32),
    /// macOS: the quality of service class (`qos_class_t`), such as `0x21`
    /// for `QOS_CLASS_USER_INTERACTIVE`.
    QosClass(u32),
}

/// What [`ThreadPriority::raise_current`](crate::ThreadPriority::raise_current) obtained: compare `after` with
/// `before` to know whether the system let the thread rise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Raised {
    /// The thread's priority before.
    pub before: Priority,
    /// Its priority after, read back from the system.
    pub after: Priority,
}
