use crate::agent::{self, Cancel};
use crate::audio::{self, Recording};
use crate::character;
use crate::memory::Memory;
use crate::paths::Paths;
use crate::settings::Settings;
use crate::speech::Session;
use crate::stt::Stt;
use serde::Serialize;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

static UTTERANCE: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

#[derive(Clone, Serialize)]
pub struct BuddyView {
    pub phase: Phase,
    pub caption: String,
    pub seq: u64,
}

pub struct VoiceControl {
    pub phase: Phase,
    pub caption: String,
    pub cancel: Cancel,
    pub listen: Option<Recording>,
    pub agent_pid: Option<u32>,
    pub tts_pid: Option<u32>,
    pub starting: bool,
    pub transcribing: bool,
    pub seq: u64,
}

impl Default for VoiceControl {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            caption: String::new(),
            cancel: Cancel::new(),
            listen: None,
            agent_pid: None,
            tts_pid: None,
            starting: false,
            transcribing: false,
            seq: 0,
        }
    }
}

impl VoiceControl {
    fn set(&mut self, phase: Phase, caption: &str) {
        self.phase = phase;
        self.caption = caption.to_string();
        self.seq = self.seq.wrapping_add(1);
    }

    fn is_current(&self, cancel: &Cancel) -> bool {
        self.cancel.same_as(cancel) && !cancel.is_cancelled()
    }
}

pub struct Shared {
    pub paths: Paths,
    pub settings: Mutex<Settings>,
    pub memory: Mutex<Memory>,
    pub session: Mutex<Session>,
    pub voice: Mutex<VoiceControl>,
    pub stt: Mutex<Stt>,
    pub model: Mutex<Option<String>>,
}

enum Next {
    Start,
    Finish(Recording, Cancel),
    Note,
}

pub fn toggle(app: &AppHandle, shared: &Arc<Shared>) {
    let (next, stopped) = {
        let mut voice = shared.voice.lock().expect("voice");
        decide(&mut voice, || agent::locate().is_some())
    };
    drop(stopped);
    emit_current(app, shared);
    match next {
        Next::Start => open_microphone(app, shared),
        Next::Finish(recording, cancel) => finish_turn(app, shared, recording, cancel),
        Next::Note => {}
    }
}

const PREPARING: &str = "マイクを準備しています";
const MISSING_CLI: &str = "Cursor CLI (agent) が見つかりません。インストールしてログインしてください";

fn decide(voice: &mut VoiceControl, has_agent: impl FnOnce() -> bool) -> (Next, Option<Recording>) {
    if voice.starting {
        if voice.phase == Phase::Idle {
            voice.set(Phase::Thinking, PREPARING);
        } else {
            voice.set(Phase::Idle, "");
        }
        return (Next::Note, None);
    }
    if voice.phase == Phase::Listening {
        return match voice.listen.take() {
            Some(recording) => {
                voice.set(Phase::Thinking, "音声認識の準備をしています");
                (Next::Finish(recording, voice.cancel.clone()), None)
            }
            None => {
                voice.set(Phase::Idle, "録音がありません");
                (Next::Note, None)
            }
        };
    }
    let stopped = stop_processes(voice);
    if !has_agent() {
        voice.set(Phase::Idle, MISSING_CLI);
        return (Next::Note, stopped);
    }
    voice.starting = true;
    voice.set(Phase::Thinking, PREPARING);
    (Next::Start, stopped)
}

fn open_microphone(app: &AppHandle, shared: &Arc<Shared>) {
    let opened = audio::start();
    let mut voice = shared.voice.lock().expect("voice");
    voice.starting = false;
    if voice.phase != Phase::Thinking {
        drop(voice);
        return;
    }
    match opened {
        Ok((recording, failed)) => {
            voice.cancel = Cancel::new();
            voice.set(Phase::Listening, "");
            voice.listen = Some(recording);
            watch_recording(app, shared, voice.cancel.clone(), failed);
        }
        Err(err) => voice.set(Phase::Idle, &err),
    }
    drop(voice);
    emit_current(app, shared);
}

