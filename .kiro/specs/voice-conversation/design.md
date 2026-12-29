# Design Document: voice-conversation

## Overview

**Purpose**: 本機能は、desktop-llm-buddy の会話ループとして、話す操作の内部遷移、録音、認識、返事、読み上げ、停止、失敗時キャプションを現行実装どおり提供する。
**Users**: 利用者はキャラクター窓から話しかけ、返事を音声で受け取る。隣接仕様の担当者は、表示状態と操作呼び出しを前提に窓を扱う。
**Impact**: 既存の会話挙動を変えず、as-is の契約として固定する。アプリケーションのソースは変更しない。

### Goals
- 会話フェーズ、話す操作の内部遷移、キャンセル、古い結果の破棄を現行どおり固定する
- 録音、無音と短さの判定、端末内認識、失敗時キャプションを現行どおり固定する
- プロンプト組み立て、Grok 4.7 優先の返事、最大 4 文の読み上げ、音量適用を現行どおり固定する
- 明示的な記憶依頼の判定、起動中の直近会話、応答後の掃除依頼を現行どおり固定する
- 会話全文をディスクへ残さない

### Non-Goals
- 設定項目の意味、既定値、検証、設定画面
- 記憶の件数上限、文字数、保存規則の本体
- 窓の生成、立ち絵描画、状態名とボタン文言の描画、話す操作の受け口
- アプリデータ配置、サンドボックス種付け、セッション掃除の実行手順
- 依存更新、他 OS 対応、テキストチャット、ツール実行の許可、会話ログの新規保存

## Boundary Commitments

### This Spec Owns
- 会話フェーズ `idle` / `listening` / `thinking` / `speaking` と、会話トグルの内部遷移
- 表示契約 `BuddyView`（`phase`、`caption`、`seq`）の発生、イベント `buddy-state`、コマンド `toggle_talk` / `buddy_state` の処理、停止後の古い結果の破棄
- `voice.rs` の `voice::Shared` 型と、フィールド `session`、`voice`、`stt`、`model`
- 既定マイクからの録音、無音と短さの判定、認識用一時音声の作成と認識後削除
- 音声認識ワーカーの起動時準備、認識、認識中の停止
- プロンプト組み立て、明示的な記憶依頼の判定、起動中の直近会話
- 返事生成 CLI の探索、モデル確定、会話呼び出し、ツール検出時の中断
- 読み上げ、音量適用、読み上げ停止、文の整形
- 応答後にセッション掃除を依頼する判断と、掃除警告のキャプション表示
- 起動時の認識準備失敗のキャプション、終了時の会話処理停止

本仕様が公開するイベントは `buddy-state` だけである。`toggle_talk` と `buddy_state` の詳細契約は本仕様が持ち、IPC コマンド一覧の正本は character-shell にある。

### Shared 型とフィールド所有

`voice::Shared` 型は本仕様が所有する。各フィールドの中身の正は次のとおりである。他仕様は、自分のフィールドと公開契約だけを読む。

| 対象 | 所有仕様 | 本仕様での扱い |
|------|----------|----------------|
| `voice::Shared` 型 | voice-conversation | 型定義を所有する |
| `paths` | local-runtime | 配置契約として読む |
| `settings` | settings-memory | 会話が使う値を読む。保存規則は持たない |
| `memory` | settings-memory | 記憶一覧を読み、判定後の追加を依頼する |
| `session` | voice-conversation | 起動中の直近会話 |
| `voice` | voice-conversation | フェーズ、キャプション、取り消し、通し番号 |
| `stt` | voice-conversation | 認識ワーカー |
| `model` | voice-conversation | 起動中に確定した返事モデル |

### Out of Boundary
- 一時置き場、隔離作業用フォルダ、読み上げスクリプト、取り消し印、サイドカー位置、子プロセス制約、セッション記録と履歴削除の実行、および `Shared.paths` の中身（local-runtime）
- 音量、一人称、呼び方、記憶一覧の値、事実の追加・削除・上限・保存、および `Shared.settings` / `Shared.memory` の中身（settings-memory）
- 話す操作の UI 呼び出し口、状態名とボタン文言の描画、古い `seq` の画面側破棄、窓の枠（character-shell）
- イベント `character-updated` の所有。本仕様の公開イベントは `buddy-state` だけである
- `voice::publish_images` と `voice::current_images`。置き場は `voice.rs`。`publish_images` は設定保存成功後の `apply_saved` から呼ばれ `character-updated` を出す実装、`current_images` は `character_images` の実装補助。どちらも本仕様の所有契約ではない
- IPC コマンド一覧の正本。本仕様は `toggle_talk` と `buddy_state` の詳細契約だけを持つ
- 起動時の `utt-` 一時ファイル掃除、サンドボックスの CLI 拒否設定の種付け
- 会話全文の永続化、テキストチャット、ツール実行の許可
- 設定の永続化と窓の装飾。会話境界は録音から読み上げまでに閉じる

### Allowed Dependencies
- local-runtime の PathCatalog が決めた `tmp`、`sandbox`、`models`、`tts.ps1`、`tmp/tts-cancel`、および `Shared.paths`
- local-runtime の RuntimeResolver が決めた認識スクリプト位置と実行時ルート
- local-runtime の ChildProcessGuard と SessionJanitor（`Pending::begin` / `finish`）
- settings-memory が保持する `volume`、`first_person`、`address`、記憶一覧、`Shared.settings` / `Shared.memory`、および判定後の `memory.add`
- character-shell が UI から呼ぶ会話トグルと、購読する `buddy-state`
- 既定マイク、Node.js、ログイン済み Cursor CLI、Windows の音声合成
- 隣接仕様からの利用: character-shell は `BuddyView`、`buddy-state`、`toggle_talk` / `buddy_state` を消費する。local-runtime と settings-memory は自分の `Shared` フィールドと公開契約だけを読む

