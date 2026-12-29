//! Which precision the voice's quantized kernels may use (ADR-0042).
//!
//! `xn` compiles its int8 kernels in for an AVX build, and those kernels use
//! AVX2 and FMA instructions (`_mm256_maddubs_epi16`, `_mm256_fmadd_ps`). A
//! default `x86-64` build has neither, so its int8 kernels are scalar and the
//! f32 path is the faster one; a build that enables AVX but not AVX2 would
//! die on the i5-3470 reference machine, whose first int8 sentence runs an
//! instruction it has no right to.
//!
//! One x86 build ships, the default one, so the voice speaks in f32 there
//! (ADR-0143). The rule is kept pure so a test injects the features instead of
//! reading the machine.

/// The x86-64 instruction sets that decide whether `xn`'s int8 kernels are
/// faster than its f32 path on the machine running Jarvis. Another
/// architecture has no AVX2, and its kernels follow its own rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuFeatures {
    /// AVX2.
    pub avx2: bool,
    /// FMA3, which `xn`'s vector products use.
    pub fma: bool,
}

impl CpuFeatures {
    /// Reads the features of the processor running Jarvis. Another
    /// architecture has no AVX2: its kernels follow its own rule.
    #[must_use]
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Self {
                avx2: std::arch::is_x86_feature_detected!("avx2"),
                fma: std::arch::is_x86_feature_detected!("fma"),
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            Self {
                avx2: false,
                fma: false,
            }
        }
    }
}

/// Whether `xn`'s int8 kernels are used for the weights on x86-64: the build
/// compiles them in (`build_has_avx2`, the value of
/// `cfg!(target_feature = "avx2")`) and the processor runs them (AVX2 and
/// FMA). Otherwise the f32 path is the faster one (ADR-0042).
#[must_use]
pub const fn int8_kernels_usable(build_has_avx2: bool, cpu: CpuFeatures) -> bool {
    build_has_avx2 && cpu.avx2 && cpu.fma
}

#[cfg(test)]
mod tests {
    use super::{CpuFeatures, int8_kernels_usable};

    /// Features given by hand, never read here: the rule must not depend on
    /// the machine running the tests (AGENTS.md).
    fn cpu(avx2: bool, fma: bool) -> CpuFeatures {
        CpuFeatures { avx2, fma }
    }

    #[test]
    fn int8_needs_avx2_and_fma_in_the_build_and_the_processor() {
        assert!(int8_kernels_usable(true, cpu(true, true)));
        // A build without AVX2 has scalar int8 kernels even on an AVX2
        // processor, so it runs f32.
        assert!(!int8_kernels_usable(false, cpu(true, true)));
        // `xn`'s kernels use FMA as well as AVX2.
        assert!(!int8_kernels_usable(true, cpu(true, false)));
        assert!(!int8_kernels_usable(true, cpu(false, true)));
        assert!(!int8_kernels_usable(true, cpu(false, false)));
    }
}