fn finish_turn(app: &AppHandle, shared: &Shared, recording: Recording, cancel: Cancel) {
    let recorded = match recording.stop() {
        Ok(recorded) => recorded,
        Err(err) => {
            show(app, shared, &cancel, Phase::Idle, &err);
            return;
        }
    };
    if cancel.is_cancelled() {
        return;
    }
    if recorded.sample_rate == 0
        || recorded.samples.len() < recorded.sample_rate as usize / 3
        || audio::is_silent(&recorded.samples, recorded.sample_rate)
    {
        show(app, shared, &cancel, Phase::Idle, "聞こえませんでした");
        return;
    }
    let wav_name = format!("utt-{}.wav", UTTERANCE.fetch_add(1, Ordering::Relaxed));
    let wav = shared.paths.temp.join(wav_name);
    let samples = audio::resample(&recorded.samples, recorded.sample_rate, 16_000);
    if let Err(err) = audio::write_wav(&wav, &samples, 16_000) {
        show(app, shared, &cancel, Phase::Idle, &err);
        return;
    }
    let transcript = transcribe(shared, &cancel, &wav);
    let _ = fs::remove_file(&wav);
    if cancel.is_cancelled() {
        return;
    }
    let transcript = match transcript {
        Ok(text) => text,
        Err(err) => {
            show(app, shared, &cancel, Phase::Idle, &err);
            return;
        }
    };
    if transcript.is_empty() {
        show(app, shared, &cancel, Phase::Idle, "聞き取れませんでした");
        return;
    }
    if !show(app, shared, &cancel, Phase::Thinking, &transcript) {
        return;
    }
    if cancel.is_cancelled() {
        return;
    }
    if let Some(fact) = crate::speech::explicit_fact(&transcript) {
        let mut memory = shared.memory.lock().expect("memory");
        if let Err(err) = memory.add(fact, &shared.paths.memory) {
            show(app, shared, &cancel, Phase::Idle, &err);
            return;
        }
    }
    let settings = shared.settings.lock().expect("settings").clone();
    let facts = shared.memory.lock().expect("memory").facts.clone();
    let turns = shared.session.lock().expect("session").turns().to_vec();
    let prompt = crate::speech::build_prompt(
        &settings.first_person,
        &settings.address,
        &facts,
        &turns,
        &transcript,
    );
    let Some(program) = agent::locate() else {
        show(app, shared, &cancel, Phase::Idle, MISSING_CLI);
        return;
    };
    let model = match cached_model(shared, &program, &cancel) {
        Ok(model) => model,
        Err(err) => {
            show(app, shared, &cancel, Phase::Idle, &err);
            return;
        }
    };
    if !show(app, shared, &cancel, Phase::Speaking, &transcript) {
        return;
    }
    let session = match crate::sessions::Pending::begin(&shared.paths, &program) {
        Ok(session) => session,
        Err(err) => {
            show(app, shared, &cancel, Phase::Idle, &err);
            return;
        }
    };
    let spoken = agent::converse(
        &program,
        &model,
        &shared.paths.sandbox,
        &prompt,
        session.id(),
        &shared.paths.tts_script,
        settings.volume,
        &shared.paths.cancel_flag,
        &cancel,
        &mut |is_agent, pid| store_pid(shared, &cancel, is_agent, pid),
    );
    clear_pids(shared, &cancel);
    let warning = session.finish(spoken.is_ok() && !cancel.is_cancelled());
    if cancel.is_cancelled() {
        return;
    }
    match spoken {
        Ok(text) => {
            shared.session.lock().expect("session").push_exchange(&transcript, &text);
            let _ = show(app, shared, &cancel, Phase::Idle, warning);
        }
        Err(err) => {
            let _ = show(app, shared, &cancel, Phase::Idle, &err);
        }
    }
}

fn transcribe(shared: &Shared, cancel: &Cancel, wav: &std::path::Path) -> Result<String, String> {
    if !set_transcribing(shared, cancel, true) {
        return Err("止めました".into());
    }
    let result = shared.stt.lock().expect("stt").transcribe(&shared.paths, wav, cancel);
    set_transcribing(shared, cancel, false);
    result
}

fn set_transcribing(shared: &Shared, cancel: &Cancel, active: bool) -> bool {
    let mut voice = shared.voice.lock().expect("voice");
    if !voice.is_current(cancel) {
        return false;
    }
    voice.transcribing = active;
    true
}

fn cached_model(shared: &Shared, program: &std::path::Path, cancel: &Cancel) -> Result<String, String> {
    let mut slot = shared.model.lock().expect("model");
    if let Some(model) = slot.clone() {
        return Ok(model);
    }
    let model = agent::resolve_model(program, cancel, &mut |pid| {
        store_pid(shared, cancel, true, pid);
    });
    clear_pids(shared, cancel);
    let model = model?;
    *slot = Some(model.clone());
    Ok(model)
}

