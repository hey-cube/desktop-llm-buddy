# Research & Design Decisions

## Summary
- **Feature**: `voice-conversation`
- **Discovery Scope**: Extension（既存実装の as-is 文書化。新規機能ではない）
- **Key Findings**:
  - 会話フェーズ機械は `voice.rs` の `toggle` / `decide` にあり、録音は `audio.rs`、認識は `stt.rs` とサイドカー、返事は `agent.rs`、文組み立てと直近会話は `speech.rs`、読み上げは `tts.rs` と `tts.ps1` にある
  - 一時置き場、サンドボックス、読み上げスクリプト、取り消し印、サイドカー位置、子プロセス制約、セッション掃除の実行、`Shared.paths` は local-runtime。音量、一人称、呼び方、記憶の保存、`Shared.settings` / `Shared.memory` は settings-memory。UI 呼び出し口と `BuddyView` の描画、IPC コマンド一覧の正本は character-shell。`voice::Shared` 型と `session` / `voice` / `stt` / `model`、`BuddyView` の正、`toggle_talk` / `buddy_state` の処理は本仕様
  - 明示的な記憶依頼は「覚えておいて」または「覚えて」の直後に区切りがあるときだけ判定し、事実が追加条件を満たさないときは通常の発話として返事へ進む。追加失敗時だけ会話を止める

## Research Log

### 会話フェーズと話す操作
- **Context**: 要件 1、6 がトグル、準備中の取り消し、古い結果の破棄を要求するため、現行の状態機械を確認した
- **Sources Consulted**: `src-tauri/src/voice.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/agent.rs`
- **Findings**:
  - フェーズは `idle` / `listening` / `thinking` / `speaking`。表示状態は `phase`、`caption`、`seq`
  - `starting` 中の再トグルは、待機なら思考と「マイクを準備しています」、それ以外なら待機と空キャプション
  - 聞き取り中は録音を取り、思考と「音声認識の準備をしています」へ進む。録音が無ければ待機と「録音がありません」
  - 待機、思考、発話からのトグルは進行中処理を止め、CLI が無ければ待機と未検出文言、あれば `starting` と思考と準備文言
  - マイク準備成功後、フェーズが思考でなければ聞き取りを始めない。成功時は新しい取り消し印、聞き取り、空キャプション
  - 表示更新のたびに `seq` を進め、`buddy-state` を送る。取得は `buddy_state`。応答型は `BuddyView`（`phase`、`caption`、`seq`）
  - `voice::Shared` は `paths`、`settings`、`memory`、`session`、`voice`、`stt`、`model` を持つ。型は `voice.rs`
  - `publish_images` は `character-updated` を送り、`current_images` は設定の立ち絵フォルダから画像を読む。どちらも設定保存と character-shell の立ち絵継ぎ目で使われる
  - 終了時は進行中プロセスと認識ワーカーを止める
- **Implications**: VoicePhaseMachine が遷移、キャプション、取り消し、`BuddyView` の発生、`toggle_talk` / `buddy_state` の処理を所有する。UI 呼び出し口と描画は character-shell。公開イベントは `buddy-state` だけ。`character-updated` と立ち絵ヘルパーは本仕様の所有契約に含めない

### 録音と無音判定
- **Context**: 要件 2 のマイク、短さ、無音、上限時間、一時音声を確認した
- **Sources Consulted**: `src-tauri/src/audio.rs`, `src-tauri/src/voice.rs`
- **Findings**:
  - 既定入力デバイスを開き、F32 / I16 / U16 を受け、先頭チャネルだけを残す
  - 準備待ちは 5 秒。同時オープンは「マイクを準備しています」。マイク無しはプライバシー設定の確認を促す
  - 録音上限は 300 秒。超えると「録音が長すぎます」
  - 停止後、標本レート 0、長さがレートの 1/3 未満、または無音なら「聞こえませんでした」
  - 無音は標本 1000 未満、または 0.1 秒窓の RMS がすべて 0.01 未満
  - 認識用は 16 kHz へ線形補間し、一時フォルダへ `utt-` 接頭辞の 16 bit モノラル WAV を書く。認識後に削除する
