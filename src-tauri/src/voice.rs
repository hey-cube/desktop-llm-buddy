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
    pub start_id: u64,
    pub starting: bool,
    pub pending_listen: bool,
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
            start_id: 0,
            starting: false,
            pending_listen: false,
            seq: 0,
        }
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

pub fn toggle(app: &AppHandle, shared: &Arc<Shared>) {
    enum Next {
        Listen,
        Finish(Recording, Cancel),
        Note,
        Skip,
    }
    let (mut start_id, stopped, notify) = {
        let mut voice = shared.voice.lock().expect("voice");
        if voice.starting {
            if voice.phase == Phase::Idle {
                voice.pending_listen = true;
                (None, None, false)
            } else {
                voice.cancel.cancel();
                let stopped = stop_processes(&mut voice);
                voice.start_id = voice.start_id.wrapping_add(1);
                voice.pending_listen = false;
                voice.phase = Phase::Idle;
                voice.caption.clear();
                touch(&mut voice);
                (None, stopped, true)
            }
        } else {
            match voice.phase {
                Phase::Listening => (None, None, false),
                Phase::Idle | Phase::Thinking | Phase::Speaking => {
                    voice.cancel.cancel();
                    let stopped = stop_processes(&mut voice);
                    (begin_listen(&mut voice), stopped, true)
                }
            }
        }
    };
    drop(stopped);
    if notify {
        emit_current(app, shared);
    }
    let next = loop {
        let Some(current_start) = start_id else {
            let mut voice = shared.voice.lock().expect("voice");
            break match voice.phase {
                Phase::Listening => match voice.listen.take() {
                    Some(recording) => {
                        voice.phase = Phase::Thinking;
                        voice.caption = "音声認識の準備をしています".to_string();
                        touch(&mut voice);
                        let cancel = voice.cancel.clone();
                        Next::Finish(recording, cancel)
                    }
                    None => {
                        voice.phase = Phase::Idle;
                        voice.caption = "録音がありません".to_string();
                        touch(&mut voice);
                        Next::Note
                    }
                },
                Phase::Idle | Phase::Thinking | Phase::Speaking => Next::Note,
            };
        };
        match audio::start() {
            Ok((recording, failed)) => {
                let mut voice = shared.voice.lock().expect("voice");
                voice.starting = false;
                if voice.start_id != current_start {
                    let retry = voice.pending_listen;
                    voice.pending_listen = false;
                    drop(voice);
                    drop(recording);
                    if retry {
                        let mut voice = shared.voice.lock().expect("voice");
                        start_id = begin_listen(&mut voice);
                        drop(voice);
                        if start_id.is_none() {
                            break Next::Note;
                        }
                        emit_current(app, shared);
                        continue;
                    }
                    break Next::Skip;
                } else {
                    voice.cancel = Cancel::new();
                    voice.phase = Phase::Listening;
                    voice.caption.clear();
                    touch(&mut voice);
                    voice.listen = Some(recording);
                    watch_recording(app, shared, voice.cancel.clone(), failed);
                    break Next::Listen;
                }
            }
            Err(err) => {
                let mut voice = shared.voice.lock().expect("voice");
                voice.starting = false;
                if voice.start_id == current_start {
                    voice.phase = Phase::Idle;
                    voice.caption = err;
                    touch(&mut voice);
                    break Next::Note;
                }
                let retry = voice.pending_listen;
                voice.pending_listen = false;
                drop(voice);
                if retry {
                    let mut voice = shared.voice.lock().expect("voice");
                    start_id = begin_listen(&mut voice);
                    drop(voice);
                    if start_id.is_none() {
                        break Next::Note;
                    }
                    emit_current(app, shared);
                    continue;
                }
                break Next::Skip;
            }
        }
    };
    match next {
        Next::Finish(recording, cancel) => {
            emit_current(app, shared);
            finish_turn(app, shared, recording, cancel);
        }
        Next::Skip => {}
        Next::Listen | Next::Note => emit_current(app, shared),
    }
}

