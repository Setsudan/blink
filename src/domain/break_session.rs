//! Break finite-state machine.
//!
//! Idle scheduling uses wall-clock `Instant` so sleep and lock do not depend on
//! frame deltas. Overlay phases (`Prepare` through `FadeOut`) advance with `dt`.
//! A large `dt` advances only one overlay phase so a hitch cannot skip the hold.

use std::time::{Duration, Instant};

use crate::easing::smoothstep;
use crate::user_config::UserConfig;

/// Overlay lifecycle. Idle is the between-breaks state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakPhase {
    /// Waiting for the next break.
    Idle,
    /// Expand to fullscreen while staying fully transparent, so resize never flashbangs.
    Prepare,
    /// Overlay opacity rising toward hold.
    FadeIn,
    /// Break countdown.
    Hold,
    /// Overlay opacity falling back to idle.
    FadeOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakEvent {
    /// Break overlay is starting (Idle → Prepare).
    Started,
    /// Hold finished successfully (not a snooze).
    Completed,
}

/// Break policy: schedule, pause, snooze, DND, and overlay phases.
#[derive(Debug)]
pub struct BreakSession {
    config: UserConfig,
    next_break_at: Instant,
    /// Remaining idle delay while paused; applied again on resume.
    paused_remaining: Option<Duration>,
    /// Timed-pause deadline; auto-resumes in `advance` once reached.
    resume_at: Option<Instant>,
    snoozes_used: u32,
    /// Set when the user hits snooze; distinguishes snooze fade-out from a finished break.
    pending_snooze: bool,
    phase: BreakPhase,
    phase_t: f64,
}

impl BreakSession {
    /// Start idle and schedule the first break after `config.work_secs`.
    pub fn new(config: UserConfig) -> Self {
        let work = duration_secs(config.work_secs);
        Self {
            config,
            next_break_at: Instant::now() + work,
            paused_remaining: None,
            resume_at: None,
            snoozes_used: 0,
            pending_snooze: false,
            phase: BreakPhase::Idle,
            phase_t: 0.0,
        }
    }

    /// Current config, including values applied from settings.
    pub fn config(&self) -> &UserConfig {
        &self.config
    }

    /// Update only the sound flag. Used by the tray Sound checkbox.
    pub fn set_sound_enabled(&mut self, enabled: bool) {
        self.config.sound_enabled = enabled;
    }

    /// Replace config without resetting the current idle countdown.
    pub fn apply_config(&mut self, config: UserConfig) {
        self.config = config.sanitized();
    }

    /// Current overlay phase.
    pub fn phase(&self) -> BreakPhase {
        self.phase
    }

    /// Seconds elapsed in the current overlay phase.
    pub fn phase_t(&self) -> f64 {
        self.phase_t
    }

    /// True while the overlay is preparing, fading, or holding.
    pub fn is_active(&self) -> bool {
        self.phase != BreakPhase::Idle
    }

    /// True while the work timer is paused.
    pub fn is_paused(&self) -> bool {
        self.paused_remaining.is_some()
    }

    /// Snoozes still available in this work cycle.
    pub fn snoozes_remaining(&self) -> u32 {
        self.config.max_snoozes.saturating_sub(self.snoozes_used)
    }

    /// True when another snooze is allowed.
    pub fn can_snooze(&self) -> bool {
        self.snoozes_used < self.config.max_snoozes
    }

    /// Seconds until the next break. While paused this is the frozen remainder.
    pub fn secs_until_break(&self) -> f64 {
        if let Some(remaining) = self.paused_remaining {
            return remaining.as_secs_f64();
        }
        if self.phase != BreakPhase::Idle {
            return 0.0;
        }
        self.next_break_at
            .saturating_duration_since(Instant::now())
            .as_secs_f64()
    }

    /// Overlay opacity for the current phase, in 0..=HOLD_ALPHA.
    pub fn alpha(&self) -> f32 {
        match self.phase {
            BreakPhase::Idle | BreakPhase::Prepare => 0.0,
            BreakPhase::FadeIn => {
                let t = (self.phase_t / self.config.fade_in_secs) as f32;
                smoothstep(t)
            }
            // Stay slightly under opaque so Windows keeps the layered/transparent path alive.
            BreakPhase::Hold => crate::config::HOLD_ALPHA,
            BreakPhase::FadeOut => {
                let t = (self.phase_t / self.config.fade_out_secs) as f32;
                1.0 - smoothstep(t)
            }
        }
    }

