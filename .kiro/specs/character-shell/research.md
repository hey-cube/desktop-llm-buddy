# Research & Design Decisions

## Summary
- **Feature**: `character-shell`
- **Discovery Scope**: Extension（既存実装の as-is 文書化。新規機能ではない）
- **Key Findings**:
  - キャラクター窓の生成は `tauri.conf.json`、倍率と最前面の反映と設定窓の開閉は `lib.rs`、描画と操作は `character.ts`、立ち絵の data URL 化は `character.rs` にある
  - 倍率、最前面、立ち絵フォルダの値と設定画面の編集は settings-memory、フェーズとキャプションの発生は voice-conversation が持ち、本仕様は保存済みの値と届いた表示状態を窓へ出す
  - 設定フォルダの検証に失敗した立ち絵は、キャラクター窓では同梱へ落ち、失敗理由の表示は設定画面側の契約である
  - IPC コマンド一覧の正本は character-shell。`generate_handler` の 11 コマンドのうち、`buddy_state` と `toggle_talk` は登録・転送が本仕様、処理は voice-conversation。`open_settings` と `character_images` は本仕様。設定・記憶の 7 コマンドは settings-memory
  - 表示契約の正は voice-conversation の `BuddyView`。フロント型は `BuddyState`。コマンドは `buddy_state`、イベントは `buddy-state`
  - `character-updated` は設定保存成功後に `apply_saved` が `voice::publish_images` で出す。本仕様は購読して立ち絵を読み直す

## Research Log

### キャラクター窓の生成と見た目
- **Context**: 要件 1、2 が窓の見た目と倍率・最前面の反映を要求するため、現行の窓設定を確認した
- **Sources Consulted**: `src-tauri/tauri.conf.json`, `src-tauri/src/lib.rs`, `index.html`, `src/character.css`, `src-tauri/capabilities/default.json`
- **Findings**:
  - 起動時の窓は label `character`。幅 320、高さ 460、透明、枠なし、最前面オン、大きさ変更不可、影なし、中央
  - setup で背景色を透明にし、保存済み設定で `apply_window` する
  - 大きさは `320 * scale` と `460 * scale`。設定窓がある間は最前面を外し、ないときは `always_on_top` に従う
  - 立ち絵と状態名にドラッグ領域があり、capabilities は `character` と `settings` にドラッグ開始と閉じる操作を許す
  - 本文は文字選択を抑え、キャプションだけ選択できる。初期の状態名は「待機」
- **Implications**: CharacterWindowHost が生成と反映を持ち、値の範囲と保存は settings-memory に残す

### 立ち絵の読み込みと切替
- **Context**: 要件 3 の読み込み元、検証失敗時の表示、待機と発話の切替を確認した
- **Sources Consulted**: `src-tauri/src/character.rs`, `src-tauri/src/voice.rs`, `src/character.ts`, `assets/default/`
- **Findings**:
  - `character_dir` があり `load_dir` が成功すればそのフォルダの `idle.png` と `talk.png` を data URL にする
  - 未設定、または検証・読み込みに失敗したときは同梱の `assets/default/idle.png` と `talk.png` を使う
  - 読むファイル名は `idle.png` と `talk.png` だけ。正規化と配下チェックを通してから読む
  - 検証規則の実行関数は settings-memory の保存判断でも使う。本仕様は読み込み時の利用と data URL 化を持つ
  - 画面は `phase === "speaking"` のとき発話画像、それ以外は待機画像を出す
  - 読み込みが重なったときは後から始まった結果だけを使う
- **Implications**: CharacterImageLoader が検証済みパスからの読み込みと同梱フォールバックを所有する。検証規則の本体とフォルダ保存は settings-memory

### 表示状態の購読と描画
- **Context**: 要件 4 のフェーズ名、キャプション、古い更新の破棄を確認した
- **Sources Consulted**: `src/character.ts`, `src/types.ts`, `src-tauri/src/voice.rs`, `src-tauri/src/lib.rs`
- **Findings**:
  - 表示状態は `phase`、`caption`、`seq`。領域型は `BuddyView`、フロント型は `BuddyState`。取得は `buddy_state`、更新は `buddy-state`
  - 表示契約の正は voice-conversation。本仕様は消費する
  - `seq` が既知より小さい更新は捨てる。同じ `seq` は描く
  - 状態名は待機「待機」、聞き取り「聞いています」、思考「考えています」、発話「話しています」
  - 話すボタンは待機「話す」、聞き取り「送る」、思考と発話「止めて聞く」
  - 空のキャプションは背景を出さない。収まらない文言は欄内で縦スクロールする
  - `character-updated` を購読すると立ち絵を読み直し、続けて現在の表示状態を取り直す。発生は保存成功後の `apply_saved` → `voice::publish_images`
  - フェーズ遷移とキャプション文言の発生は voice-conversation