- **Implications**: AudioCapture が録音、判定、一時 WAV の作成と削除を所有する。起動時の `utt-` 掃除は local-runtime

### 音声認識とモデル準備
- **Context**: 要件 3 の起動時準備、端末内認識、失敗キャプションを確認した
- **Sources Consulted**: `src-tauri/src/stt.rs`, `sidecar/transcribe.mjs`, `src-tauri/src/lib.rs`, `.kiro/specs/local-runtime/design.md`
- **Findings**:
  - 起動後に認識ワーカーを用意する。失敗時、待機かつキャプションが空ならその文言を出す
  - スクリプト欠落は「音声認識スクリプトがありません」。Node 不在は導入案内。モデル置き場は `BUDDY_MODEL_CACHE`
  - サイドカーは `Xenova/whisper-small`、q8、CPU。16 kHz モノラル 16 bit WAV だけを読み、日本語で認識する
  - 応答は標準エラーの `BUDDY ` 行。結果テキストは trim。空なら「聞き取れませんでした」
  - 認識中の停止はワーカー PID を終了する。取り消し済みなら「止めました」
- **Implications**: SpeechRecognizer がワーカー寿命、認識、起動時準備を所有する。スクリプト位置とキャッシュ受け渡しは local-runtime

### プロンプト、記憶依頼、直近会話
- **Context**: 要件 4、7 の材料、明示依頼、メモリ上の直近ターンを確認した
- **Sources Consulted**: `src-tauri/src/speech.rs`, `src-tauri/src/voice.rs`, `.kiro/specs/settings-memory/design.md`
- **Findings**:
  - プロンプトは一人称、呼び方、記憶一覧、直近会話、今回の発話を含む。話し言葉、Markdown 禁止、ツールに触れない指示がある
  - 明示依頼は trim 後に「覚えておいて」または「覚えて」で始まり、直後が `、` `,` `：` `:` 空白または全角空白のときだけ
  - 事実が空または 200 文字超なら判定は外れ、通常発話として続く。追加失敗（30 件など）は会話を止め、失敗を出す
  - 追加成功後に記憶を読み直すので、その回の返事材料に新しい事実が入る
  - 直近会話は成功した往復だけを足し、各件 trim 後 400 文字、全体 8 件。起動中のメモリだけ
  - `validate_fact` の文字数規則は settings-memory。本仕様は接頭辞判定と追加依頼を持つ
- **Implications**: PromptAssembler が判定、プロンプト、直近会話を所有する。保存規則は settings-memory

### 返事生成と読み上げ
- **Context**: 要件 4、5 のモデル固定、ツール中断、最大 4 文、音量を確認した
- **Sources Consulted**: `src-tauri/src/agent.rs`, `src-tauri/src/tts.rs`, `src-tauri/tts.ps1`, `src-tauri/src/speech.rs`
- **Findings**:
  - CLI は PATH 上の `agent.exe`、なければユーザープロファイル配下の既知位置。文書には実ユーザーディレクトリを書かない
  - モデル一覧から `grok-4.7` を優先し、無ければ `grok-4.7-medium`、それも無ければ先頭の `grok-4.7` 系。一度決めたら起動中は再利用
  - 会話は隔離作業ディレクトリ、ask モード、stream-json、ツール拒否、セッション識別子付き。サンドボックス種の拒否は local-runtime の追加防御
  - `tool_call` を見たら「応答の途中でツールが使われたため止めました」
  - 新しい assistant 差分だけを文に分け、`。` `！` `？` 改行で区切る。最大 4 文。差分が無くバッファも空なら最終 result を使う
  - 読み上げは PowerShell の音声合成。日本語音声があれば選ぶ。音量は設定値を百分率にする。取り消し印で読み上げを止める
  - 成功時は掃除警告または空キャプションで待機へ戻る。失敗時は失敗文言
- **Implications**: ReplyAgent と SpeechPlayer が生成と読み上げを所有する。音量の値は settings-memory、スクリプト配置と取り消し印の場所は local-runtime

