//! The queue alert is part of the executable, including in the installed app.

use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;

fn load_alert() -> Option<Retained<NSSound>> {
    let data = NSData::with_bytes(include_bytes!("../../resources/sound/alert.mp3"));
    let sound = NSSound::initWithData(NSSound::alloc(), &data)?;
    sound.setVolume(0.5);
    Some(sound)
}

pub fn play_queue_alert() {
    // AppKit plays asynchronously. Keep the sound alive on the UI thread.
    thread_local! {
        static ALERT: Option<Retained<NSSound>> = load_alert();
    }
    ALERT.with(|sound| {
        if let Some(sound) = sound {
            sound.stop();
            sound.play();
        }
    });
}

#[cfg(test)]
#[path = "sound_tests.rs"]
mod tests;