pub fn shutdown(shared: &Shared) {
    let stopped = stop_processes(&mut shared.voice.lock().expect("voice"));
    crate::stt::kill_running();
    drop(stopped);
}

fn store_pid(shared: &Shared, cancel: &Cancel, is_agent: bool, pid: u32) {
    let mut voice = shared.voice.lock().expect("voice");
    if !voice.is_current(cancel) {
        agent::kill_pid(pid);
        return;
    }
    if is_agent {
        voice.agent_pid = Some(pid);
    } else {
        voice.tts_pid = Some(pid);
    }
}

fn clear_pids(shared: &Shared, cancel: &Cancel) {
    let mut voice = shared.voice.lock().expect("voice");
    if voice.cancel.same_as(cancel) {
        voice.agent_pid = None;
        voice.tts_pid = None;
    }
}

fn watch_recording(app: &AppHandle, shared: &Arc<Shared>, cancel: Cancel, failed: std::sync::mpsc::Receiver<String>) {
    let app = app.clone();
    let shared = Arc::clone(shared);
    thread::spawn(move || {
        let Ok(err) = failed.recv() else {
            return;
        };
        let mut voice = shared.voice.lock().expect("voice");
        if voice.phase != Phase::Listening || !voice.cancel.same_as(&cancel) {
            return;
        }
        let recording = voice.listen.take();
        voice.set(Phase::Idle, &err);
        let seq = voice.seq;
        drop(voice);
        drop(recording);
        emit(&app, Phase::Idle, &err, seq);
    });
}

fn stop_processes(voice: &mut VoiceControl) -> Option<Recording> {
    voice.cancel.cancel();
    if let Some(pid) = voice.agent_pid.take() {
        agent::kill_pid(pid);
    }
    if let Some(pid) = voice.tts_pid.take() {
        agent::kill_pid(pid);
    }
    if std::mem::take(&mut voice.transcribing) {
        crate::stt::kill_running();
    }
    voice.listen.take()
}

fn show(app: &AppHandle, shared: &Shared, cancel: &Cancel, phase: Phase, caption: &str) -> bool {
    let mut voice = shared.voice.lock().expect("voice");
    if !voice.is_current(cancel) {
        return false;
    }
    voice.set(phase, caption);
    let seq = voice.seq;
    drop(voice);
    emit(app, phase, caption, seq);
    true
}

fn emit_current(app: &AppHandle, shared: &Shared) {
    let voice = shared.voice.lock().expect("voice");
    emit(app, voice.phase, &voice.caption, voice.seq);
}

pub fn emit(app: &AppHandle, phase: Phase, caption: &str, seq: u64) {
    let _ = app.emit(
        "buddy-state",
        BuddyView {
            phase,
            caption: caption.to_string(),
            seq,
        },
    );
}

pub fn publish_images(app: &AppHandle) {
    let _ = app.emit("character-updated", ());
}

pub fn current_view(shared: &Shared) -> BuddyView {
    let voice = shared.voice.lock().expect("voice");
    BuddyView {
        phase: voice.phase,
        caption: voice.caption.clone(),
        seq: voice.seq,
    }
}

pub fn current_images(shared: &Shared) -> character::CharacterImages {
    let dir = shared.settings.lock().expect("settings").character_dir.clone();
    character::images(dir.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_between_cancelling_and_retrying_while_the_microphone_opens() {
        let mut voice = VoiceControl::default();
        assert!(matches!(decide(&mut voice, || true).0, Next::Start));
        assert_eq!(voice.phase, Phase::Thinking);
        assert!(matches!(decide(&mut voice, || true).0, Next::Note));
        assert_eq!(voice.phase, Phase::Idle);
        assert!(matches!(decide(&mut voice, || true).0, Next::Note));
        assert_eq!(voice.phase, Phase::Thinking);
        assert!(voice.starting);
    }

    #[test]
    fn stays_idle_without_the_cli() {
        let mut voice = VoiceControl::default();
        assert!(matches!(decide(&mut voice, || false).0, Next::Note));
        assert_eq!(voice.phase, Phase::Idle);
        assert!(!voice.starting);
    }

    #[test]
    fn cancels_the_previous_turn_before_listening_again() {
        let mut voice = VoiceControl { phase: Phase::Speaking, transcribing: true, ..VoiceControl::default() };
        let previous = voice.cancel.clone();
        assert!(matches!(decide(&mut voice, || true).0, Next::Start));
        assert!(previous.is_cancelled());
        assert!(!voice.transcribing);
    }
}
