//! What goes wrong on the graphics card, heard instead of ending the
//! program.
//!
//! Left alone, wgpu ends the program at any mistake nobody asked about,
//! and tells nobody when the card is lost (a driver updated or reset, a
//! laptop changing cards, a remote session). [`Trouble::listen`] takes
//! both over for a device: the caller asks after each frame whether the
//! card was lost ([`Trouble::lost`]) and whether something was refused
//! ([`Trouble::take_refused`]), and says so in its own way.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// What has gone wrong on one device, filled in from wherever wgpu
/// notices it.
#[derive(Debug, Default)]
pub struct Trouble {
    /// The device listened to (none in tests of this alone).
    device: Option<wgpu::Device>,
    lost: AtomicBool,
    /// The first thing refused since it was last asked about: those after
    /// it mostly follow from it.
    refused: Mutex<Option<String>>,
}

impl Trouble {
    /// Listens to `device` from now on, in place of wgpu's standard
    /// answers. Call once a device.
    pub fn listen(device: &wgpu::Device) -> Arc<Self> {
        let trouble = Arc::new(Self {
            device: Some(device.clone()),
            ..Self::default()
        });
        let heard = Arc::clone(&trouble);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            heard.refuse(error.to_string());
        }));
        let heard = Arc::clone(&trouble);
        device.set_device_lost_callback(move |_, _| heard.lose());
        trouble
    }

    /// Whether the card was lost: nothing drawn on this device shows any
    /// more, and everything must be made again on a new one. Asks the
    /// device whether there is news, without waiting for it.
    pub fn lost(&self) -> bool {
        if let Some(device) = &self.device {
            let _ = device.poll(wgpu::PollType::Poll);
        }
        self.lost.load(Ordering::SeqCst)
    }

    /// The first thing the card refused since this was last asked, in
    /// wgpu's words, for a report. Nothing once the card is lost, as
    /// everything is refused then.
    pub fn take_refused(&self) -> Option<String> {
        let refused = self.words().take();
        refused.filter(|_| !self.lost())
    }

    fn lose(&self) {
        self.lost.store(true, Ordering::SeqCst);
    }

    fn refuse(&self, words: String) {
        self.words().get_or_insert(words);
    }

    fn words(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.refused.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_refusal_is_told_once_and_none_after_the_card_is_lost() {
        let trouble = Trouble::default();
        assert_eq!(trouble.take_refused(), None);
        trouble.refuse("first".into());
        trouble.refuse("second".into());
        assert_eq!(trouble.take_refused().as_deref(), Some("first"));
        assert_eq!(trouble.take_refused(), None);
        assert!(!trouble.lost());
        trouble.refuse("the last before it went".into());
        trouble.lose();
        assert!(trouble.lost());
        assert_eq!(trouble.take_refused(), None);
    }
}
