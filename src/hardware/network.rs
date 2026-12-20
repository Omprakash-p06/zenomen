//! Shared network-throughput sampler for the platform providers.
//!
//! Providers read cumulative per-interface byte counters (Linux
//! `/proc/net/dev`, Windows `GetIfTable2`) and feed their sums here. The
//! sampler derives bytes/sec from counter deltas between ticks:
//!
//! * first call — no baseline yet, both rates are `None` (never a fabricated
//!   zero: the UI renders "Unavailable" until tick two);
//! * calls <10 ms apart — the previous rates are returned unchanged instead of
//!   dividing a noisy near-zero delta;
//! * a counter going backwards (interface reset, driver reload) — that
//!   direction reports `None` for one tick and re-baselines.

use std::time::{Duration, Instant};

/// Stateful delta sampler over cumulative receive/transmit byte counters.
#[derive(Debug, Clone, Default)]
pub struct NetworkSampler {
    prev: Option<(u64, u64, Instant)>,
    last: (Option<u64>, Option<u64>),
}

impl NetworkSampler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Derive `(download_bps, upload_bps)` for counters read right now.
    pub fn sample(&mut self, rx_bytes: u64, tx_bytes: u64) -> (Option<u64>, Option<u64>) {
        self.sample_at(Instant::now(), rx_bytes, tx_bytes)
    }

    /// [`Self::sample`] with an explicit clock, for deterministic tests.
    pub fn sample_at(
        &mut self,
        now: Instant,
        rx_bytes: u64,
        tx_bytes: u64,
    ) -> (Option<u64>, Option<u64>) {
        let Some((prev_rx, prev_tx, prev_at)) = self.prev else {
            self.prev = Some((rx_bytes, tx_bytes, now));
            self.last = (None, None);
            return self.last;
        };

        let dt_secs = now.duration_since(prev_at).as_secs_f64();
        if dt_secs < Duration::from_millis(10).as_secs_f64() {
            return self.last;
        }

        let download = counter_rate(prev_rx, rx_bytes, dt_secs);
        let upload = counter_rate(prev_tx, tx_bytes, dt_secs);
        self.prev = Some((rx_bytes, tx_bytes, now));
        self.last = (download, upload);
        self.last
    }
}

/// Bytes/sec between two cumulative readings, or `None` when the counter went
/// backwards (reset) or the interval is unusable.
fn counter_rate(prev: u64, curr: u64, dt_secs: f64) -> Option<u64> {
    if curr < prev || dt_secs <= 0.0 {
        return None;
    }
    Some(((curr - prev) as f64 / dt_secs).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_has_no_baseline() {
        let mut sampler = NetworkSampler::new();
        let now = Instant::now();
        assert_eq!(sampler.sample_at(now, 1_000_000, 500_000), (None, None));
    }

    #[test]
    fn rates_are_counter_deltas_over_elapsed_time() {
        let mut sampler = NetworkSampler::new();
        let t0 = Instant::now();
        sampler.sample_at(t0, 1_000_000, 500_000);
        let (down, up) = sampler.sample_at(t0 + Duration::from_secs(2), 3_000_000, 1_500_000);
        assert_eq!(down, Some(1_000_000));
        assert_eq!(up, Some(500_000));
    }

    #[test]
    fn counter_reset_reports_none_once_then_recovers() {
        let mut sampler = NetworkSampler::new();
        let t0 = Instant::now();
        sampler.sample_at(t0, 5_000_000, 5_000_000);
        // Both counters reset (interface bounced): no rate this tick.
        assert_eq!(
            sampler.sample_at(t0 + Duration::from_secs(1), 100, 100),
            (None, None)
        );
        // Next tick derives from the re-baselined counters.
        let (down, up) = sampler.sample_at(t0 + Duration::from_secs(2), 1_000_100, 100);
        assert_eq!(down, Some(1_000_000));
        assert_eq!(up, Some(0));
    }

    #[test]
    fn sub_10ms_ticks_keep_previous_rates() {
        let mut sampler = NetworkSampler::new();
        let t0 = Instant::now();
        sampler.sample_at(t0, 0, 0);
        let rates = sampler.sample_at(t0 + Duration::from_secs(1), 1_000_000, 0);
        assert_eq!(rates, (Some(1_000_000), Some(0)));
        // 5 ms later the huge instantaneous delta must not be reported.
        let instant = sampler.sample_at(
            t0 + Duration::from_secs(1) + Duration::from_millis(5),
            2_000_000,
            0,
        );
        assert_eq!(instant, rates);
    }
}
