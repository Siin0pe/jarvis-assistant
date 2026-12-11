//! The random API key llama-server gets at every launch.

/// A new random API key: 32 bytes from the operating system, in hex.
pub(crate) fn new_api_key() -> Result<String, getrandom::Error> {
    let (a, b, c, d) = (
        getrandom::u64()?,
        getrandom::u64()?,
        getrandom::u64()?,
        getrandom::u64()?,
    );
    Ok(format!("{a:016x}{b:016x}{c:016x}{d:016x}"))
}

#[cfg(test)]
mod tests;
