//! UI-independent playback control math and state.

use std::time::Duration;

/// A seek request expressed relative to the current position or from the start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeekRequest {
    /// Move by a signed whole number of seconds.
    RelativeSeconds(i64),
    /// Seek to an absolute position.
    Absolute(Duration),
}

/// Calculate a seek destination, clamped before the final second of the item.
///
/// Unknown durations disable seeking. For media shorter than one second, the
/// only valid destination is zero.
pub fn seek_target(
    current: Duration,
    duration: Option<Duration>,
    request: SeekRequest,
) -> Option<Duration> {
    let duration = duration?;
    let upper_bound = duration.saturating_sub(Duration::from_secs(1));
    let target = match request {
        SeekRequest::RelativeSeconds(seconds) if seconds < 0 => {
            current.saturating_sub(Duration::from_secs(seconds.unsigned_abs()))
        }
        SeekRequest::RelativeSeconds(seconds) => {
            current.saturating_add(Duration::from_secs(seconds as u64))
        }
        SeekRequest::Absolute(position) => position,
    };

    Some(target.min(upper_bound))
}

/// Render a playback position or duration as `m:ss`, or `h:mm:ss` above one hour.
pub fn format_time(time: Duration) -> String {
    let total_seconds = time.as_secs();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Supported playback speed choices, in ascending order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum PlaybackSpeed {
    Half = 0,
    ThreeQuarters = 1,
    Normal = 2,
    FiveQuarters = 3,
    ThreeHalves = 4,
    Double = 5,
}

impl PlaybackSpeed {
    /// All supported speed choices in display order.
    pub const ALL: [Self; 6] = [
        Self::Half,
        Self::ThreeQuarters,
        Self::Normal,
        Self::FiveQuarters,
        Self::ThreeHalves,
        Self::Double,
    ];

    /// The playback rate multiplier.
    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Half => 0.5,
            Self::ThreeQuarters => 0.75,
            Self::Normal => 1.0,
            Self::FiveQuarters => 1.25,
            Self::ThreeHalves => 1.5,
            Self::Double => 2.0,
        }
    }

    /// Select an adjacent speed; values beyond either end stay at that end.
    pub fn step(self, direction: i32) -> Self {
        let index = i32::from(self as u8);
        let last = Self::ALL.len() as i32 - 1;
        let next = (index + direction.signum()).clamp(0, last) as usize;
        Self::ALL[next]
    }

    /// The ladder entry closest to a reported multiplier. A non-finite value falls back to
    /// normal speed, so a missing or broken mpv observation never selects an extreme rate.
    pub fn nearest(multiplier: f64) -> Self {
        if !multiplier.is_finite() {
            return Self::Normal;
        }
        Self::ALL
            .into_iter()
            .min_by(|a, b| {
                let da = (a.multiplier() - multiplier).abs();
                let db = (b.multiplier() - multiplier).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(Self::Normal)
    }
}

/// Step the playback rate one ladder notch from the currently reported multiplier. `direction`
/// is positive for faster and negative for slower; both ends clamp. `None` (no observation yet)
/// starts from normal speed.
pub fn step_speed(current: Option<f64>, direction: i32) -> PlaybackSpeed {
    let base = current.map_or(PlaybackSpeed::Normal, PlaybackSpeed::nearest);
    base.step(direction)
}

/// Playback rates reachable from the keyboard speed step, in ascending order.
///
/// This is the 0.25x player-hotkey ladder. It differs from [`PlaybackSpeed::ALL`]:
/// it starts at 0.75 instead of 0.5 and includes 1.75.
pub const SPEED_STEP_LADDER: [f64; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

/// Step the playback rate along [`SPEED_STEP_LADDER`].
///
/// `direction` is positive for faster, negative for slower and zero to stay on
/// the nearest rung. The result is always between 0.75 and 2.0. A missing or
/// non-finite observation starts from normal speed.
pub fn step_playback_rate(current: Option<f64>, direction: i32) -> f64 {
    let observed = current.filter(|value| value.is_finite()).unwrap_or(1.0);
    let mut nearest = 0;
    let mut best = f64::MAX;
    for (index, rung) in SPEED_STEP_LADDER.iter().enumerate() {
        let distance = (*rung - observed).abs();
        if distance < best {
            best = distance;
            nearest = index;
        }
    }
    let next = nearest
        .saturating_add_signed(direction.signum() as isize)
        .min(SPEED_STEP_LADDER.len() - 1);
    SPEED_STEP_LADDER.get(next).copied().unwrap_or(1.0)
}

/// Inactivity duration before playback controls hide.
pub const OSD_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(3);

/// Fake-clock-friendly on-screen-display visibility state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OsdVisibility {
    last_input: Option<Duration>,
    paused: bool,
}

impl OsdVisibility {
    /// Create a hidden OSD state.
    pub const fn new() -> Self {
        Self {
            last_input: None,
            paused: false,
        }
    }

    /// Record user input and restart the inactivity timer.
    pub fn on_input(&mut self, now: Duration) {
        self.last_input = Some(now);
    }

    /// Update whether playback is paused.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Whether controls should be visible at the supplied monotonic time.
    pub fn is_visible_at(self, now: Duration) -> bool {
        self.paused
            || self
                .last_input
                .is_some_and(|last_input| now.saturating_sub(last_input) < OSD_INACTIVITY_TIMEOUT)
    }

    /// Return when the playing OSD should next repaint to hide, if it is visible.
    pub fn time_until_hidden(self, now: Duration) -> Option<Duration> {
        if self.paused {
            return None;
        }

        self.last_input
            .map(|last_input| OSD_INACTIVITY_TIMEOUT.saturating_sub(now.saturating_sub(last_input)))
            .filter(|remaining| !remaining.is_zero())
    }
}

impl Default for OsdVisibility {
    fn default() -> Self {
        Self::new()
    }
}

/// Delay before a playing transport asks for the next repaint, so the elapsed-time label keeps
/// moving without a full frame rate. Paused playback needs no repaints.
pub const TRANSPORT_REPAINT_DELAY: Duration = Duration::from_millis(500);

/// When a transport bar showing live playback state should repaint next. An unknown pause state
/// is treated as playing; explicit pause stops the periodic repaints.
pub fn transport_repaint_after(paused: Option<bool>) -> Option<Duration> {
    (paused != Some(true)).then_some(TRANSPORT_REPAINT_DELAY)
}

#[cfg(test)]
mod tests {
    use super::{
        OsdVisibility, PlaybackSpeed, SPEED_STEP_LADDER, SeekRequest, format_time, seek_target,
        step_playback_rate, transport_repaint_after,
    };
    use std::time::Duration;

    #[test]
    fn relative_seek_clamps_at_zero_and_before_end() {
        let duration = Duration::from_secs(100);
        assert_eq!(
            seek_target(
                Duration::from_secs(5),
                Some(duration),
                SeekRequest::RelativeSeconds(-10)
            ),
            Some(Duration::ZERO)
        );
        assert_eq!(
            seek_target(
                Duration::from_secs(95),
                Some(duration),
                SeekRequest::RelativeSeconds(20)
            ),
            Some(Duration::from_secs(99))
        );
    }

    #[test]
    fn absolute_seek_clamps_at_both_ends() {
        let duration = Duration::from_secs(30);
        assert_eq!(
            seek_target(
                Duration::ZERO,
                Some(duration),
                SeekRequest::Absolute(Duration::MAX)
            ),
            Some(Duration::from_secs(29))
        );
        assert_eq!(
            seek_target(
                Duration::ZERO,
                Some(duration),
                SeekRequest::Absolute(Duration::ZERO)
            ),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn unknown_duration_disables_seeking_and_short_duration_clamps_to_zero() {
        assert_eq!(
            seek_target(
                Duration::from_secs(4),
                None,
                SeekRequest::RelativeSeconds(10)
            ),
            None
        );
        assert_eq!(
            seek_target(
                Duration::ZERO,
                Some(Duration::from_millis(500)),
                SeekRequest::Absolute(Duration::from_millis(250))
            ),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn speed_choices_and_steps_match_the_spec() {
        assert_eq!(
            PlaybackSpeed::ALL.map(PlaybackSpeed::multiplier),
            [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]
        );
        assert_eq!(PlaybackSpeed::Normal.step(-1), PlaybackSpeed::ThreeQuarters);
        assert_eq!(PlaybackSpeed::Normal.step(1), PlaybackSpeed::FiveQuarters);
        assert_eq!(PlaybackSpeed::Half.step(-1), PlaybackSpeed::Half);
        assert_eq!(PlaybackSpeed::Double.step(1), PlaybackSpeed::Double);
        assert_eq!(PlaybackSpeed::Normal.step(0), PlaybackSpeed::Normal);
    }

    #[test]
    fn nearest_speed_snaps_to_the_ladder_and_defaults_on_bad_input() {
        use super::step_speed;
        assert_eq!(PlaybackSpeed::nearest(1.0), PlaybackSpeed::Normal);
        assert_eq!(PlaybackSpeed::nearest(1.24), PlaybackSpeed::FiveQuarters);
        assert_eq!(PlaybackSpeed::nearest(1.26), PlaybackSpeed::FiveQuarters);
        assert_eq!(PlaybackSpeed::nearest(1.4), PlaybackSpeed::ThreeHalves);
        assert_eq!(PlaybackSpeed::nearest(0.1), PlaybackSpeed::Half);
        assert_eq!(PlaybackSpeed::nearest(9.0), PlaybackSpeed::Double);
        assert_eq!(PlaybackSpeed::nearest(f64::NAN), PlaybackSpeed::Normal);
        assert_eq!(PlaybackSpeed::nearest(f64::INFINITY), PlaybackSpeed::Normal);

        assert_eq!(step_speed(Some(1.0), 1), PlaybackSpeed::FiveQuarters);
        assert_eq!(step_speed(Some(1.0), -1), PlaybackSpeed::ThreeQuarters);
        assert_eq!(step_speed(None, 1), PlaybackSpeed::FiveQuarters);
        assert_eq!(step_speed(Some(2.0), 1), PlaybackSpeed::Double);
        assert_eq!(step_speed(Some(0.5), -1), PlaybackSpeed::Half);
    }

    #[test]
    fn speed_step_ladder_is_quarter_steps_from_075_to_2() {
        assert_eq!(SPEED_STEP_LADDER, [0.75, 1.0, 1.25, 1.5, 1.75, 2.0]);
    }

    #[test]
    fn speed_step_moves_one_rung_and_clamps_at_both_ends() {
        assert_eq!(step_playback_rate(Some(1.0), 1), 1.25);
        assert_eq!(step_playback_rate(Some(1.0), -1), 0.75);
        assert_eq!(step_playback_rate(Some(1.5), 1), 1.75);
        assert_eq!(step_playback_rate(Some(1.75), 1), 2.0);
        assert_eq!(step_playback_rate(Some(2.0), 1), 2.0);
        assert_eq!(step_playback_rate(Some(0.75), -1), 0.75);
        assert_eq!(step_playback_rate(Some(1.0), 0), 1.0);
    }

    #[test]
    fn speed_step_snaps_to_the_ladder_and_defaults_on_bad_input() {
        assert_eq!(step_playback_rate(Some(1.1), 1), 1.25);
        assert_eq!(step_playback_rate(Some(1.4), -1), 1.25);
        assert_eq!(step_playback_rate(Some(0.1), 1), 1.0);
        assert_eq!(step_playback_rate(None, 1), 1.25);
        assert_eq!(step_playback_rate(Some(f64::NAN), 1), 1.25);
        assert_eq!(step_playback_rate(Some(f64::INFINITY), -1), 0.75);
    }

    #[test]
    fn osd_hides_after_three_seconds_without_input() {
        let mut osd = OsdVisibility::new();
        osd.on_input(Duration::from_secs(10));
        assert!(osd.is_visible_at(Duration::from_millis(12_999)));
        assert!(!osd.is_visible_at(Duration::from_secs(13)));
    }

    #[test]
    fn osd_stays_visible_while_paused_and_uses_elapsed_time_after_resume() {
        let mut osd = OsdVisibility::new();
        osd.on_input(Duration::from_secs(1));
        osd.set_paused(true);
        assert!(osd.is_visible_at(Duration::from_secs(60)));
        osd.set_paused(false);
        assert!(!osd.is_visible_at(Duration::from_secs(60)));

        osd.on_input(Duration::from_secs(60));
        assert!(osd.is_visible_at(Duration::from_secs(62)));
        osd.set_paused(true);
        assert!(osd.is_visible_at(Duration::from_secs(600)));
    }

    #[test]
    fn osd_exposes_only_the_remaining_hide_delay_while_playing() {
        let mut osd = OsdVisibility::new();
        assert_eq!(osd.time_until_hidden(Duration::ZERO), None);
        osd.on_input(Duration::from_secs(10));
        assert_eq!(
            osd.time_until_hidden(Duration::from_millis(12_500)),
            Some(Duration::from_millis(500))
        );
        osd.set_paused(true);
        assert_eq!(osd.time_until_hidden(Duration::from_millis(12_500)), None);
        osd.set_paused(false);
        assert_eq!(osd.time_until_hidden(Duration::from_secs(13)), None);
    }

    #[test]
    fn format_time_pads_seconds_and_switches_to_hours_above_one_hour() {
        assert_eq!(format_time(Duration::ZERO), "0:00");
        assert_eq!(format_time(Duration::from_secs(9)), "0:09");
        assert_eq!(format_time(Duration::from_secs(65)), "1:05");
        assert_eq!(format_time(Duration::from_secs(3661)), "1:01:01");
    }

    #[test]
    fn transport_repaints_while_playing_and_stops_when_paused() {
        let delay = Some(Duration::from_millis(500));
        // Unknown pause state behaves like playing so the label never freezes.
        assert_eq!(transport_repaint_after(None), delay);
        assert_eq!(transport_repaint_after(Some(false)), delay);
        assert_eq!(transport_repaint_after(Some(true)), None);
    }
}