### 上流契約との整合
- **Context**: 完了済みの local-runtime、settings-memory、character-shell と矛盾しないようにする
- **Sources Consulted**: `.kiro/specs/local-runtime/design.md`, `.kiro/specs/settings-memory/design.md`, `.kiro/specs/character-shell/design.md`
- **Findings**:
  - local-runtime は会話フェーズ、一時 WAV の作成と認識後削除、CLI 会話引数、読み上げ本文、応答後に掃除を依頼する判断を本仕様へ委ねる
  - settings-memory は発話判定、プロンプト、会話中の設定と記憶の利用、読み上げへの音量適用を本仕様へ委ねる
  - character-shell は UI から `toggle_talk` を呼び、届いた `buddy-state` を描く。フェーズ遷移とキャプション文言は持たない。IPC コマンド一覧の正本は character-shell
  - roadmap は `voice::Shared` の型を voice-conversation、フィールドを paths=local-runtime、settings/memory=settings-memory、session/voice/stt/model=voice-conversation と定めている
- **Implications**: 本仕様は隣接契約を消費し、会話ループの判断、`Shared` 型、所有フィールド、`BuddyView` の正だけを固定する。`BuddyView` 契約が変わると character-shell を再検証する

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| 現行のフェーズ機械＋隣接モジュール | `voice` が遷移を持ち、録音、認識、返事、読み上げへ委譲する | 既存境界と一致し、設定や窓を飲み込まない | `lib.rs` に起動時認識準備と IPC が同居する | as-is なので採用 |
| 会話 spec へ窓表示を統合 | フェーズと描画を一つにする | 状態の流れは追いやすい | 窓枠とボタン文言まで会話が抱える | brief の境界違反 |
| モジュール単位に spec 分割 | audio / stt / agent を別仕様にする | ファイル境界は明確 | `voice` の共有状態で分割しすぎる | roadmap で却下済み |

## Design Decisions

### Decision: フェーズ機械と隣接モジュールを現行どおり分ける
- **Context**: 会話ループは複数モジュールにまたがるが、遷移の正は `voice` にある
- **Alternatives Considered**:
  1. 全会話処理を一つのコンポーネントにまとめる
  2. 現行の責務分割を文書上のコンポーネントにする
- **Selected Approach**: VoicePhaseMachine が遷移と表示状態を持ち、AudioCapture、SpeechRecognizer、PromptAssembler、ReplyAgent、SpeechPlayer へ委譲する
- **Rationale**: structure.md は `voice.rs` が状態遷移を持ち、録音や CLI は隣接モジュールへ委譲すると定めている
- **Trade-offs**: 会話の流れは複数ファイルを合わせて読む必要がある
- **Follow-up**: 再検証トリガーにフェーズ遷移とキャプション文言を含める

### Decision: 掃除の実行と依頼判断を分ける
- **Context**: セッション記録と履歴削除は local-runtime が実行する
- **Alternatives Considered**:
  1. 掃除手順まで本仕様が所有する
  2. いつ begin / finish するかだけを本仕様が持つ
- **Selected Approach**: 返事生成の直前に開始を依頼し、ターン終了後に掃除を依頼する。記録、照合、削除の実行は local-runtime
- **Rationale**: local-runtime の設計が、呼び出しタイミングは voice-conversation、実行は SessionJanitor と定めている
- **Trade-offs**: 警告文言の発生源は隣接仕様を合わせて読む必要がある
- **Follow-up**: 再検証トリガーに begin / finish の呼び出し位置を含める

### Decision: 記憶の判定と保存を分ける
- **Context**: 事実の文字数と件数上限は settings-memory が持つ
- **Alternatives Considered**:
  1. 記憶ストアごと本仕様が所有する
  2. 明示依頼の判定と追加依頼だけを持つ
- **Selected Approach**: PromptAssembler が判定し、追加は MemoryStore の規則に渡す。判定できない事実は通常発話として続ける
- **Rationale**: settings-memory は発話判定を持たず、会話からの追加依頼だけを受ける
- **Trade-offs**: 追加失敗時の会話停止は本仕様、失敗文言の上限規則は隣接仕様
- **Follow-up**: 再検証トリガーに接頭辞と区切りの判定を含める

