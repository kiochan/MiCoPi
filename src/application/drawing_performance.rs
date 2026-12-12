//! Bounded, transient timing counters; never record diagnostics into document history.
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Timings {
    count: u64,
    total_us: u64,
    max_us: u64,
    over_8ms: u64,
}
impl Timings {
    pub(crate) fn observe(&mut self, elapsed: Duration) {
        let us = elapsed.as_micros().min(u64::MAX as u128) as u64;
        self.count = self.count.saturating_add(1);
        self.total_us = self.total_us.saturating_add(us);
        self.max_us = self.max_us.max(us);
        self.over_8ms = self.over_8ms.saturating_add(u64::from(us >= 8_000));
    }
    pub(crate) fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"count":self.count,"total_us":self.total_us,
            "max_us":self.max_us,"over_8ms":self.over_8ms})
    }
}

#[derive(Default)]
pub(crate) struct DisplayPerformance {
    compose: Timings,
    convert_submit: Timings,
    refresh: Timings,
    regions: u64,
    full: u64,
    pixels: u64,
    largest_batch_pixels: u64,
    render_errors: u64,
}
impl DisplayPerformance {
    #[cfg(any(test, all(windows, feature = "desktop")))]
    pub(crate) fn observe(
        &mut self,
        compose: Duration,
        convert_submit: Duration,
        regions: &[[usize; 4]],
        size: [usize; 2],
        failed: bool,
    ) {
        self.refresh.observe(compose.saturating_add(convert_submit));
        self.compose.observe(compose);
        self.render_errors = self.render_errors.saturating_add(u64::from(failed));
        if regions.is_empty() {
            return;
        }
        self.convert_submit.observe(convert_submit);
        let mut pixels = 0u64;
        for &[x0, y0, x1, y1] in regions {
            pixels += ((x1 - x0) * (y1 - y0)) as u64;
            if [x0, y0, x1, y1] == [0, 0, size[0], size[1]] {
                self.full = self.full.saturating_add(1);
            }
        }
        self.regions = self.regions.saturating_add(regions.len() as u64);
        self.pixels = self.pixels.saturating_add(pixels);
        self.largest_batch_pixels = self.largest_batch_pixels.max(pixels);
    }

    fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"refresh":self.refresh.snapshot(),
            "compose":self.compose.snapshot(), "convert_submit":self.convert_submit.snapshot(),
            "regions":self.regions, "full":self.full, "pixels":self.pixels,
            "largest_batch_pixels":self.largest_batch_pixels, "render_errors": self.render_errors})
    }
}

#[derive(Default)]
struct InkPerformance {
    queue: Timings,
    packets: u64,
    largest_batch: u32,
    discarded: u64,
    missing_history: u64,
}

impl InkPerformance {
    fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"queue":self.queue.snapshot(),"packets":self.packets,
            "largest_batch":self.largest_batch,"discarded":self.discarded,
            "missing_history":self.missing_history})
    }
}

#[derive(Default)]
pub(crate) struct DrawingPerformance {
    ink: InkPerformance,
    pub(crate) display: DisplayPerformance,
    pub(crate) tool_input: Timings,
    pub(crate) tool_down: Timings,
    plan_checks: u64,
    plan_hits: u64,
    adjustment_checks: u64,
    adjustment_hits: u64,
    pub(crate) input_ui: Timings,
    pub(crate) replay_flush: Timings,
    pub(crate) replay_worker: Timings,
    pub(crate) replay_wait: Timings,
}
impl DrawingPerformance {
    pub(crate) fn observe_admission(&mut self, plan_hit: bool, schema_hit: Option<bool>) {
        self.plan_checks = self.plan_checks.saturating_add(1);
        self.plan_hits = self.plan_hits.saturating_add(u64::from(plan_hit));
        if let Some(hit) = schema_hit {
            self.adjustment_checks = self.adjustment_checks.saturating_add(1);
            self.adjustment_hits = self.adjustment_hits.saturating_add(u64::from(hit));
        }
    }

    #[cfg(any(test, all(windows, feature = "desktop")))]
    pub(crate) fn observe_ink(
        &mut self,
        wait: Option<Duration>,
        packets: u32,
        discarded: u64,
        missing: u64,
    ) {
        if let Some(wait) = wait {
            self.ink.queue.observe(wait);
            self.ink.packets = self.ink.packets.saturating_add(u64::from(packets));
            self.ink.largest_batch = self.ink.largest_batch.max(packets);
        }
        self.ink.discarded = self.ink.discarded.saturating_add(discarded);
        self.ink.missing_history = self.ink.missing_history.saturating_add(missing);
    }