- **Implications**: CharacterView が表示と購読を所有する。状態機械は持たない

### 話す操作と設定窓の開閉
- **Context**: 要件 5、6 の操作受け口と設定窓ライフサイクルを確認した
- **Sources Consulted**: `src/character.ts`, `src/settings.ts`, `src-tauri/src/lib.rs`, `settings.html`
- **Findings**:
  - 「話す」クリックと、本文フォーカス時の Space（繰り返しなし）が `toggle_talk` を呼ぶ。内部遷移は持たない
  - 「設定」は `open_settings` を呼ぶ。先にキャラクター窓の最前面を外す
  - 設定窓が既にあれば新規作成せず、最前面、最小化解除、表示、フォーカスを行う
  - 新規の設定窓は `settings.html`。題名「設定」、内側 440×720、下限 360×520、大きさ変更可、枠あり、閉じられる、不透明、影あり、最前面、中央、フォーカス、背景色は設定画面の地色
  - 作成失敗時はキャラクター窓の最前面を保存済み設定へ戻し、失敗文字列を返す
  - 「閉じる」は現在の窓を破棄する。破棄時に大きさと最前面を保存済み設定へ戻す
- **Implications**: SettingsWindowHost が開閉と枠を所有する。入力値の検証と保存は settings-memory

### 設定窓の入力欄配置
- **Context**: 要件 7 は配置であり、編集契約は settings-memory が持つ
- **Sources Consulted**: `settings.html`, `src/settings.css`, `.kiro/specs/settings-memory/design.md`
- **Findings**:
  - 見出し「設定」と「閉じる」、音量、大きさ、最前面、一人称、呼び方、立ち絵、覚えていること、状態表示が並ぶ
  - 音量と大きさは横方向のつまみと数値。立ち絵欄は場所、「フォルダを選ぶ」、「同梱に戻す」、`idle.png` と `talk.png` の案内
  - 覚えていること欄は入力、追加、一覧
  - 入力上限、百分率、保存、失敗時復帰、直列化は settings-memory の SettingsScreen
- **Implications**: SettingsChrome は枠、閉じる、欄の配置だけを持つ

### 上流契約との整合
- **Context**: local-runtime と settings-memory の完了済み契約と矛盾しないようにする
- **Sources Consulted**: `.kiro/specs/local-runtime/design.md`, `.kiro/specs/settings-memory/design.md`
- **Findings**:
  - local-runtime は窓生成と立ち絵描画を本仕様へ委ね、既定の立ち絵資源の利用を隣接期待にしている。本仕様はアプリデータ配置も実行時パス解決も持たない。実行時ルート解決はサイドカー向けであり、立ち絵の同梱はバイナリ埋め込みである
  - settings-memory は窓の開閉、立ち絵の読み込みと描画、倍率と最前面の窓反映を本仕様へ委ねる。`scale`、`always_on_top`、`character_dir` が変わったら本仕様を再検証する
  - 保存成功後の継ぎ目は `apply_saved`。窓反映のあと `voice::publish_images` が `character-updated` を出し、本仕様は購読して立ち絵を読み直す
  - `character_images` は `voice::current_images` を実装補助にし、立ち絵ペイロード契約の正は本仕様
  - `voice::Shared` の型の正は voice-conversation。本仕様は Shared フィールドを所有しない
  - 本番 CSP は自己ソース、data 画像、IPC に限る
- **Implications**: 本仕様は値の意味を再定義せず、反映と表示だけを固定する

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| 現行の二窓＋薄い表示層 | 窓生成は Rust、描画と入力は Webview、立ち絵は検証後に data URL | 既存境界と一致し、会話と設定を飲み込まない | `lib.rs` に設定 IPC も同居する | as-is なので採用 |
| 会話 spec へ表示を統合 | フェーズと窓を一つにする | 状態の流れは追いやすい | 窓枠と立ち絵まで会話が抱える | brief の境界違反 |
| 設定 spec へ設定窓を統合 | 設定窓の枠まで settings-memory が持つ | 画面ファイルは一つ | 検証規則と窓枠の変更理由が混ざる | 隣接 spec と不一致 |

## Design Decisions

### Decision: 窓の枠と設定の中身を分ける
- **Context**: 設定窓は枠と編集の両方を持つが、変更理由が違う
- **Alternatives Considered**:
  1. 設定窓全体を本仕様が所有する
  2. 枠、開閉、欄の配置だけを本仕様が持つ