### Revalidation Triggers
- フェーズ遷移、準備中トグル、聞き取り中の送信、思考・発話中の停止と聞き直しの変更
- `BuddyView` の形（`phase`、`caption`、`seq`）、`buddy-state`、`seq` の進め方、キャプション文言、`toggle_talk` / `buddy_state` の契約変更。この契約が変わると character-shell を再検証する
- `voice::Shared` 型、または本仕様が所有するフィールド `session`、`voice`、`stt`、`model` の変更。型が変わると `paths` を持つ local-runtime と `settings` / `memory` を持つ settings-memory も再検証する
- 録音形式、準備待ち、上限時間、短さ、無音判定、一時 WAV の作成と削除の変更
- 認識ワーカーの準備、認識言語、空結果、失敗時文言、認識中停止の変更
- プロンプト材料、明示依頼の接頭辞と区切り、直近会話の件数と文字数の変更
- CLI 探索、モデル確定、会話引数、ツール検出、読み上げ文数、音量適用の変更
- セッション begin / finish の呼び出し位置、掃除警告の出し方の変更
- 会話全文をディスクへ書く変更

## Architecture

### Existing Architecture Analysis
現行アプリは Tauri 2 のデスクトップ構成で、会話制御は Rust 側にある。`voice` がフェーズ機械と `voice::Shared` を持ち、録音、認識、CLI、読み上げは隣接モジュールへ委譲する。character-shell が UI から `toggle_talk` を呼び、届いた `BuddyView` を描く。重い処理は `spawn_blocking` に寄せる。

守るべき既存境界:
- 永続化は設定と記憶に限り、会話全文はファイルへ書かない
- CLI の作業ディレクトリはアプリ専用サンドボックス
- フロントは子プロセスを直接起動しない
- 新しい会話処理は、既存のフェーズ機械を迂回しない

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Shell[character-shell]
    Runtime[local-runtime]
    SettingsMem[settings-memory]
    Phase[Voice phase machine]
    Audio[Audio capture]
    Stt[Speech recognizer]
    Prompt[Prompt assembler]
    Agent[Reply agent]
    Tts[Speech player]
    Mic[Default microphone]
    Sidecar[Speech sidecar]
    Cli[Cursor CLI]
    Synth[Windows speech]

    Shell --> Phase
    Phase --> Shell
    Runtime --> Phase
    Runtime --> Stt
    Runtime --> Agent
    Runtime --> Tts
    SettingsMem --> Prompt
    SettingsMem --> Tts
    Phase --> Audio
    Phase --> Stt
    Phase --> Prompt
    Phase --> Agent
    Agent --> Tts
    Mic --> Audio
    Sidecar --> Stt
    Cli --> Agent
    Synth --> Tts
```

**Architecture Integration**:
- Selected pattern: 既存のフェーズ機械＋隣接モジュール委譲。新規層は足さない
- Domain/feature boundaries: 本仕様は会話ループ。配置、設定値、窓表示は隣接仕様
- Existing patterns preserved: `voice::Shared` の共有状態、snake_case の IPC、`buddy-state`
- New components rationale: 新規実装はしない。文書上のコンポーネントは現行モジュール責務の固定
- Steering compliance: モデル固定、サンドボックス、会話ログ非保存、フロントは表示と入力

**Dependency direction**: 隣接仕様のパス・設定値・操作入力 → VoicePhaseMachine → AudioCapture / SpeechRecognizer / PromptAssembler / ReplyAgent → SpeechPlayer。本仕様から設定の保存規則や窓描画へは書き込まない。記憶追加は判定後に settings-memory へ依頼する。`BuddyView` の正は本仕様にあり、character-shell が消費する。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Frontend / CLI | TypeScript 5.9 | 会話トグルの呼び出しと表示状態の消費 | 描画は character-shell |
| Backend / Services | Rust 2021、Tauri 2 | フェーズ、録音、認識制御、CLI、読み上げ制御 | 既存 `src-tauri` |
| Data / Storage | 起動中メモリ、一時 WAV | 直近会話と認識用音声 | 会話全文は永続化しない |
| Messaging / Events | Tauri コマンドとイベント | `toggle_talk`、`buddy_state`、`buddy-state` | フィールドは snake_case |
| Infrastructure / Runtime | Windows 11、cpal、Node.js、Cursor CLI、PowerShell | マイク、認識、返事、音声合成 | 対象 OS は現行どおり Windows |

## File Structure Plan

本仕様は既存ファイルの責務を固定する。アプリケーションソースの追加・変更はしない。

### Directory Structure
```
src-tauri/
├── src/
│   ├── voice.rs               # Shared 型、フェーズ機械、トグル、BuddyView、停止
│   ├── audio.rs               # 録音、無音、再標本化、WAV
│   ├── stt.rs                 # 認識ワーカーの寿命と認識依頼
│   ├── agent.rs               # CLI 探索、モデル、会話、プロセス停止
│   ├── speech.rs              # プロンプト、直近会話、明示依頼、文分割
│   ├── tts.rs                 # 読み上げプロセスの起動と文の受け渡し
│   └── lib.rs                 # toggle_talk、buddy_state、起動時認識準備、終了時停止
├── tts.ps1                    # 読み上げスクリプト。配置は local-runtime
sidecar/
└── transcribe.mjs             # 端末内の日本語認識
src/
└── character.ts               # BuddyView とトグルの消費者。本仕様は所有しない
```

### Modified Files
- なし。as-is 文書化のため、上記ファイルは現行責務の参照先である

各ファイルの責務:
- `voice.rs` — `voice::Shared` 型、VoicePhaseMachine、`BuddyView`。フィールド所有は Shared 表に従う。`publish_images` と `current_images` は設定保存と character-shell の立ち絵継ぎ目で使う実装ヘルパーであり、本仕様の所有契約ではない
- `audio.rs` — AudioCapture
- `stt.rs` — SpeechRecognizer の制御
- `sidecar/transcribe.mjs` — SpeechRecognizer の推論
- `speech.rs` — PromptAssembler。`validate_fact` の文字数規則は settings-memory
- `agent.rs` — ReplyAgent
- `tts.rs` / `tts.ps1` — SpeechPlayer
- `lib.rs` — `toggle_talk` と `buddy_state` の処理、起動時認識準備、終了時停止。IPC 一覧の正本、窓生成、設定 IPC は所有しない
- `character.ts` — character-shell の消費者。`BuddyView` を描き、`toggle_talk` を呼ぶ

## System Flows

### 話す操作の遷移

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Thinking: toggle and cli found
    Idle --> Idle: toggle and cli missing
    Thinking --> Idle: toggle while starting
    Idle --> Thinking: toggle while starting
    Thinking --> Listening: microphone ready
    Thinking --> Idle: microphone failed
    Listening --> Thinking: toggle send
    Listening --> Idle: silent short or record error
    Thinking --> Speaking: reply starts
    Speaking --> Idle: speech finished
    Thinking --> Thinking: toggle stop and listen
    Speaking --> Thinking: toggle stop and listen
```