    #[cfg(all(windows, feature = "desktop"))]
    pub(crate) fn input_count(&self) -> u64 {
        self.tool_input.count
    }

    pub(crate) fn snapshot(&self) -> serde_json::Value {
        serde_json::json!({"tool_input":self.tool_input.snapshot(),
            "tool_down":self.tool_down.snapshot(),
            "paint_admission":{"plan_checks":self.plan_checks,"plan_hits":self.plan_hits,
                "adjustment_checks":self.adjustment_checks,"adjustment_hits":self.adjustment_hits},
            "input_ui":self.input_ui.snapshot(),
            "ink":self.ink.snapshot(),
            "display":self.display.snapshot(),
            "replay_flush":self.replay_flush.snapshot(),
            "replay_worker":self.replay_worker.snapshot(),
            "replay_wait":self.replay_wait.snapshot(),
            "scope":"Cumulative Session wall time, not end-to-end tablet latency"})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_checks_do_not_count_plain_masks_as_adjustment_hits() {
        let mut d = DrawingPerformance::default();
        d.observe_admission(false, None);
        d.observe_admission(true, None);
        d.observe_admission(false, Some(false));
        d.observe_admission(true, Some(true));
        d.observe_admission(false, Some(true));
        assert_eq!(
            d.snapshot()["paint_admission"],
            serde_json::json!({
                "plan_checks":5, "plan_hits":2, "adjustment_checks":3, "adjustment_hits":2
            })
        );
    }
    #[test]
    fn ink_queue_counts_only_real_batches_and_keeps_loss_visible() {
        let mut d = DrawingPerformance::default();
        d.observe_ink(None, 0, 0, 0);
        assert_eq!(d.snapshot()["ink"]["queue"]["count"], 0);
        d.observe_ink(Some(Duration::from_micros(8050)), 137, 0, 0);
        d.observe_ink(Some(Duration::from_micros(30)), 2, 0, 4);
        d.observe_ink(None, 0, 4096, 0);
        let snap = d.snapshot();
        assert_eq!(snap["ink"]["queue"]["count"], 2);
        assert_eq!(snap["ink"]["queue"]["over_8ms"], 1);
        assert_eq!(snap["ink"]["packets"], 139);
        assert_eq!(snap["ink"]["largest_batch"], 137);
        assert_eq!(snap["ink"]["discarded"], 4096);
        assert_eq!(snap["ink"]["missing_history"], 4);
        assert_eq!(snap["input_ui"]["count"], 0);
    }

    #[test]
    fn display_counts_sparse_pixels_and_combined_spikes_without_fictitious_uploads() {
        let mut timing = DrawingPerformance::default();
        timing.display.observe(
            Duration::from_micros(4_600),
            Duration::from_micros(3_400),
            &[[1, 2, 9, 10], [500, 370, 508, 378]],
            [512, 384],
            false,
        );
        timing.display.observe(
            Duration::from_micros(7),
            Duration::ZERO,
            &[],
            [512, 384],
            true,
        );
        let d = &timing.snapshot()["display"];
        assert_eq!(d["refresh"]["count"], 2);
        assert_eq!(d["refresh"]["over_8ms"], 1);
        assert_eq!(d["compose"]["count"], 2);
        assert_eq!(d["compose"]["over_8ms"], 0);
        assert_eq!(d["convert_submit"]["count"], 1);
        assert_eq!(d["regions"], 2);
        assert_eq!(d["full"], 0);
        assert_eq!(d["pixels"], 128);
        assert_eq!(d["render_errors"], 1);
        timing.display.observe(
            Duration::ZERO,
            Duration::ZERO,
            &[[0, 0, 512, 384]],
            [512, 384],
            false,
        );
        let d = &timing.snapshot()["display"];
        assert_eq!(d["full"], 1);
        assert_eq!(d["largest_batch_pixels"], 512 * 384);
        assert_eq!(d["pixels"], 512 * 384 + 128);
    }

    #[test]
    fn counters_are_bounded_and_count_spikes_without_retaining_samples() {
        let mut timings = Timings::default();
        for us in [25, 7_999, 8_000, 12_000] {
            timings.observe(Duration::from_micros(us));
        }
        let result = timings.snapshot();
        assert_eq!(result["count"], 4);
        assert_eq!(result["total_us"], 28_024);
        assert_eq!(result["max_us"], 12_000);
        assert_eq!(result["over_8ms"], 2);
    }
}
