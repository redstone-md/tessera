// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Speech: the recognizer of Windows writes down what is said, and its
//! voices read a text out.
//!
//! Free speech is recognized by a service of Microsoft, which the user
//! allows in the settings of Windows ("Online speech recognition").
//!
//! Listening and speaking wait, so neither belongs on the thread that
//! draws; both can be ended from any thread.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Globalization::Language;
use windows::Media::SpeechRecognition::{
    SpeechRecognitionHypothesisGeneratedEventArgs as Hypothesis,
    SpeechRecognitionResultStatus as Status, SpeechRecognitionScenario,
    SpeechRecognitionTopicConstraint, SpeechRecognizer,
};
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
use windows::core::{Error, HRESULT, HSTRING, PCWSTR, Ref, Result as WindowsResult};

/// How long the recognizer waits for the first word, and how long a
/// silence ends what is said.
const FIRST_WORD: TimeSpan = seconds(7);
const SILENCE: TimeSpan = TimeSpan {
    Duration: 12_000_000,
};

/// What Windows answers where online speech recognition is switched off.
const NOT_ALLOWED: HRESULT = HRESULT(0x8004_5509_u32.cast_signed());
/// And where programs may not use the microphone.
const ACCESS_DENIED: HRESULT = HRESULT(0x8007_0005_u32.cast_signed());

const fn seconds(count: i64) -> TimeSpan {
    TimeSpan {
        Duration: count * 10_000_000,
    }
}

/// Why nothing was written down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unheard {
    /// Nobody spoke, or it was ended.
    Silence,
    /// Online speech recognition is switched off.
    NotAllowed,
    /// The microphone is missing, or may not be used.
    Microphone,
    /// Windows has no recognizer for the language.
    Language,
    Other(String),
}

impl From<Error> for Unheard {
    fn from(error: Error) -> Self {
        match error.code() {
            NOT_ALLOWED => Self::NotAllowed,
            ACCESS_DENIED => Self::Microphone,
            _ => Self::Other(error.to_string()),
        }
    }
}

/// Writes down what is said, once.
pub struct Dictation(SpeechRecognizer);

impl Dictation {
    /// A recognizer of `language`, a code such as `en` or `de-AT`. Where
    /// Windows has none for it, that of its own speech language is not
    /// taken in its place: it would write down other words.
    pub fn of(language: &str) -> Result<Self, Unheard> {
        let wanted = language.to_lowercase();
        let own = SpeechRecognizer::SystemSpeechLanguage().into_iter();
        let others = SpeechRecognizer::SupportedTopicLanguages()?;
        let tag = own
            .chain(&others)
            .filter_map(|known| known.LanguageTag().ok())
            .find(|tag| is_of(&tag.to_string(), &wanted))
            .ok_or(Unheard::Language)?;
        let recognizer = SpeechRecognizer::Create(&Language::CreateLanguage(&tag)?)?;
        let timeouts = recognizer.Timeouts()?;
        timeouts.SetInitialSilenceTimeout(FIRST_WORD)?;
        timeouts.SetEndSilenceTimeout(SILENCE)?;
        let free = SpeechRecognitionTopicConstraint::Create(
            SpeechRecognitionScenario::Dictation,
            &HSTRING::from("assistant"),
        )?;
        recognizer.Constraints()?.Append(&free)?;
        Ok(Self(recognizer))
    }