    /// Seconds left in the hold. During Prepare/FadeIn this is the full break length.
    pub fn hold_remaining(&self) -> f64 {
        match self.phase {
            BreakPhase::Hold => (self.config.break_secs - self.phase_t).max(0.0),
            BreakPhase::Prepare | BreakPhase::FadeIn => self.config.break_secs,
            BreakPhase::FadeOut | BreakPhase::Idle => 0.0,
        }
    }

    /// Pause the work timer indefinitely.
    pub fn pause(&mut self) {
        self.pause_for(None);
    }

    /// Pause indefinitely (None) or until `duration` elapses.
    pub fn pause_for(&mut self, duration: Option<Duration>) {
        if self.paused_remaining.is_some() || self.phase != BreakPhase::Idle {
            return;
        }
        let now = Instant::now();
        self.paused_remaining = Some(self.next_break_at.saturating_duration_since(now));
        self.resume_at = duration.map(|d| now + d);
    }

    /// Seconds until a timed pause auto-resumes; None when indefinite or not paused.
    pub fn pause_remaining(&self) -> Option<f64> {
        let resume_at = self.resume_at?;
        if self.paused_remaining.is_none() {
            return None;
        }
        Some(
            resume_at
                .saturating_duration_since(Instant::now())
                .as_secs_f64(),
        )
    }

    /// Restore the remaining work interval captured at pause.
    pub fn resume(&mut self) {
        let Some(remaining) = self.paused_remaining.take() else {
            return;
        };
        self.resume_at = None;
        self.next_break_at = Instant::now() + remaining;
    }

    /// Start a break immediately from idle. Returns `Started` when it begins.
    pub fn start_break_now(&mut self) -> Option<BreakEvent> {
        if self.phase != BreakPhase::Idle {
            return None;
        }
        self.paused_remaining = None;
        self.resume_at = None;
        self.enter_prepare();
        Some(BreakEvent::Started)
    }

    /// Restart the work interval after AFK idle; no-op while paused or on break.
    pub fn reset_work_interval(&mut self) {
        if self.phase != BreakPhase::Idle || self.paused_remaining.is_some() {
            return;
        }
        self.next_break_at = Instant::now() + duration_secs(self.config.work_secs);
    }

    /// Skip the upcoming break: restarts the full work interval and resets snoozes.
    pub fn skip_next_break(&mut self) {
        if self.phase != BreakPhase::Idle || self.paused_remaining.is_some() {
            return;
        }
        self.snoozes_used = 0;
        self.next_break_at = Instant::now() + duration_secs(self.config.work_secs);
    }

    /// True when idle, not paused, not in DND, and the break is within `lead_secs`.
    pub fn warning_due(&self, lead_secs: f64) -> bool {
        self.phase == BreakPhase::Idle
            && self.paused_remaining.is_none()
            && !self.in_dnd_window()
            && self.secs_until_break() <= lead_secs
    }

    /// Wall-clock instant of the currently scheduled idle break.
    pub fn scheduled_break_at(&self) -> Instant {
        self.next_break_at
    }

    /// Escape: snooze when available, otherwise finish the break successfully via fade-out.
    pub fn dismiss_early(&mut self) {
        if !self.is_active() {
            return;
        }
        if self.can_snooze() {
            self.snooze();
        } else if self.phase != BreakPhase::FadeOut || self.pending_snooze {
            self.pending_snooze = false;
            self.phase = BreakPhase::FadeOut;
            self.phase_t = 0.0;
        }
    }

    /// Fade out early and schedule the next break after `snooze_secs`.
    pub fn snooze(&mut self) {
        if !self.can_snooze() || !self.is_active() {
            return;
        }
        self.snoozes_used += 1;
        self.pending_snooze = true;
        self.phase = BreakPhase::FadeOut;
        self.phase_t = 0.0;
    }

    /// Push the next idle break further out (quiet mode defer).
    pub fn defer_break(&mut self, by: Duration) {
        if self.phase != BreakPhase::Idle || self.paused_remaining.is_some() {
            return;
        }
        let now = Instant::now();
        if self.next_break_at <= now {
            self.next_break_at = now + by;
        } else {
            self.next_break_at += by;
        }
    }

