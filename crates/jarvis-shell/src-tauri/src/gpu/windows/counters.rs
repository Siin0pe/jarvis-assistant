//! Windows adapter identity and per-engine counters. PDH query handles
//! survive between samples because utilization is a rate.
#![expect(
    unsafe_code,
    reason = "DXGI enumeration and wildcard PDH arrays require Win32 FFI"
)]

use jarvis_protocol::{GpuSample, Mib};
use std::collections::HashMap;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

#[derive(Debug)]
pub(super) struct Adapter {
    pub name: String,
    pub dedicated: u32,
    pub luid: String,
}

pub(super) fn adapters() -> Vec<Adapter> {
    let mut result = Vec::new();
    // SAFETY: the factory and adapters are owned COM interfaces on this
    // thread. GetDesc1 initializes its output before returning success.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return result;
        };
        for index in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(index) else {
                break;
            };
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            let len = desc
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(desc.Description.len());
            let Ok(dedicated) = u32::try_from(desc.DedicatedVideoMemory >> 20) else {
                continue;
            };
            result.push(Adapter {
                name: String::from_utf16_lossy(&desc.Description[..len]),
                dedicated,
                luid: format!(
                    "luid_0x{:08x}_0x{:08x}_",
                    desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart
                ),
            });
        }
    }
    result
}

#[derive(Debug, Default)]
pub(super) struct Counters {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
}

// SAFETY: PDH query handles are not thread-affine. Only one blocking
// worker can access this query at a time, via exclusive mutable access.
unsafe impl Send for Counters {}

impl Drop for Counters {
    fn drop(&mut self) {
        if !self.query.is_invalid() {
            // SAFETY: this is the only owner. Closing releases both counters.
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

impl Counters {
    pub(super) fn open() -> Option<Self> {
        let mut counters = Self::default();
        // SAFETY: live system query, valid output slots and static UTF-16
        // counter paths. Missing counters remain unavailable.
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &raw mut counters.query) != 0 {
                return None;
            }
            PdhAddEnglishCounterW(
                counters.query,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &raw mut counters.engines,
            );
            PdhAddEnglishCounterW(
                counters.query,
                w!(r"\GPU Adapter Memory(*)\Dedicated Usage"),
                0,
                &raw mut counters.memory,
            );
            PdhCollectQueryData(counters.query);
        }
        Some(counters)
    }

    pub(super) fn sample(&mut self, luid: &str) -> GpuSample {
        // SAFETY: exclusive access to a live query, retained until Drop.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return GpuSample::default();
        }
        let mut sample = GpuSample::default();
        let mut loads = HashMap::<String, f64>::new();
        visit(self.engines, false, |name, item| {
            let Some((_, engine)) = name.split_once(luid) else {
                return;
            };
            // SAFETY: visit requested PDH_FMT_DOUBLE for the engine counter.
            let value = unsafe { item.FmtValue.Anonymous.doubleValue };
            if value.is_finite() && value >= 0.0 {
                *loads.entry(engine.to_owned()).or_default() += value;
            }
        });
        // Sum the processes of each physical engine, then keep the busiest.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "bounded percentage for the HUD"
        )]
        let load = loads
            .into_values()
            .reduce(f64::max)
            .map(|v| v.min(100.0) as f32);
        sample.gpu_percent = load;
        visit(self.memory, true, |name, item| {
            if name.starts_with(luid) {
                // SAFETY: the memory counter was requested as PDH_FMT_LARGE.
                let bytes = unsafe { item.FmtValue.Anonymous.largeValue };
                sample.vram_used_mib = u32::try_from(bytes >> 20).ok().map(Mib::new);
            }
        });
        sample
    }
}

fn visit(
    counter: PDH_HCOUNTER,
    bytes: bool,
    mut accept: impl FnMut(&str, &PDH_FMT_COUNTERVALUE_ITEM_W),
) {
    if counter.is_invalid() {
        return;
    }
    let format = if bytes { PDH_FMT_LARGE } else { PDH_FMT_DOUBLE };
    let mut size = 0;
    let mut count = 0;
    // SAFETY: the first call measures the buffer. The second gets aligned
    // storage at least that large. On growth PDH returns MORE_DATA, which
    // discards this tick. Names live inside the buffer until the visit ends.
    unsafe {
        if PdhGetFormattedCounterArrayW(counter, format, &raw mut size, &raw mut count, None)
            != PDH_MORE_DATA
            || size == 0
        {
            return;
        }
        let slots = (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
        let mut data = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); slots];
        if PdhGetFormattedCounterArrayW(
            counter,
            format,
            &raw mut size,
            &raw mut count,
            Some(data.as_mut_ptr()),
        ) != 0
        {
            return;
        }
        for item in data.iter().take(count as usize) {
            if item.FmtValue.CStatus <= 1
                && !item.szName.is_null()
                && let Ok(name) = item.szName.to_string()
            {
                accept(&name.to_ascii_lowercase(), item);
            }
        }
    }
}
