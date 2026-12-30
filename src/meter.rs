//! How hard the sound is hitting, 0 to 1. Reads Windows' volume meter; records nothing.

use std::time::{Duration, Instant};
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
    System::Com::{CLSCTX_ALL, CoCreateInstance},
};

#[derive(Default)]
pub struct Meter {
    meter: Option<IAudioMeterInformation>,
    opened: Option<Instant>,
    average: f64,
    level: f64,
}

impl Meter {
    /// Call once per frame.
    pub fn read(&mut self) -> f64 {
        // Reopened now and then, to follow a change of speakers.
        if self.opened.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            self.opened = Some(Instant::now());
            self.meter = unsafe {
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .and_then(|e| e.GetDefaultAudioEndpoint(eRender, eMultimedia))
                    .and_then(|d| d.Activate(CLSCTX_ALL, None))
                    .ok()
            };
        }
        let peak = self.meter.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.0);
        self.feed(peak as f64)
    }

    /// Judges a peak against the recent average, so quiet and loud songs both move.
    fn feed(&mut self, peak: f64) -> f64 {
        self.average += (peak - self.average) * 0.04;
        let hit = if self.average < 0.002 { 0.0 } else { ((peak / self.average - 0.75) * 0.9).clamp(0.0, 1.0) };
        self.level += (hit - self.level) * if hit > self.level { 0.55 } else { 0.14 };
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_still_and_beats_stand_out() {
        let mut m = Meter::default();
        assert_eq!((0..50).map(|_| m.feed(0.0)).fold(0.0, f64::max), 0.0);
        (0..200).for_each(|_| _ = m.feed(0.2));
        let calm = m.feed(0.2);
        assert!(m.feed(0.6) > calm + 0.2);
    }
}