### Decision: 既存の会話パイプラインを一般化せず固定する
- **Context**: as-is 文書化であり、テキストチャットやツール許可は範囲外
- **Alternatives Considered**:
  1. 会話抽象を足して将来の入力方式に備える
  2. 現行の話す操作と音声パイプラインだけを契約にする
- **Selected Approach**: 現行のトグル、録音、認識、CLI、読み上げをそのまま固定する。新しい抽象は足さない
- **Rationale**: 合成の単純化。要件が求めるのは現行挙動の固定である
- **Trade-offs**: 入力方式の追加は別判断になる
- **Follow-up**: 実装変更は行わず、既存コードと既存テストで検証する

### Decision: Shared の型と所有フィールド、BuddyView の正を本仕様に置く
- **Context**: `voice::Shared` は複数仕様の状態を同居させ、表示契約は character-shell が消費する
- **Alternatives Considered**:
  1. Shared 全体を会話仕様が所有する
  2. 型と会話フィールドだけを所有し、他フィールドは隣接仕様の正とする
- **Selected Approach**: 型は本仕様。`session` / `voice` / `stt` / `model` は本仕様。`paths` は local-runtime。`settings` / `memory` は settings-memory。`BuddyView` と `buddy-state` と `toggle_talk` / `buddy_state` の処理は本仕様。IPC 一覧の正本は character-shell。`character-updated` と `publish_images` / `current_images` は所有契約に含めない
- **Rationale**: roadmap の Shared 継ぎ目と、表示状態の正が会話側にある現行実装に合わせる
- **Trade-offs**: `voice.rs` に立ち絵ヘルパーが同居するため、ファイル位置と所有契約を分けて書く必要がある
- **Follow-up**: `BuddyView` 契約の変更時は character-shell を再検証する

## Risks & Mitigations
- 停止後に古い認識や返事が状態を進める — 取り消し印が現行と一致するときだけ表示を更新する契約を固定する
- 認識中の停止がワーカーを残す — 認識中フラグが立っているときだけワーカーを終了する現行を固定する
- 明示依頼の事実が長すぎる — 判定が外れ通常発話になる現行を要件 7.4 に書く
- 公開リポジトリであるため、実ユーザーディレクトリや秘密値を spec に書かない — CLI 探索は環境変数と OS プロファイル位置で表す
- `lib.rs` が起動、窓、設定 IPC を同居させる — 本仕様は `toggle_talk` / `buddy_state` の処理、起動時認識準備、終了時停止だけを所有する。IPC 一覧の正本は character-shell

## References
- `.kiro/specs/voice-conversation/brief.md` — 境界と as-is 方針
- `.kiro/specs/local-runtime/design.md` — パス、サンドボックス、セッション掃除、子プロセス制約
- `.kiro/specs/settings-memory/design.md` — 音量、一人称、呼び方、記憶追加規則
- `.kiro/specs/character-shell/design.md` — 操作受け口と `buddy-state` の表示
- `.kiro/steering/roadmap.md` — 4 spec 分割
- `.kiro/steering/tech.md` — CLI、モデル固定、会話ログ非保存
- `.kiro/steering/structure.md` — `voice` の状態遷移と隣接委譲
- `src-tauri/src/voice.rs` — フェーズ機械、トグル、表示状態
- `src-tauri/src/audio.rs` — 録音、無音、WAV
- `src-tauri/src/stt.rs` / `sidecar/transcribe.mjs` — 認識ワーカー
- `src-tauri/src/agent.rs` — CLI 探索、モデル、会話、停止
- `src-tauri/src/speech.rs` — プロンプト、直近会話、明示依頼、文分割
- `src-tauri/src/tts.rs` / `src-tauri/tts.ps1` — 読み上げ
- `src-tauri/src/lib.rs` — `toggle_talk`、`buddy_state`、起動時認識準備、終了時停止
- `src/character.ts` — 表示状態の消費者