fn begin_listen(voice: &mut VoiceControl) -> Option<u64> {
    if agent::locate().is_none() {
        voice.phase = Phase::Idle;
        voice.caption = "Cursor CLI (agent) が見つかりません。インストールしてログインしてください".to_string();
        touch(voice);
        return None;
    }
    voice.start_id = voice.start_id.wrapping_add(1);
    voice.starting = true;
    voice.pending_listen = false;
    voice.phase = Phase::Thinking;
    voice.caption = "マイクを準備しています".to_string();
    touch(voice);
    Some(voice.start_id)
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
    let transcript = {
        let mut stt = shared.stt.lock().expect("stt");
        match stt.ensure(&shared.paths) {
            Err(err) => Err(err),
            Ok(()) => {
                if let Some(pid) = stt.pid() {
                    shared.voice.lock().expect("voice").agent_pid = Some(pid);
                }
                let result = stt.transcribe(&shared.paths, &wav);
                shared.voice.lock().expect("voice").agent_pid = None;
                result
            }
        }
    };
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
        show(
            app,
            shared,
            &cancel,
            Phase::Idle,
            "Cursor CLI (agent) が見つかりません。インストールしてログインしてください",
        );
        return;
    };
    let model = match cached_model(shared, &program, &cancel) {
        Ok(model) => model,
        Err(err) => {
            if !cancel.is_cancelled() {
                show(app, shared, &cancel, Phase::Idle, &err);
            }
            return;
        }
    };
    if cancel.is_cancelled() {
        return;
    }
    if !show(app, shared, &cancel, Phase::Speaking, &transcript) {
        return;
    }
    let spoken = agent::converse(
        &program,
        &model,
        &shared.paths.sandbox,
        &prompt,
        &shared.paths.tts_script,
        settings.volume,
        &shared.paths.cancel_flag,
        &cancel,
        &mut |is_agent, pid| store_pid(shared, &cancel, is_agent, pid),
    );
    clear_pids(shared, &cancel);
    if cancel.is_cancelled() {
        return;
    }
    match spoken {
        Ok(text) => {
            shared.session.lock().expect("session").push_exchange(&transcript, &text);
            let _ = show(app, shared, &cancel, Phase::Idle, "");
        }
        Err(err) => {
            let _ = show(app, shared, &cancel, Phase::Idle, &err);
        }
    }
}

fn cached_model(shared: &Shared, program: &std::path::Path, cancel: &Cancel) -> Result<String, String> {
    let mut slot = shared.model.lock().expect("model");
    if let Some(model) = slot.clone() {
        return Ok(model);
    }
    let model = agent::resolve_model(program, cancel, &mut |pid| {
        store_pid(shared, cancel, true, pid);
    })?;
    *slot = Some(model.clone());
    Ok(model)
}

fn store_pid(shared: &Shared, cancel: &Cancel, is_agent: bool, pid: u32) {
    let mut voice = shared.voice.lock().expect("voice");
    if !voice.cancel.same_as(cancel) || cancel.is_cancelled() {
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
        voice.phase = Phase::Idle;
        voice.caption = err.clone();
        touch(&mut voice);
        let seq = voice.seq;
        drop(voice);
        drop(recording);
        emit(&app, Phase::Idle, &err, seq);
    });
}

fn stop_processes(voice: &mut VoiceControl) -> Option<Recording> {
    if let Some(pid) = voice.agent_pid.take() {
        agent::kill_pid(pid);
    }
    if let Some(pid) = voice.tts_pid.take() {
        agent::kill_pid(pid);
    }
    crate::stt::kill_running();
    voice.listen.take()
}

fn show(app: &AppHandle, shared: &Shared, cancel: &Cancel, phase: Phase, caption: &str) -> bool {
    {
        let mut voice = shared.voice.lock().expect("voice");
        if !voice.cancel.same_as(cancel) || cancel.is_cancelled() {
            return false;
        }
        voice.phase = phase;
        voice.caption = caption.to_string();
        touch(&mut voice);
        let seq = voice.seq;
        drop(voice);
        emit(app, phase, caption, seq);
    }
    true
}

fn touch(voice: &mut VoiceControl) {
    voice.seq = voice.seq.wrapping_add(1);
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