準備中の再トグルは聞き取りを始めない。思考と発話からのトグルは進行中処理を止めてから、待機からの開始と同じ準備へ進む。

### 一回の会話ターン

```mermaid
sequenceDiagram
    participant User as Talk toggle
    participant Phase as Voice phase machine
    participant Audio as Audio capture
    participant Stt as Speech recognizer
    participant Prompt as Prompt assembler
    participant Agent as Reply agent
    participant Tts as Speech player
    participant Sess as Session janitor

    User->>Phase: toggle from idle
    Phase->>Audio: start default microphone
    Audio-->>Phase: listening
    User->>Phase: toggle send
    Phase->>Audio: stop and judge silence
    Phase->>Stt: transcribe temp wav
    Phase->>Prompt: detect remember and build prompt
    Phase->>Sess: begin turn
    Phase->>Agent: converse in sandbox
    Agent->>Tts: speak sentences
    Phase->>Sess: finish turn
    Phase->>Phase: idle with warning or error
```

短すぎる録音、無音、空の認識、記憶追加失敗、CLI 不在、モデル未確定、セッション記録失敗は、返事生成の前に待機へ戻る。

### 停止と聞き直し

```mermaid
flowchart TD
    Toggle[Toggle while thinking or speaking] --> Stop[Cancel current work]
    Stop --> Kill[Stop reply speech and recognizer if needed]
    Kill --> Cli{CLI found}
    Cli -->|no| IdleMissing[Idle with missing CLI]
    Cli -->|yes| Prepare[Thinking and prepare microphone]
```

