//! Which precision the voice's quantized kernels may use (ADR-0042,
//! JAR-179).
//!
//! `xn` compiles its int8 kernels in for an AVX build, and those kernels use
//! AVX2 and FMA instructions (`_mm256_maddubs_epi16`, `_mm256_fmadd_ps`). A
//! default `x86-64` build has neither, so its int8 kernels are scalar and the
//! f32 path is the faster one; a build that enables AVX but not AVX2 would
//! die on the i5-3470 reference machine, whose first int8 sentence runs an
//! instruction it has no right to.
//!
//! The application is meant to ship twice (JAR-179): the default `x86-64`
//! build, and an `x86-64-v3` build whose int8 kernels are compiled in. The
//! app picks the second at launch when the processor runs it faster, and the
//! rule here is the one it uses, kept pure so a test injects the features
//! instead of reading the machine.

/// The x86-64 instruction sets that decide whether `xn`'s int8 kernels are
/// faster than its f32 path on the machine running Jarvis. Another
/// architecture has no AVX2, and its kernels follow its own rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuFeatures {
    /// AVX2.
    pub avx2: bool,
    /// FMA3, which `xn`'s vector products use.
    pub fma: bool,
    /// BMI1, BMI2, F16C, LZCNT and MOVBE, all of them: the compiler uses
    /// them anywhere in an `x86-64-v3` build, and a virtual machine may hide
    /// one while it shows AVX2.
    pub rest_of_v3: bool,
}

impl CpuFeatures {
    /// Reads the features of the processor running Jarvis. Another
    /// architecture has no AVX2: its kernels follow its own rule, and the
    /// `x86-64-v3` build is an x86-64 one.
    #[must_use]
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        {
            Self {
                avx2: std::arch::is_x86_feature_detected!("avx2"),
                fma: std::arch::is_x86_feature_detected!("fma"),
                rest_of_v3: std::arch::is_x86_feature_detected!("bmi1")
                    && std::arch::is_x86_feature_detected!("bmi2")
                    && std::arch::is_x86_feature_detected!("f16c")
                    && std::arch::is_x86_feature_detected!("lzcnt")
                    && std::arch::is_x86_feature_detected!("movbe"),
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            Self {
                avx2: false,
                fma: false,
                rest_of_v3: false,
            }
        }
    }

    /// Whether the `x86-64-v3` build runs here, and faster: its int8 kernels
    /// need AVX2 and FMA, and the rest of its instructions must be there too,
    /// or it dies of an illegal instruction.
    #[must_use]
    pub const fn runs_avx2_build(self) -> bool {
        self.avx2 && self.fma && self.rest_of_v3
    }
}

/// Whether `xn`'s int8 kernels are used for the weights on x86-64: the build
/// compiles them in (`build_has_avx2`, the value of
/// `cfg!(target_feature = "avx2")`) and the processor runs them
/// (`cpu.runs_avx2_build()`). Otherwise the f32 path is the faster one
/// (ADR-0042).
#[must_use]
pub const fn int8_kernels_usable(build_has_avx2: bool, cpu: CpuFeatures) -> bool {
    build_has_avx2 && cpu.runs_avx2_build()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Features given by hand, never read here: the rule must not depend on
    /// the machine running the tests (AGENTS.md).
    fn cpu(avx2: bool, fma: bool) -> CpuFeatures {
        CpuFeatures {
            avx2,
            fma,
            rest_of_v3: true,
        }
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

    #[test]
    fn the_avx2_build_is_wanted_only_where_its_kernels_run() {
        assert!(cpu(true, true).runs_avx2_build());
        assert!(!cpu(true, false).runs_avx2_build());
        assert!(!cpu(false, true).runs_avx2_build());
        assert!(!cpu(false, false).runs_avx2_build());
        // AVX2 and FMA shown, another instruction of the build hidden.
        let hidden = CpuFeatures {
            rest_of_v3: false,
            ..cpu(true, true)
        };
        assert!(!hidden.runs_avx2_build());
    }
}