    /// True when idle, not paused, not in DND hours, and the wall-clock break is due.
    pub fn break_is_due(&self) -> bool {
        self.phase == BreakPhase::Idle
            && self.paused_remaining.is_none()
            && !self.in_dnd_window()
            && Instant::now() >= self.next_break_at
    }

    /// True when the current local hour falls inside the do-not-disturb window.
    /// Handles overnight windows (e.g. 22:00–07:00) where start > end.
    pub fn in_dnd_window(&self) -> bool {
        if !self.config.dnd_enabled {
            return false;
        }
        let hour = local_hour();
        let start = self.config.dnd_start_hour;
        let end = self.config.dnd_end_hour;
        if start == end {
            return false;
        }
        if start < end {
            hour >= start && hour < end
        } else {
            hour >= start || hour < end
        }
    }

    /// Enter Prepare when `break_is_due`. The app calls this after quiet-mode checks.
    pub fn begin_due_break(&mut self) -> Option<BreakEvent> {
        if self.break_is_due() {
            self.enter_prepare();
            Some(BreakEvent::Started)
        } else {
            None
        }
    }

    fn enter_prepare(&mut self) {
        self.phase = BreakPhase::Prepare;
        self.phase_t = 0.0;
    }

    fn finish_break_success(&mut self) {
        self.phase = BreakPhase::Idle;
        self.phase_t = 0.0;
        self.snoozes_used = 0;
        self.pending_snooze = false;
        self.paused_remaining = None;
        self.resume_at = None;
        self.next_break_at = Instant::now() + duration_secs(self.config.work_secs);
    }

    fn finish_snooze(&mut self) {
        self.pending_snooze = false;
        self.phase = BreakPhase::Idle;
        self.phase_t = 0.0;
        self.paused_remaining = None;
        self.resume_at = None;
        self.next_break_at = Instant::now() + duration_secs(self.config.snooze_secs);
    }

    /// Advance overlay phases by `dt` seconds. Idle uses wall-clock, not `dt`.
    /// Returns `Completed` only after a successful hold, never after a snooze.
    pub fn advance(&mut self, dt: f64) -> Option<BreakEvent> {
        match self.phase {
            BreakPhase::Idle => {
                // Wall-clock idle; app calls begin_due_break after quiet checks.
                if let Some(resume_at) = self.resume_at
                    && Instant::now() >= resume_at
                {
                    self.resume();
                }
                None
            }
            BreakPhase::Prepare => {
                self.phase_t += dt;
                if self.phase_t >= crate::config::PREPARE_SECS {
                    self.phase = BreakPhase::FadeIn;
                    self.phase_t = 0.0;
                }
                None
            }
            BreakPhase::FadeIn => {
                self.phase_t += dt;
                if self.phase_t >= self.config.fade_in_secs {
                    self.phase = BreakPhase::Hold;
                    self.phase_t = 0.0;
                }
                None
            }
            BreakPhase::Hold => {
                self.phase_t += dt;
                if self.phase_t >= self.config.break_secs {
                    self.phase = BreakPhase::FadeOut;
                    self.phase_t = 0.0;
                }
                None
            }
            BreakPhase::FadeOut => {
                self.phase_t += dt;
                if self.phase_t >= self.config.fade_out_secs {
                    if self.pending_snooze {
                        self.finish_snooze();
                        None
                    } else {
                        self.finish_break_success();
                        Some(BreakEvent::Completed)
                    }
                } else {
                    None
                }
            }
        }
    }
}

fn duration_secs(secs: f64) -> Duration {
    Duration::from_secs_f64(secs.max(0.0))
}

