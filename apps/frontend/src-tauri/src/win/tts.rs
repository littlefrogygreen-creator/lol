//! Voice alerts via WinRT SpeechSynthesizer + MediaPlayer, on a dedicated thread.

use std::sync::mpsc::{channel, Sender};
use windows::core::HSTRING;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;

pub struct Speaker {
    tx: Sender<(String, f64)>,
}

fn pick_voice(synth: &SpeechSynthesizer) {
    let Ok(voices) = SpeechSynthesizer::AllVoices() else { return };
    let prefs = ["zh-TW", "zh-HK", "zh-CN"];
    for pref in prefs {
        for v in &voices {
            if v.Language().map(|l| l.to_string().eq_ignore_ascii_case(pref)).unwrap_or(false) {
                let _ = synth.SetVoice(&v);
                return;
            }
        }
    }
}

impl Speaker {
    pub fn new() -> Self {
        let (tx, rx) = channel::<(String, f64)>();
        std::thread::spawn(move || {
            super::ocr::init_thread();
            let Ok(synth) = SpeechSynthesizer::new() else { return };
            pick_voice(&synth);
            let player = MediaPlayer::new().ok();
            while let Ok((text, volume)) = rx.recv() {
                let Some(player) = &player else { continue };
                let speak = || -> windows::core::Result<()> {
                    let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text.as_str()))?.get()?;
                    let source = MediaSource::CreateFromStream(&stream, &stream.ContentType()?)?;
                    player.SetVolume(volume.clamp(0.0, 1.0))?;
                    player.SetSource(&source)?;
                    player.Play()?;
                    Ok(())
                };
                let _ = speak();
                // Let the clip play before a queued one replaces it.
                std::thread::sleep(std::time::Duration::from_millis(1800));
            }
        });
        Self { tx }
    }

    pub fn say(&self, text: &str, volume: f64) {
        let _ = self.tx.send((text.to_string(), volume));
    }
}