止めたあとの認識結果や返事は、取り消し印が現行でなければ表示も直近会話も進めない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 四つの会話状態を持つ | VoicePhaseMachine | Phase | 話す操作の遷移 |
| 1.2 | 待機・思考・発話から準備を始める | VoicePhaseMachine | toggle | 話す操作の遷移 |
| 1.3 | 聞き取り中のトグルで認識へ進む | VoicePhaseMachine | toggle | 一回の会話ターン |
| 1.4 | 準備中の再トグルで取り消しまたは再表示 | VoicePhaseMachine | decide | 話す操作の遷移 |
| 1.5 | CLI 不在なら待機とキャプション | VoicePhaseMachine, ReplyAgent | locate | 話す操作の遷移 |
| 1.6 | 準備成功で聞き取りと空キャプション | VoicePhaseMachine, AudioCapture | start | 一回の会話ターン |
| 1.7 | 準備失敗で待機と失敗キャプション | VoicePhaseMachine, AudioCapture | start | 話す操作の遷移 |
| 1.8 | BuddyView として状態、キャプション、通し番号を出す | VoicePhaseMachine | BuddyView | 一回の会話ターン |
| 1.9 | 更新のたびに通し番号を進める | VoicePhaseMachine | set | 一回の会話ターン |
| 1.10 | UI 呼び出し口と描画は持たない | VoicePhaseMachine | 境界 | なし |
| 2.1 | 既定マイクから録音する | AudioCapture | start | 一回の会話ターン |
| 2.2 | マイク不在を知らせる | AudioCapture | start | 話す操作の遷移 |
| 2.3 | 準備が 5 秒で終わらなければ知らせる | AudioCapture | start | 話す操作の遷移 |
| 2.4 | 非対応形式を知らせる | AudioCapture | build_stream | 話す操作の遷移 |
| 2.5 | 聞き取り中の録音失敗で待機 | VoicePhaseMachine, AudioCapture | watch | 一回の会話ターン |
| 2.6 | 300 秒超で長すぎると知らせる | AudioCapture | record | 一回の会話ターン |
| 2.7 | 短い、無音、標本なしは聞こえなかった | VoicePhaseMachine, AudioCapture | is_silent | 一回の会話ターン |
| 2.8 | 一時音声を作り認識後に消す | VoicePhaseMachine, AudioCapture | write_wav | 一回の会話ターン |
| 2.9 | 一時音声を作れなければ知らせる | VoicePhaseMachine, AudioCapture | write_wav | 一回の会話ターン |
| 2.10 | 録音が無ければ知らせる | VoicePhaseMachine | decide | 話す操作の遷移 |
| 3.1 | 起動時に認識準備を始める | SpeechRecognizer | ensure | なし |
| 3.2 | 起動時失敗で空キャプションなら知らせる | SpeechRecognizer, VoicePhaseMachine | ensure | なし |
| 3.3 | 認識前に準備する | SpeechRecognizer | transcribe | 一回の会話ターン |
| 3.4 | 実行資源が無ければ失敗 | SpeechRecognizer | ensure | 一回の会話ターン |
| 3.5 | 空白を除いた日本語結果を使う | SpeechRecognizer | transcribe | 一回の会話ターン |
| 3.6 | 空結果は聞き取れなかった | VoicePhaseMachine | finish_turn | 一回の会話ターン |
| 3.7 | 認識失敗で待機とキャプション | VoicePhaseMachine, SpeechRecognizer | transcribe | 一回の会話ターン |
| 3.8 | 認識は端末内 | SpeechRecognizer | sidecar | 一回の会話ターン |
| 3.9 | モデル置き場とスクリプトは起動基盤 | SpeechRecognizer | paths | 一回の会話ターン |
| 3.10 | 認識中の停止で認識を止める | VoicePhaseMachine, SpeechRecognizer | kill_running | 停止と聞き直し |
| 4.1 | 認識結果をキャプションにして思考を続ける | VoicePhaseMachine | show | 一回の会話ターン |
| 4.2 | 一人称、呼び方、記憶、直近、発話を渡す | PromptAssembler | build_prompt | 一回の会話ターン |
| 4.3 | 短い話し言葉の返事を求める | PromptAssembler | build_prompt | 一回の会話ターン |
| 4.4 | Grok 4.7 を優先する | ReplyAgent, PromptAssembler | choose_model | 一回の会話ターン |
| 4.5 | モデルを確定できなければ知らせる | ReplyAgent | resolve_model | 一回の会話ターン |
| 4.6 | 隔離作業用フォルダで返事する | ReplyAgent | converse | 一回の会話ターン |
| 4.7 | シェル、ファイル、外部取得、連携を使わせない | ReplyAgent | converse | 一回の会話ターン |
| 4.8 | ツール検出で止めて知らせる | ReplyAgent | converse | 一回の会話ターン |
| 4.9 | 空の返事を知らせる | ReplyAgent | converse | 一回の会話ターン |
| 4.10 | 返事失敗で待機とキャプション | VoicePhaseMachine, ReplyAgent | converse | 一回の会話ターン |
| 4.11 | 返事開始直前に発話へ進める | VoicePhaseMachine | show | 一回の会話ターン |
| 4.12 | 返事準備中の CLI 不在を知らせる | VoicePhaseMachine, ReplyAgent | locate | 一回の会話ターン |
| 5.1 | 揃った文を読み上げる | SpeechPlayer, ReplyAgent | say | 一回の会話ターン |
| 5.2 | 読み上げは最大 4 文 | ReplyAgent | converse | 一回の会話ターン |
| 5.3 | 保存済み音量を使う | SpeechPlayer | start | 一回の会話ターン |
| 5.4 | 現行の端末音声合成を使う | SpeechPlayer | tts.ps1 | 一回の会話ターン |
| 5.5 | 読み上げ失敗で待機と失敗 | VoicePhaseMachine, SpeechPlayer | start, finish | 一回の会話ターン |
| 5.6 | 読み上げ後、止まっていなければ待機 | VoicePhaseMachine | finish_turn | 一回の会話ターン |
| 5.7 | 読み上げ本文から記号や見出しを除く | PromptAssembler | clean_speech | 一回の会話ターン |
| 5.8 | 停止時に読み上げを止める | VoicePhaseMachine, SpeechPlayer | cancel flag | 停止と聞き直し |
| 6.1 | 思考・発話中のトグルで止めて聞き直す | VoicePhaseMachine | stop_processes | 停止と聞き直し |
| 6.2 | 停止後の古い結果で進めない | VoicePhaseMachine | is_current | 停止と聞き直し |
| 6.3 | 終了時に会話処理と認識を止める | VoicePhaseMachine, SpeechRecognizer | shutdown | なし |
| 6.4 | 準備完了時に思考でなければ聞き取りしない | VoicePhaseMachine | open_microphone | 話す操作の遷移 |
| 6.5 | 止めた会話を直近会話へ足さない | VoicePhaseMachine, PromptAssembler | push_exchange | 停止と聞き直し |
| 7.1 | 明示依頼なら記憶追加を依頼する | PromptAssembler | explicit_fact | 一回の会話ターン |
| 7.2 | 追加失敗で止め、返事へ進まない | VoicePhaseMachine | memory.add | 一回の会話ターン |
| 7.3 | 明示依頼でない発話は記憶へ足さない | PromptAssembler | explicit_fact | 一回の会話ターン |
| 7.4 | 判定できない事実は通常発話として続ける | PromptAssembler | explicit_fact | 一回の会話ターン |
| 7.5 | 成功した往復を直近会話へ足す | PromptAssembler | push_exchange | 一回の会話ターン |
| 7.6 | 直近会話は最大 8 件 | PromptAssembler | Session | 一回の会話ターン |
| 7.7 | 各件は trim 後 400 文字 | PromptAssembler | Session | 一回の会話ターン |
| 7.8 | 直近会話は起動中だけ | PromptAssembler | Session | 一回の会話ターン |
| 7.9 | 会話全文をディスクへ残さない | VoicePhaseMachine, PromptAssembler | Session | 一回の会話ターン |
| 7.10 | 追加成功後の記憶をその回の材料にする | VoicePhaseMachine, PromptAssembler | build_prompt | 一回の会話ターン |
| 8.1 | 返事開始時にセッション開始を依頼する | VoicePhaseMachine | Pending begin | 一回の会話ターン |
| 8.2 | 記録失敗なら返事を始めない | VoicePhaseMachine | Pending begin | 一回の会話ターン |
| 8.3 | ターン終了時に掃除を依頼する | VoicePhaseMachine | Pending finish | 一回の会話ターン |
| 8.4 | 成功時の掃除警告をキャプションにする | VoicePhaseMachine | finish | 一回の会話ターン |
| 8.5 | 設定と記憶の意味は持たない | PromptAssembler | 境界 | なし |
| 8.6 | 窓と描画と UI 呼び出し口は持たない | VoicePhaseMachine | 境界 | なし |
| 8.7 | 配置と掃除実行は持たない | VoicePhaseMachine | 境界 | なし |
| 8.8 | 隣接領域を変更しない | 全コンポーネント | 境界 | なし |
| 8.9 | Shared 型と session / voice / stt / model を持つ | VoicePhaseMachine | Shared | なし |
| 8.10 | 公開イベントは buddy-state だけ | VoicePhaseMachine | buddy-state | なし |
| 8.11 | toggle_talk と buddy_state の詳細契約を持つ | VoicePhaseMachine | toggle_talk, buddy_state | なし |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| VoicePhaseMachine | Conversation | フェーズ、トグル、BuddyView、停止を持つ | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 2.5, 2.7, 2.8, 2.9, 2.10, 3.2, 3.6, 3.7, 3.10, 4.1, 4.10, 4.11, 4.12, 5.5, 5.6, 5.8, 6.1, 6.2, 6.3, 6.4, 6.5, 7.2, 7.9, 7.10, 8.1, 8.2, 8.3, 8.4, 8.6, 8.7, 8.8, 8.9, 8.10, 8.11 | AudioCapture (P0), SpeechRecognizer (P0), ReplyAgent (P0), SessionJanitor (P0) | API, Event, State |
| AudioCapture | Audio | 録音、無音判定、一時 WAV を持つ | 1.6, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9 | default microphone (P0) | Service |
| SpeechRecognizer | Speech | 認識ワーカーの準備と日本語認識を持つ | 3.1, 3.2, 3.3, 3.4, 3.5, 3.7, 3.8, 3.9, 3.10, 6.3 | RuntimeResolver (P0), Node sidecar (P0) | Service, State |
| PromptAssembler | Prompt | プロンプト、明示依頼、直近会話、文整形を持つ | 4.2, 4.3, 4.4, 5.7, 6.5, 7.1, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 7.10, 8.5 | settings-memory (P0) | Service, State |
| ReplyAgent | Reply | CLI 探索、モデル、会話、ツール中断を持つ | 1.5, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 4.10, 4.12, 5.1, 5.2 | Cursor CLI (P0), SpeechPlayer (P0), sandbox (P0) | Service |
| SpeechPlayer | Speech | 読み上げ、音量、停止を持つ | 5.1, 5.3, 5.4, 5.5, 5.8 | tts script (P0), Windows speech (P0), volume (P0) | Service |