- **Selected Approach**: SettingsWindowHost と SettingsChrome が枠、開閉、配置を持ち、編集・検証・保存は settings-memory
- **Rationale**: brief の In は設定窓の開閉と入力欄配置であり、検証ルール本体は Out
- **Trade-offs**: `settings.html` と `settings.ts` は両 spec を合わせて読む必要がある
- **Follow-up**: 再検証トリガーに設定窓の枠と開閉手順を含める

### Decision: 立ち絵検証の実行と読み込みを分ける
- **Context**: `validate_character_dir` は保存判断でも読み込みでも使う
- **Alternatives Considered**:
  1. 検証関数ごと本仕様が所有する
  2. 読み込み時の利用と data URL 化だけを本仕様が持つ
- **Selected Approach**: 読み込みは同じ検証を通したパスだけを使い、失敗時は同梱へ落ちる。保存してよいパスの判断と設定画面の失敗表示は settings-memory
- **Rationale**: settings-memory の設計が、画像読み込みと data URL 化を本仕様に残している
- **Trade-offs**: 検証条件の詳細は両 spec を合わせて読む必要がある
- **Follow-up**: 再検証トリガーに読み込み時のフォールバックと data URL 化を含める

### Decision: 表示状態の発生と描画を分ける
- **Context**: `buddy-state` の中身は会話側が決める
- **Alternatives Considered**:
  1. フェーズ機械まで本仕様へ含める
  2. 購読、描画、古い `seq` の破棄だけを持つ
- **Selected Approach**: CharacterView は届いた表示状態を描き、`toggle_talk` は呼ぶだけにする
- **Rationale**: brief は会話の中身の状態遷移を voice-conversation に残す
- **Trade-offs**: ボタン文言の意味は会話側のフェーズと合わせて読む必要がある
- **Follow-up**: 再検証トリガーに `BuddyView` の形、`toggle_talk` の意味、`seq` の扱いを含める。実行時の相互利用は許容する

### Decision: 既存の二窓構成を一般化せず固定する
- **Context**: as-is 文書化であり、新しい画面は範囲外
- **Alternatives Considered**:
  1. 窓抽象を足して将来の画面に備える
  2. 現行の `character` と `settings` だけを契約にする
- **Selected Approach**: 現行の二窓と薄い IPC をそのまま固定する。新しい抽象は足さない
- **Rationale**: 合成の単純化。要件が求めるのは現行挙動の固定である
- **Trade-offs**: 画面追加は別判断になる
- **Follow-up**: 実装変更は行わず、既存コードと既存テストで検証する

## Risks & Mitigations
- 読み込み時に使えない立ち絵フォルダが残る — キャラクター窓は同梱へ落ち、失敗理由は設定画面側の契約として境界に書く
- 設定窓を開いている間に倍率や最前面が保存される — `apply_window` は設定窓の有無を見て最前面を決め、閉じたときに保存済み設定へ戻す現行を固定する
- 表示状態の更新が前後する — 小さい `seq` を捨てる現行を固定する
- 公開リポジトリであるため、実ユーザーディレクトリや秘密値を spec に書かない — 立ち絵は同梱資源と検証済みフォルダとして書き、実パス例は置かない
- `lib.rs` が窓と設定 IPC を同居させる — 一覧の正本は本仕様の ShellBridge に置き、設定・記憶コマンドの処理と設定の意味は settings-memory に残す
- settings-memory が `scale`、`always_on_top`、`character_dir` を変える、または voice-conversation が `BuddyView` か `toggle_talk` を変える — 本仕様を再検証する

## References
- `.kiro/specs/character-shell/brief.md` — 境界と as-is 方針
- `.kiro/specs/local-runtime/design.md` — 実行時パスと窓を所有しないこと
- `.kiro/specs/settings-memory/design.md` — 倍率、最前面、立ち絵フォルダ、設定画面の編集契約
- `.kiro/steering/roadmap.md` — 4 spec 分割
- `.kiro/steering/tech.md` — CSP、IPC、フロントは表示と入力
- `.kiro/steering/structure.md` — 窓 label と IPC 命名
- `src-tauri/tauri.conf.json` — キャラクター窓と CSP
- `src-tauri/capabilities/default.json` — 窓権限
- `src-tauri/src/lib.rs` — 窓生成、`open_settings`、`apply_window`、`generate_handler` の 11 コマンド、保存成功後の `apply_saved`
- `src-tauri/src/character.rs` — 立ち絵読み込みと data URL
- `src/character.ts` — 描画、購読、操作
- `index.html` / `settings.html` — 二窓の配置
- `assets/default/` — 同梱の立ち絵