    /// What is said from now on until a silence. `heard` is told what it
    /// seems to be meanwhile, on a thread of Windows.
    pub fn listen(&self, heard: impl Fn(String) + Send + 'static) -> Result<String, Unheard> {
        let token = self.0.HypothesisGenerated(&TypedEventHandler::new(
            move |_, event: Ref<'_, Hypothesis>| {
                let event = event.ok()?;
                heard(event.Hypothesis()?.Text()?.to_string());
                Ok(())
            },
        ))?;
        let result = self.recognize();
        // A recognizer that is dropped tells nobody anything either.
        let _ = self.0.RemoveHypothesisGenerated(token);
        result
    }

    fn recognize(&self) -> Result<String, Unheard> {
        let ready = self.0.CompileConstraintsAsync()?.get()?.Status()?;
        if ready != Status::Success {
            return Err(Unheard::Other(format!(
                "the recognizer is not ready: {ready:?}"
            )));
        }
        let result = self.0.RecognizeAsync()?.get()?;
        match result.Status()? {
            Status::Success => {
                let text = result.Text()?.to_string().trim().to_owned();
                (!text.is_empty()).then_some(text).ok_or(Unheard::Silence)
            }
            Status::UserCanceled | Status::TimeoutExceeded => Err(Unheard::Silence),
            Status::MicrophoneUnavailable => Err(Unheard::Microphone),
            status => Err(Unheard::Other(format!(
                "nothing was recognized: {status:?}"
            ))),
        }
    }

    /// Ends listening; what was said until now is written down.
    pub fn end(&self) {
        // One that does not listen has nothing to end.
        let _ = self.0.StopRecognitionAsync();
    }
}

/// Whether the tag of a language, as `en-US`, is of the one called `code`.
fn is_of(tag: &str, code: &str) -> bool {
    let tag = tag.to_lowercase();
    tag == code || tag.split('-').next() == Some(code)
}

/// Ends what is read out, which one thread at a time waits for.
static HUSHED: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
static SPEAKING: Mutex<()> = Mutex::new(());

/// Reads `text` out with a voice of `language`, or with the chosen voice
/// of Windows where that language has none, and waits for its end.
pub fn speak(text: &str, language: &str) -> WindowsResult<()> {
    let wave = spoken(text, language)?;
    let _alone = SPEAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let (hushed, ended) = &HUSHED;
    let mut quiet = hushed.lock().unwrap_or_else(PoisonError::into_inner);
    *quiet = false;
    // SAFETY: the wave is a whole file, and it outlives its sound, which is
    // ended below before the wave is let go of.
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(wave.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    drop(ended.wait_timeout_while(quiet, length(&wave), |quiet| !*quiet));
    // SAFETY: without a sound the call ends the one of this process.
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_SYNC);
    }
    Ok(())
}

/// Ends what is read out.
pub fn hush() {
    let (hushed, ended) = &HUSHED;
    *hushed.lock().unwrap_or_else(PoisonError::into_inner) = true;
    ended.notify_all();
}

/// `text` as a wave file.
fn spoken(text: &str, language: &str) -> WindowsResult<Vec<u8>> {
    let synthesizer = SpeechSynthesizer::new()?;
    let voice = { SpeechSynthesizer::AllVoices()?.into_iter() }.find(|voice| {
        { voice.Language() }.is_ok_and(|tag| is_of(&tag.to_string(), &language.to_lowercase()))
    });
    if let Some(voice) = voice {
        synthesizer.SetVoice(&voice)?;
    }
    let stream = synthesizer
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
        .get()?;
    let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let mut wave = vec![0; reader.LoadAsync(size)?.get()? as usize];
    reader.ReadBytes(&mut wave)?;
    Ok(wave)
}

/// How long the sound of a wave file lasts: its bytes over those of a
/// second, which its header has at byte 28.
fn length(wave: &[u8]) -> Duration {
    let rate = { wave.get(28..32) }.and_then(|bytes| bytes.try_into().ok());
    match rate.map_or(0, u32::from_le_bytes) {
        0 => Duration::ZERO,
        rate => Duration::from_secs_f64(wave.len() as f64 / f64::from(rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_found_by_its_code_with_or_without_a_region() {
        assert!(is_of("ru-RU", "ru") && is_of("de-AT", "de-at"));
        assert!(!is_of("en-US", "e") && !is_of("en-US", "en-gb"));
    }
}