起動時の認識準備と終了時停止は `lib.rs` の統合点であり、SpeechRecognizer と VoicePhaseMachine を呼ぶ。会話トグルは `toggle_talk` から VoicePhaseMachine へ渡る。`BuddyView` の正は VoicePhaseMachine にあり、character-shell が UI 呼び出し口と描画を持つ。

### Conversation

#### VoicePhaseMachine

| Field | Detail |
|-------|--------|
| Intent | 会話フェーズを進め、表示状態を出し、停止後の古い結果を捨てる |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 2.5, 2.7, 2.8, 2.9, 2.10, 3.2, 3.6, 3.7, 3.10, 4.1, 4.10, 4.11, 4.12, 5.5, 5.6, 5.8, 6.1, 6.2, 6.3, 6.4, 6.5, 7.2, 7.9, 7.10, 8.1, 8.2, 8.3, 8.4, 8.6, 8.7, 8.8, 8.9, 8.10, 8.11 |

**Responsibilities & Constraints**
- フェーズは `idle`、`listening`、`thinking`、`speaking`
- `BuddyView` は `phase`、`caption`、`seq`。本仕様がその正を持ち、更新のたびに `seq` を進める
- 準備中の再トグルは、待機なら思考と「マイクを準備しています」、それ以外なら待機と空キャプション
- 聞き取り中は録音を取り、思考と「音声認識の準備をしています」へ進む。録音が無ければ「録音がありません」
- 待機、思考、発話からは進行中処理を止め、CLI が無ければ「Cursor CLI (agent) が見つかりません。インストールしてログインしてください」
- マイク準備成功後、フェーズが思考でなければ聞き取りを始めない
- 聞き取り成功時は新しい取り消し印、聞き取り、空キャプション
- 短い録音、無音、標本なしは「聞こえませんでした」
- 空の認識は「聞き取れませんでした」
- 認識結果は思考のキャプションにし、返事開始直前に発話へ進める。発話中のキャプションも認識結果
- 取り消し印が現行でなければ表示を進めない
- 成功時だけ直近会話へ足し、掃除警告または空キャプションで待機へ戻る
- 話す操作の UI 呼び出し口と描画は character-shell が持つ。本仕様は `toggle_talk` と `buddy_state` の処理を持つ
- 公開イベントは `buddy-state` だけである。`character-updated` は所有しない

**Dependencies**
- Inbound: character-shell の会話トグル呼び出し、起動時準備、終了 (P0)
- Outbound: AudioCapture (P0), SpeechRecognizer (P0), PromptAssembler (P0), ReplyAgent (P0), SessionJanitor (P0), MemoryStore (P0)

**Contracts**: Service [ ] / API [x] / Event [x] / Batch [ ] / State [x]

##### API Contract
IPC コマンド一覧の正本は character-shell にある。本仕様は次の詳細契約だけを持つ。

| Method | Endpoint | Request | Response | Errors |
|--------|----------|---------|----------|--------|
| invoke | toggle_talk | なし | なし | なし。失敗はキャプション |
| invoke | buddy_state | なし | BuddyView（phase, caption, seq） | なし |

##### Event Contract
- Published events: `buddy-state` だけ
- Subscribed events: なし
- Ordering / delivery guarantees: 更新のたびに `seq` を進める。character-shell が `BuddyView` を消費し、画面側で古い `seq` を捨てる
- 所有しないイベント: `character-updated`

##### State Management
- State model: `Shared.voice` 上のフェーズ、キャプション、取り消し印、録音、返事と読み上げの PID、準備中、認識中、通し番号。`Shared.session`、`Shared.stt`、`Shared.model` も本仕様が所有する
- Persistence & consistency: 表示状態はメモリ。会話全文は永続化しない
- Concurrency strategy: 会話状態は排他。重い処理は呼び出し側の blocking 実行。停止は取り消し印と PID 終了