/// Current local hour (0–23). Uses OS APIs; UTC fallback if unavailable.
fn local_hour() -> u8 {
    crate::platform::local_hour()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FADE_IN_SECS, FADE_OUT_SECS, HOLD_ALPHA, MAX_SNOOZES, PREPARE_SECS};

    fn session() -> BreakSession {
        BreakSession::new(UserConfig::default())
    }

    #[test]
    fn idle_break_due_after_interval() {
        let mut s = session();
        assert_eq!(s.phase(), BreakPhase::Idle);
        assert!(!s.break_is_due());

        s.next_break_at = Instant::now() - Duration::from_millis(1);
        assert!(s.break_is_due());
        s.begin_due_break();
        assert_eq!(s.phase(), BreakPhase::Prepare);
    }

    #[test]
    fn prepare_fade_in_hold_chain() {
        let mut s = session();
        s.phase = BreakPhase::Prepare;
        s.phase_t = 0.0;

        s.advance(PREPARE_SECS);
        assert_eq!(s.phase(), BreakPhase::FadeIn);

        s.advance(FADE_IN_SECS);
        assert_eq!(s.phase(), BreakPhase::Hold);

        s.advance(s.config.break_secs);
        assert_eq!(s.phase(), BreakPhase::FadeOut);
        assert_eq!(s.phase_t(), 0.0);
    }

    #[test]
    fn hold_enters_fade_out_after_break_secs() {
        let mut s = session();
        s.phase = BreakPhase::Hold;
        s.phase_t = 0.0;

        s.advance(s.config.break_secs);
        assert_eq!(s.phase(), BreakPhase::FadeOut);
        assert_eq!(s.phase_t(), 0.0);
    }

    #[test]
    fn large_dt_only_advances_one_phase() {
        let mut s = session();
        s.phase = BreakPhase::Prepare;
        s.phase_t = 0.0;
        s.advance(1000.0);
        assert_eq!(s.phase(), BreakPhase::FadeIn);
        assert_eq!(s.phase_t(), 0.0);
    }

    #[test]
    fn snooze_caps_at_max() {
        let mut s = session();
        s.phase = BreakPhase::Hold;

        for _ in 0..MAX_SNOOZES {
            assert!(s.can_snooze());
            s.snooze();
            assert_eq!(s.phase(), BreakPhase::FadeOut);
            s.phase = BreakPhase::Hold;
            s.phase_t = 0.0;
        }

        assert!(!s.can_snooze());
        assert_eq!(s.snoozes_remaining(), 0);
        s.snooze();
        assert_eq!(s.phase(), BreakPhase::Hold);
    }

    #[test]
    fn snooze_sets_pending_and_shorter_idle() {
        let mut s = session();
        s.phase = BreakPhase::Hold;
        s.snooze();
        assert!(s.pending_snooze);
        assert_eq!(s.phase(), BreakPhase::FadeOut);

        s.phase_t = s.config.fade_out_secs;
        s.advance(0.01);

        assert_eq!(s.phase(), BreakPhase::Idle);
        assert!(!s.pending_snooze);
        let until = s.secs_until_break();
        assert!(until <= s.config.snooze_secs + 0.05);
        assert!(until >= s.config.snooze_secs - 1.0);
    }

    #[test]
    fn successful_finish_resets_snoozes_and_work_interval() {
        let mut s = session();
        s.phase = BreakPhase::FadeOut;
        s.phase_t = FADE_OUT_SECS;
        s.snoozes_used = 2;
        s.pending_snooze = false;

        s.advance(0.01);

        assert_eq!(s.phase(), BreakPhase::Idle);
        assert_eq!(s.snoozes_used, 0);
        let until = s.secs_until_break();
        assert!(until <= s.config.work_secs + 0.05);
        assert!(until >= s.config.work_secs - 1.0);
    }

    #[test]
    fn alpha_and_hold_remaining_edges() {
        let mut s = session();
        assert_eq!(s.alpha(), 0.0);
        assert_eq!(s.hold_remaining(), 0.0);

        s.phase = BreakPhase::FadeIn;
        s.phase_t = 0.0;
        assert_eq!(s.alpha(), 0.0);
        assert_eq!(s.hold_remaining(), s.config.break_secs);

        s.phase_t = s.config.fade_in_secs;
        assert!((s.alpha() - 1.0).abs() < 0.001);

        s.phase = BreakPhase::Hold;
        s.phase_t = 0.0;
        assert_eq!(s.alpha(), HOLD_ALPHA);
        assert_eq!(s.hold_remaining(), s.config.break_secs);

        s.phase = BreakPhase::FadeOut;
        s.phase_t = 0.0;
        assert!((s.alpha() - 1.0).abs() < 0.001);
        assert_eq!(s.hold_remaining(), 0.0);
    }

    #[test]
    fn pause_blocks_break_due() {
        let mut s = session();
        s.next_break_at = Instant::now() - Duration::from_secs(1);
        assert!(s.break_is_due());

        // Rewind so pause captures a positive remaining, then expire.
        s.next_break_at = Instant::now() + Duration::from_secs(60);
        s.pause();
        assert!(s.is_paused());
        s.next_break_at = Instant::now() - Duration::from_secs(1);
        assert!(!s.break_is_due());

        s.resume();
        assert!(!s.is_paused());
        // Resume restores the paused remaining (~60s), not the expired clock.
        assert!(!s.break_is_due());
        assert!(s.secs_until_break() > 50.0);
    }

    #[test]
    fn pause_for_auto_resumes_after_deadline() {
        let mut s = session();
        s.pause_for(Some(Duration::from_secs(60)));
        assert!(s.is_paused());
        let paused_remaining = s.secs_until_break();

        // Push the deadline into the past; advance should auto-resume.
        s.resume_at = Some(Instant::now() - Duration::from_millis(1));
        s.advance(0.0);

        assert!(!s.is_paused());
        assert_eq!(s.resume_at, None);
        let until = s.secs_until_break();
        assert!(until <= paused_remaining + 0.05);
        assert!(until >= paused_remaining - 1.0);
    }

    #[test]
    fn pause_for_none_never_auto_resumes() {
        let mut s = session();
        s.pause_for(None);
        assert!(s.is_paused());
        assert_eq!(s.resume_at, None);
        s.advance(0.0);
        assert!(s.is_paused());
    }

    #[test]
    fn pause_remaining_reports_deadline() {
        let mut s = session();
        assert_eq!(s.pause_remaining(), None);

        s.pause_for(Some(Duration::from_secs(90)));
        let remaining = s.pause_remaining().unwrap();
        assert!(remaining <= 90.0);
        assert!(remaining >= 89.0);

        s.resume();
        assert_eq!(s.pause_remaining(), None);

        let mut s = session();
        s.pause();
        assert_eq!(s.pause_remaining(), None);
    }

    #[test]
    fn skip_next_break_resets_clock_and_snoozes() {
        let mut s = session();
        s.snoozes_used = 2;
        s.next_break_at = Instant::now() + Duration::from_secs(5);
        s.skip_next_break();
        assert_eq!(s.snoozes_used, 0);
        let until = s.secs_until_break();
        assert!(until <= s.config.work_secs + 0.05);
        assert!(until >= s.config.work_secs - 1.0);
    }

    #[test]
    fn skip_next_break_noop_when_paused_or_active() {
        let mut s = session();
        s.next_break_at = Instant::now() + Duration::from_secs(5);
        s.pause();
        s.skip_next_break();
        assert!(s.secs_until_break() < 10.0);

        let mut s = session();
        s.start_break_now();
        s.skip_next_break();
        assert_eq!(s.phase(), BreakPhase::Prepare);
    }

    #[test]
    fn warning_due_only_within_lead() {
        let mut s = session();
        s.next_break_at = Instant::now() + Duration::from_secs(30);
        assert!(!s.warning_due(20.0));
        assert!(s.warning_due(31.0));

        s.pause();
        assert!(!s.warning_due(60.0));
    }

    #[test]
    fn break_now_from_idle() {
        let mut s = session();
        s.start_break_now();
        assert_eq!(s.phase(), BreakPhase::Prepare);
    }

    #[test]
    fn dismiss_early_snoozes_when_available() {
        let mut s = session();
        s.phase = BreakPhase::Hold;
        s.dismiss_early();
        assert_eq!(s.phase(), BreakPhase::FadeOut);
        assert!(s.pending_snooze);
        assert_eq!(s.snoozes_used, 1);
    }

    #[test]
    fn dismiss_early_finishes_when_no_snoozes() {
        let mut s = session();
        s.phase = BreakPhase::Hold;
        s.snoozes_used = MAX_SNOOZES;
        s.dismiss_early();
        assert_eq!(s.phase(), BreakPhase::FadeOut);
        assert!(!s.pending_snooze);
    }

    #[test]
    fn defer_break_pushes_due_time() {
        let mut s = session();
        s.next_break_at = Instant::now() - Duration::from_millis(1);
        assert!(s.break_is_due());
        s.defer_break(Duration::from_secs(30));
        assert!(!s.break_is_due());
        assert!(s.secs_until_break() > 20.0);
    }

    #[test]
    fn reset_work_interval_restarts_idle_clock() {
        let mut s = session();
        s.next_break_at = Instant::now() + Duration::from_secs(5);
        assert!(s.secs_until_break() < 10.0);

        s.reset_work_interval();
        let until = s.secs_until_break();
        assert!(until <= s.config.work_secs + 0.05);
        assert!(until >= s.config.work_secs - 1.0);
    }

    #[test]
    fn reset_work_interval_noop_when_paused_or_active() {
        let mut s = session();
        s.next_break_at = Instant::now() + Duration::from_secs(5);
        s.pause();
        s.reset_work_interval();
        assert!(s.secs_until_break() < 10.0);

        s.resume();
        s.start_break_now();
        let before = s.secs_until_break();
        s.reset_work_interval();
        assert_eq!(s.phase(), BreakPhase::Prepare);
        assert_eq!(s.secs_until_break(), before);
    }

    #[test]
    fn start_and_due_emit_started_event() {
        let mut s = session();
        assert_eq!(s.start_break_now(), Some(BreakEvent::Started));

        let mut s = session();
        s.next_break_at = Instant::now() - Duration::from_millis(1);
        assert_eq!(s.begin_due_break(), Some(BreakEvent::Started));
    }

    #[test]
    fn advance_emits_completed_not_on_snooze() {
        let mut s = session();
        s.phase = BreakPhase::FadeOut;
        s.phase_t = FADE_OUT_SECS;
        s.pending_snooze = false;
        assert_eq!(s.advance(0.01), Some(BreakEvent::Completed));

        let mut s = session();
        s.phase = BreakPhase::FadeOut;
        s.phase_t = FADE_OUT_SECS;
        s.pending_snooze = true;
        s.snoozes_used = 1;
        assert_eq!(s.advance(0.01), None);
        assert_eq!(s.phase(), BreakPhase::Idle);
    }

    #[test]
    fn dnd_disabled_never_blocks() {
        let mut s = session();
        s.config.dnd_enabled = false;
        s.config.dnd_start_hour = 0;
        s.config.dnd_end_hour = 23;
        assert!(!s.in_dnd_window());
    }

    #[test]
    fn dnd_same_hour_never_blocks() {
        let mut s = session();
        s.config.dnd_enabled = true;
        s.config.dnd_start_hour = 12;
        s.config.dnd_end_hour = 12;
        assert!(!s.in_dnd_window());
    }

    #[test]
    fn dnd_window_logic_daytime() {
        // Window 9–17 (same-day, start < end)
        let mut s = session();
        s.config.dnd_enabled = true;
        s.config.dnd_start_hour = 9;
        s.config.dnd_end_hour = 17;
        let hour = crate::platform::local_hour();
        let expected = hour >= 9 && hour < 17;
        assert_eq!(s.in_dnd_window(), expected);
    }

    #[test]
    fn dnd_window_logic_overnight() {
        // Window 22–7 (overnight, start > end)
        let mut s = session();
        s.config.dnd_enabled = true;
        s.config.dnd_start_hour = 22;
        s.config.dnd_end_hour = 7;
        let hour = crate::platform::local_hour();
        let expected = hour >= 22 || hour < 7;
        assert_eq!(s.in_dnd_window(), expected);
    }

    #[test]
    fn break_is_due_blocked_during_dnd() {
        let mut s = session();
        s.config.dnd_enabled = true;
        // Set DND to cover all 24 hours except one, pick the hour NOT in DND
        let hour = crate::platform::local_hour();
        // start=0, end=23 blocks hours 0..22; hour 23 is free
        if hour != 23 {
            s.config.dnd_start_hour = 0;
            s.config.dnd_end_hour = 23;
            s.next_break_at = Instant::now() - Duration::from_millis(1);
            assert!(
                !s.break_is_due(),
                "should be blocked during DND at hour {hour}"
            );
        }
    }

    #[test]
    fn warning_due_blocked_during_dnd() {
        let mut s = session();
        s.config.dnd_enabled = true;
        let hour = crate::platform::local_hour();
        if hour != 23 {
            s.config.dnd_start_hour = 0;
            s.config.dnd_end_hour = 23;
            s.next_break_at = Instant::now() + Duration::from_secs(5);
            assert!(
                !s.warning_due(60.0),
                "warning should be blocked during DND at hour {hour}"
            );
        }
    }
}
