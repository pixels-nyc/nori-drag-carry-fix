//! Lock-free / low-overhead latency ringbuffer for input pipeline telemetry.
//!
//! Records end-to-end latency (in microseconds) across the input pipeline
//! (`input_event -> action_dispatch -> frame_commit`) tagged by modality:
//! `touch`, `touchpad`, `stylus`, `keyboard`, `ipc_intent`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use niri_ipc::{InputPerfStats, ModalityPerfStats};

pub const PERF_WINDOW_SIZE: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfModality {
    Touch,
    Touchpad,
    Stylus,
    Keyboard,
    IpcIntent,
}

impl PerfModality {
    pub const ALL: [Self; 5] = [
        Self::Touch,
        Self::Touchpad,
        Self::Stylus,
        Self::Keyboard,
        Self::IpcIntent,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Touch => "touch",
            Self::Touchpad => "touchpad",
            Self::Stylus => "stylus",
            Self::Keyboard => "keyboard",
            Self::IpcIntent => "ipc_intent",
        }
    }
}

/// Fixed-size lock-free ringbuffer for a single input modality.
pub struct ModalityRingBuffer {
    slots: Box<[AtomicU64; PERF_WINDOW_SIZE]>,
    write_idx: AtomicUsize,
    total_samples: AtomicU64,
}

impl Default for ModalityRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl ModalityRingBuffer {
    pub fn new() -> Self {
        let mut vec = Vec::with_capacity(PERF_WINDOW_SIZE);
        for _ in 0..PERF_WINDOW_SIZE {
            vec.push(AtomicU64::new(0));
        }
        let slots: Box<[AtomicU64; PERF_WINDOW_SIZE]> = vec
            .into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!());

        Self {
            slots,
            write_idx: AtomicUsize::new(0),
            total_samples: AtomicU64::new(0),
        }
    }

    /// Records a single latency sample in microseconds (lock-free, O(1)).
    #[inline]
    pub fn record_us(&self, latency_us: u64) {
        let idx = self.write_idx.fetch_add(1, Ordering::Relaxed) % PERF_WINDOW_SIZE;
        self.slots[idx].store(latency_us, Ordering::Relaxed);
        self.total_samples.fetch_add(1, Ordering::Relaxed);
    }

    /// Computes `samples`, `p50_us`, `p95_us`, `p99_us`, `max_us` over the current window.
    pub fn snapshot(&self) -> ModalityPerfStats {
        let total = self.total_samples.load(Ordering::Relaxed);
        let count = (total as usize).min(PERF_WINDOW_SIZE);
        if count == 0 {
            return ModalityPerfStats::default();
        }

        let mut samples = Vec::with_capacity(count);
        for i in 0..count {
            samples.push(self.slots[i].load(Ordering::Relaxed));
        }
        samples.sort_unstable();

        let max_us = *samples.last().unwrap_or(&0);
        let p50_us = percentile(&samples, 50);
        let p95_us = percentile(&samples, 95);
        let p99_us = percentile(&samples, 99);

        ModalityPerfStats {
            samples: total,
            p50_us,
            p95_us,
            p99_us,
            max_us,
        }
    }
}

fn percentile(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * pct) / 100;
    sorted[idx]
}

/// Per-modality latency collector for the compositor input pipeline.
#[derive(Default)]
pub struct InputPerfCollector {
    touch: ModalityRingBuffer,
    touchpad: ModalityRingBuffer,
    stylus: ModalityRingBuffer,
    keyboard: ModalityRingBuffer,
    ipc_intent: ModalityRingBuffer,
}

impl InputPerfCollector {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    fn ring(&self, modality: PerfModality) -> &ModalityRingBuffer {
        match modality {
            PerfModality::Touch => &self.touch,
            PerfModality::Touchpad => &self.touchpad,
            PerfModality::Stylus => &self.stylus,
            PerfModality::Keyboard => &self.keyboard,
            PerfModality::IpcIntent => &self.ipc_intent,
        }
    }

    /// Records a latency sample in microseconds for `modality`.
    #[inline]
    pub fn record_us(&self, modality: PerfModality, latency_us: u64) {
        self.ring(modality).record_us(latency_us);
    }

    /// Records elapsed microseconds since `start`.
    #[inline]
    pub fn record_since(&self, modality: PerfModality, start: Instant) {
        let us = start.elapsed().as_micros() as u64;
        self.record_us(modality, us);
    }

    /// Exports a full `InputPerfStats` snapshot for IPC `Request::InputPerfStats`.
    pub fn snapshot(&self) -> InputPerfStats {
        let mut modalities = HashMap::with_capacity(PerfModality::ALL.len());
        for m in PerfModality::ALL {
            modalities.insert(m.as_str().to_string(), self.ring(m).snapshot());
        }
        InputPerfStats {
            modalities,
            window_size: PERF_WINDOW_SIZE,
        }
    }
}