**Implementation Notes**
- Integration: UI 呼び出し口と描画は character-shell。掃除実行は local-runtime。`BuddyView` 契約が変わると character-shell を再検証する
- Validation: 既存単体テストが準備中の取り消しと再表示、CLI 不在、思考・発話中の停止を確認する
- Risks: 準備完了時にフェーズを見ないと、取り消したあとに聞き取りが始まる

### Audio

#### AudioCapture

| Field | Detail |
|-------|--------|
| Intent | 既定マイクから録音し、聞き取り可否を判定して一時音声を作る |
| Requirements | 1.6, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9 |

**Responsibilities & Constraints**
- 既定入力デバイスを使う。先頭チャネルだけを残す
- 受け付ける形式は F32、I16、U16。それ以外は非対応
- 準備待ちは 5 秒。同時オープンは準備中として失敗
- マイク無しはプライバシー設定の確認を促す
- 録音上限は 300 秒
- 短さは標本レートの 1/3 未満。無音は標本 1000 未満、または 0.1 秒窓の RMS がすべて 0.01 未満
- 認識用は 16 kHz へ揃え、一時フォルダへ `utt-` 接頭辞の 16 bit モノラル WAV を書く
- 起動時の `utt-` 掃除は持たない

**Dependencies**
- Inbound: VoicePhaseMachine (P0)
- External: 既定マイク (P0)
- Outbound: PathCatalog の tmp (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn start() -> Result<(Recording, Receiver<String>), String>;
fn is_silent(samples: &[f32], sample_rate: u32) -> bool;
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32>;
fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String>;
```
- Preconditions: 聞き取り開始時に呼ぶ。WAV 書き込み前に 16 kHz へ揃える
- Postconditions: 成功時は停止可能な録音。失敗時は日本語の理由
- Invariants: 一時 WAV は認識後に会話側が削除する

**Implementation Notes**
- Integration: 一時置き場の場所は local-runtime
- Validation: 既存単体テストが再標本化、長い録音中の短い発話の非無音、WAV ヘッダを確認する
- Risks: 無音判定を緩めると、短い物音でも返事が始まる

### Speech

#### SpeechRecognizer

| Field | Detail |
|-------|--------|
| Intent | 認識ワーカーを用意し、一時音声を日本語で文字にする |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.7, 3.8, 3.9, 3.10, 6.3 |

**Responsibilities & Constraints**
- 起動後にワーカーを用意する。失敗時、待機かつキャプションが空ならその文言を出す
- スクリプト位置と実行時ルートは RuntimeResolver。モデル置き場は PathCatalog の models をキャッシュとして渡す
- スクリプト欠落、Node 不在、準備失敗は日本語で返す
- 認識前にワーカーが生きていなければ再用意する
- 結果テキストは trim。認識は端末内で行う
- 認識中の停止と終了時はワーカーを終了する
- 子プロセス制約と `NODE_OPTIONS` 除去は local-runtime の起動直前処理を使う

**Dependencies**
- Inbound: 起動時準備、VoicePhaseMachine (P0)
- Outbound: RuntimeResolver (P0), PathCatalog (P0)
- External: Node.js、認識サイドカー (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface
```rust
fn ensure(paths: &Paths, cancel: Option<&Cancel>) -> Result<(), String>;
fn transcribe(paths: &Paths, wav: &Path, cancel: &Cancel) -> Result<String, String>;
fn kill_running();
```
- Preconditions: スクリプトとモデル置き場が解決済みであること
- Postconditions: 成功時は trim 済みテキスト。失敗時は日本語の理由
- Invariants: ワーカーは同時に 1 つ。応答は現行の識別子だけを使う

##### State Management
- State model: 常駐ワーカー 1 つと実行中 PID
- Persistence & consistency: モデルは models 配下のキャッシュ。会話本文は持たない
- Concurrency strategy: 認識呼び出しは排他。サイドカー側は依頼を直列化する

**Implementation Notes**
- Integration: サイドカーは 16 kHz モノラル 16 bit WAV だけを読み、日本語で認識する
- Validation: 起動後に準備が走ること、スクリプト欠落時に失敗すること
- Risks: 標準エラー以外へ応答を出すと、現行の読み取りが結果を得られない

#### SpeechPlayer

| Field | Detail |
|-------|--------|
| Intent | 返事の文を現行の端末音声合成で読み上げる |
| Requirements | 5.1, 5.3, 5.4, 5.5, 5.8 |

**Responsibilities & Constraints**
- 起動時に書き出した読み上げスクリプトを使う
- 保存済み音量を 0.0 から 1.0 に収め、百分率で渡す
- 日本語音声があればそれを選ぶ
- 文は 1 行ずつ渡し、終了印で読み上げを終える
- 取り消し印があれば読み上げを止める
- 起動失敗、入力失敗、終了失敗は日本語で返す
- 音量の範囲と保存は持たない

**Dependencies**
- Inbound: ReplyAgent (P0)
- Outbound: PathCatalog の読み上げスクリプトと取り消し印 (P0), settings-memory の volume (P0)
- External: Windows の音声合成 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn start(script: &Path, volume: f32, cancel_flag: &Path) -> Result<Speaker, String>;
fn say(line: &str) -> Result<(), String>;
fn finish() -> Result<(), String>;
```
- Preconditions: スクリプトが配置済みであること
- Postconditions: 成功時は渡した文が読み上げられる。失敗時は日本語の理由
- Invariants: 読み上げプロセスは会話ターンごとに起動する

**Implementation Notes**
- Integration: スクリプト種の配置は local-runtime。音量の値は settings-memory
- Validation: 設定音量が百分率で渡ること、停止時に取り消し印が書かれること
- Risks: 取り消し印を消し忘れると、次の読み上げがすぐに止まる

### Prompt

#### PromptAssembler

| Field | Detail |
|-------|--------|
| Intent | 返事材料を組み立て、明示依頼を判定し、直近会話を起動中だけ保持する |
| Requirements | 4.2, 4.3, 4.4, 5.7, 6.5, 7.1, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 7.10, 8.5 |

**Responsibilities & Constraints**
- プロンプトは一人称、呼び方、記憶、直近会話、今回の発話を含む
- 返事は 1 から 3 文の話し言葉、Markdown 禁止、ツールに触れないことを求める
- 明示依頼は「覚えておいて」または「覚えて」の直後に区切りがあるときだけ
- 事実が追加条件を満たさなければ判定を外し、通常発話として続ける
- 直近会話は成功した往復だけ。各件 trim 後 400 文字、全体 8 件
- 読み上げ本文から見出し、箇条書き、強調記号、終了印を除き、400 文字までに整える
- 文の区切りは `。` `！` `？` 改行
- モデル候補は `grok-4.7` を優先し、無ければ `grok-4.7-medium`、それも無ければ先頭の `grok-4.7` 系
- 事実の文字数規則と保存は持たない。会話全文はディスクへ書かない

**Dependencies**
- Inbound: VoicePhaseMachine、ReplyAgent (P0)
- Outbound: settings-memory の設定値と記憶一覧 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface
```rust
fn explicit_fact(utterance: &str) -> Option<String>;
fn build_prompt(first_person: &str, address: &str, facts: &[String], turns: &[Turn], utterance: &str) -> String;
fn push_exchange(user: &str, buddy: &str);
fn clean_speech(text: &str) -> String;
fn choose_model(ids: &[String]) -> Option<String>;
```
- Preconditions: 設定値と記憶一覧は保存済みの値
- Postconditions: 判定できた事実だけを追加依頼に使う。直近会話は上限内
- Invariants: 直近会話はプロセス内だけ。会話全文を永続化しない

##### State Management
- State model: 起動中の Turn 列
- Persistence & consistency: メモリのみ。再起動で消える
- Concurrency strategy: 直近会話は排他

**Implementation Notes**
- Integration: 追加の保存は settings-memory。本コンポーネントは判定と依頼
- Validation: 既存単体テストが明示依頼、文分割、Markdown 除去、モデル優先、直近 8 件を確認する
- Risks: 区切り無しの「覚えて」を依頼にすると、通常の問いが記憶操作になる

### Reply

#### ReplyAgent

| Field | Detail |
|-------|--------|
| Intent | 返事生成 CLI を探し、固定モデルで会話し、ツール利用を中断する |
| Requirements | 1.5, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 4.10, 4.12, 5.1, 5.2 |

**Responsibilities & Constraints**
- CLI は PATH 上の実行ファイル、なければユーザープロファイル配下の既知位置
- モデル一覧は 30 秒で待ち、確定結果は起動中再利用する
- 会話は隔離作業ディレクトリ、質問モード、部分出力、1 ターン、セッション識別子付き
- Web 検索、サブエージェント、CLI 側記憶、計画を使わせず、シェル、編集、読み取り、検索、MCP、Web 取得を拒否する
- 新しい assistant 差分だけを文にする。差分が無くバッファも空なら最終結果を使う
- 読み上げは最大 4 文。ツール呼び出しを見たら中断する
- 空の返事、起動失敗、時間切れは日本語で返す
- サンドボックス種の拒否内容は持たない

**Dependencies**
- Inbound: VoicePhaseMachine (P0)
- Outbound: SpeechPlayer (P0), PromptAssembler (P0), PathCatalog の sandbox (P0), ChildProcessGuard (P0)
- External: Cursor CLI (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn locate() -> Option<PathBuf>;
fn resolve_model(program: &Path, cancel: &Cancel, on_pid: &mut dyn FnMut(u32)) -> Result<String, String>;
fn converse(...) -> Result<String, String>;
fn kill_pid(pid: u32);
```
- Preconditions: サンドボックス、プロンプト、セッション識別子、読み上げスクリプトが渡されること
- Postconditions: 成功時は読み上げた文の連結。失敗時は日本語の理由
- Invariants: 作業ディレクトリはサンドボックス。ツール利用は許可しない

**Implementation Notes**
- Integration: セッション識別子の発行と掃除は local-runtime。読み上げは SpeechPlayer
- Validation: 既存単体テストが新しい差分だけを残すこと、結果イベントの型を確認する
- Risks: モデル一覧の待ち時間や拒否引数を外すと、固定モデルやツール禁止が崩れる

## Data Models

### Domain Model
- ConversationPhase: 待機、聞き取り、思考、発話
- BuddyView: 表示用のフェーズ、キャプション、通し番号。正は本仕様。character-shell が消費する
- Shared: `voice.rs` の共有状態。型は本仕様。フィールド所有は Boundary Commitments の表に従う
- UtteranceAudio: 認識用の一時音声。認識後に消す
- Transcript: trim 済みの認識結果
- PromptContext: 一人称、呼び方、記憶、直近会話、今回の発話
- RecentTurns: 起動中の往復。最大 8 件
- SpokenReply: 読み上げた文。最大 4 文

不変条件:
- 会話全文は永続文書にしない
- 直近会話は起動中のメモリだけ
- 止めた会話は直近会話へ足さない
- 表示は取り消し印が現行のときだけ進む

### Logical Data Model

**Structure Definition**:
- VoicePhaseMachine 1 に対し BuddyView は表示時点の 1 件
- RecentTurns 1 に対し Turn は 0..8
- 一時音声は認識ターンごとに 0..1。認識後は残さない

**Consistency & Integrity**:
- 直近会話は読み上げ成功かつ未停止のときだけ増える
- 記憶追加成功後に、その回の PromptContext を作る
- 一時音声の起動時掃除は local-runtime。本仕様は認識後削除だけを持つ

### Physical Data Model
ファイル配置のみ。会話本文のデータベースは使わない。場所は local-runtime の PathCatalog に従う。

| 場所 | 役割 |
|------|------|
| `<root>/tmp/utt-*.wav` | 認識用一時音声。認識後に削除 |
| `<root>/tmp/tts-cancel` | 読み上げ取り消し印 |
| `<root>/models` | 認識モデルキャッシュ |
| `<root>/tts.ps1` | 読み上げスクリプト |
| `<root>/sandbox` | 返事生成の作業ディレクトリ |
| 起動中メモリの直近会話 | 最大 8 件。永続化しない |

### Data Contracts & Integration

**API Data Transfer**
- `BuddyView` は `phase`、`caption`、`seq`。正は本仕様
- フェーズは `idle`、`listening`、`thinking`、`speaking`
- エラーは日本語文字列。会話トグル自体は結果を待たない
- IPC 一覧の正本は character-shell。本仕様は `toggle_talk` と `buddy_state` の詳細だけを持つ

**Event Schemas**
- `buddy-state`: `BuddyView`。本仕様が公開するイベントはこれだけ
- `character-updated` は本仕様の所有契約ではない

**Cross-Service Data Management**
- settings-memory は音量、一人称、呼び方、記憶一覧、`Shared.settings` / `Shared.memory` を持ち、判定後の追加を保存する
- local-runtime はパス、`Shared.paths`、子プロセス制約、セッション掃除を実行する
- character-shell は `BuddyView` を描き、UI から `toggle_talk` を呼ぶ。`BuddyView` 契約が変わると character-shell を再検証する
- `voice::publish_images` と `voice::current_images` は設定保存と character-shell の立ち絵継ぎ目の実装ヘルパーであり、本仕様の所有契約ではない

## Error Handling

### Error Strategy
会話の失敗は待機へ戻し、日本語のキャプションで知らせる。停止後の古い失敗は表示しない。利用者向け文言は既存の日本語を維持する。

### Error Categories and Responses
**準備**:
- CLI 不在: 「Cursor CLI (agent) が見つかりません。インストールしてログインしてください」
- マイク不在: 「マイクが見つかりません。Windows のプライバシー設定を確認してください」
- 準備時間切れ: 「マイクの準備が時間内に終わりませんでした」
- 非対応形式: 「このマイクの録音形式には対応していません」
- 同時準備: 「マイクを準備しています」

**聞き取り**:
- 録音なし: 「録音がありません」
- 短い、無音、標本なし: 「聞こえませんでした」
- 長すぎる: 「録音が長すぎます」
- 録音失敗: 「マイクの録音に失敗しました」を含む文言

**認識**:
- スクリプト欠落: 「音声認識スクリプトがありません」
- Node 不在: Node の導入案内
- 空結果: 「聞き取れませんでした」
- 停止: 「止めました」

**返事と読み上げ**:
- モデル一覧失敗、モデル未検出、CLI 起動失敗、空の返事、ツール検出、読み上げ失敗はそれぞれの既存文言
- 記憶追加失敗: settings-memory の失敗文言で止め、返事へ進まない
- セッション記録失敗: 返事を始めず、失敗を出す
- 掃除警告: 返事成功かつ未停止のときだけキャプションにする

**停止**:
- 取り消し印が古い結果: 表示も直近会話も進めない

### Monitoring
専用の監視基盤は持たない。起動時の認識準備失敗は標準エラーと、条件を満たすときのキャプションへ出す現行どおりとする。

## Testing Strategy

既存の `src-tauri` 単体テストを、as-is 契約の確認に使う。新規テスト追加は本仕様の実装対象にしない。フロントとサイドカーに自動テストはないため、会話契約は現行コードの確認で固定する。

### Unit Tests
- VoicePhaseMachine: 準備中の取り消しと再表示、CLI 不在、思考・発話中の停止（1.4, 1.5, 6.1）
- AudioCapture: 再標本化、長い録音中の短い発話の非無音、WAV ヘッダ（2.7, 2.8）
- PromptAssembler: 明示依頼、文分割、Markdown 除去、モデル優先、直近 8 件（4.4, 5.7, 7.1, 7.3, 7.6）
- ReplyAgent: 新しい差分だけを残す、結果イベントの型（4.8, 5.1）

### Integration Tests
- 起動後に認識準備が走り、失敗時は条件を満たせばキャプションになる（3.1, 3.2）
- 聞き取りに足る音声が一時 WAV になり、認識後に消える（2.8, 3.5）
- 返事ターンでセッション開始と終了時掃除が依頼される（8.1, 8.3）

### E2E
- 話す操作で聞き取り、送信、読み上げ、待機へ戻る（1.2, 1.3, 1.6, 5.1, 5.6）
- 思考中または発話中の再操作で止まり、聞き直しになる（6.1, 6.2）
- 無音、空認識、CLI 不在、ツール検出がキャプションになる（2.7, 3.6, 1.5, 4.8）

### Performance
- 新しい性能目標は置かない。マイク準備 5 秒、録音 300 秒、モデル一覧 30 秒の現行待ちを維持する

## Security Considerations
- 返事生成はサンドボックスで行い、シェル、ファイル操作、Web 取得、MCP を使わせない
- ツール呼び出しを検出したら返事を止める
- 会話全文をディスクへ残さない。直近会話は起動中のメモリだけ
- 子プロセス制約は local-runtime の契約を使う
- 公開文書に秘密値や実ユーザーディレクトリを書かない
- フロントは子プロセスを直接起動しない

## Supporting References
- 調査の詳細は `research.md`
- パス、サンドボックス種、セッション掃除の実行、`Shared.paths` は local-runtime
- 音量、一人称、呼び方、記憶追加規則、`Shared.settings` / `Shared.memory` は settings-memory
- `BuddyView` の描画と会話トグルの UI 呼び出し口、IPC コマンド一覧の正本は character-shell
- `character-updated` と立ち絵継ぎ目の消費は character-shell。本仕様の公開イベントは `buddy-state` だけ
