# Research & Design Decisions

## Summary
- **Feature**: `settings-memory`
- **Discovery Scope**: Extension（既存実装の as-is 文書化。新規機能ではない）
- **Key Findings**:
  - 設定の意味と丸めは `settings`、記憶の件数と事実検証は `memory`、画面操作と保存直列化は `settings.ts`、IPC と起動時読み込みは `lib.rs` にある
  - 保存先と JSON の復元・隔離・置換は local-runtime の PathCatalog と JsonStore が持ち、本仕様は中身の検証だけを所有する
  - 立ち絵フォルダの検証関数は `character` にあるが、保存してよいパスを決めるのは本仕様。画像の data URL 化と窓描画は character-shell に残す
  - 「覚えておいて」の判定とプロンプト組み立ては voice-conversation。事実の文字数検証と記憶ストアへの追加は本仕様が使う規則である

## Research Log

### 設定の項目・既定値・読み込み
- **Context**: 要件 1、2、3 が設定の観測可能な値と失敗時復帰を要求するため、現行の読み込みと検証を確認した
- **Sources Consulted**: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`, `src/types.ts`
- **Findings**:
  - 項目は `volume`、`scale`、`always_on_top`、`character_dir`、`first_person`、`address`
  - 既定は音量 0.85、倍率 1.0、最前面 true、立ち絵なし、一人称「わたし」、呼び方「あなた」
  - 欠けた項目は既定で補う。未知の項目は無視する
  - 読み込み先頭でバックアップ復元を呼ぶ。ファイルが読めなければ既定。解釈できなければ隔離して既定
  - 読み込み時は立ち絵フォルダをいったん外し、空白だけなら未設定、それ以外は検証せず残す
  - 残りの項目の検証に失敗すると設定全体が既定へ戻る。成功してもファイルへは書き戻さない
  - 音量は 0.0–1.0、倍率は 0.6–1.8 に丸める。一人称と呼び方は trim 後、空または上限超過で失敗
- **Implications**: 読み込みと保存で立ち絵フォルダの扱いが違う。読み込みは使えないフォルダを残し、保存は変更時だけ検証する

### 設定の保存と立ち絵フォルダ
- **Context**: 要件 3、4 の保存拒否と、使えないフォルダを残す条件を確認した
- **Sources Consulted**: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/character.rs`
- **Findings**:
  - 画面からの保存は、現在の立ち絵フォルダと同じなら検証を飛ばしてその値を残す
  - フォルダ選択と、フォルダが変わった保存は、検証と正規化を通した値だけを書く
  - 空白だけのフォルダは未設定にする
  - 検証は正規化、ディレクトリであること、`idle.png` と `talk.png` の存在、8,000,000 バイト以下、PNG 署名、フォルダ配下であることを見る
  - フォルダ選択の取り消しは設定を変えず、`pick_character_dir` は `null` を返す
  - `character_dir_error` は問題なしと未設定で `null`、失敗時は理由の文字列を返す
  - `save_settings` と選択できた `pick_character_dir` の保存成功後は `apply_saved` が窓反映を呼び、共有状態を置き換え、`voice::publish_images` 経由で `character-updated` を出す
  - 窓反映の意味と立ち絵再読込の消費は character-shell。本仕様は画像読み込みを持たない
- **Implications**: CharacterDirKeeper は保存可否と正規化パスだけを持ち、画像読み込みは持たない。保存成功後の窓反映呼び出しと `character-updated` 発生は本仕様の継ぎ目として文書化する

### 記憶の読み込み・追加・削除
- **Context**: 要件 5 の上限、検証、削除の位置ずれ耐性を確認した
- **Sources Consulted**: `src-tauri/src/memory.rs`, `src-tauri/src/speech.rs`, `src-tauri/src/voice.rs`
- **Findings**:
  - 記憶は `facts` の文字列配列。欠けた `facts` は解釈失敗になり、隔離して空一覧になる
  - 読み込み時は先頭 30 件に切り、事実検証に落ちた件を外す。書き戻さない
  - 追加は 30 件以上なら拒否。事実は trim 後、空または 200 文字超で拒否。同じ文言の重複は許す
  - 削除は位置と文言が一致すればその件、ずれていれば同じ文言を探して消す
  - 保存成功後にだけメモリ上の一覧を差し替える
  - 会話側は判定後に同じ追加規則を呼ぶ。判定自体は本仕様の外
- **Implications**: MemoryStore が追加・削除・読み込み時の掃除を所有する。発話判定は voice-conversation

### 設定画面の編集と直列化
- **Context**: 要件 6、7 の画面操作と保存順を確認した
- **Sources Consulted**: `src/settings.ts`, `settings.html`
- **Findings**:
  - 起動時に現在の設定と記憶一覧を表示する。音量と倍率は百分率
  - 音量、倍率、最前面、一人称、呼び方は変更確定で保存する
  - 入力上限は一人称 24、呼び方 40、事実 200
  - 保存失敗時、その項目が続けて編集されていなければ表示を戻す
  - 事実追加は trim 後が空なら何もしない。失敗時は入力欄が空なら文言を戻す
  - 削除失敗時はボタンを再度押せるようにする
  - 確定キーは変換中でなければ追加する
  - 画面上の保存、フォルダ選択、記憶追加・削除は一本の待ち行列で直列化する。失敗しても後続は止めない
- **Implications**: SettingsScreen が編集操作と直列化を所有する。窓の閉じる操作と枠は character-shell

### 上流の保存契約
- **Context**: local-runtime の完了済み契約と矛盾しないようにする
- **Sources Consulted**: `.kiro/specs/local-runtime/design.md`, `.kiro/specs/local-runtime/requirements.md`, `src-tauri/src/paths.rs`
- **Findings**:
  - 設定はアプリ専用ルートの `settings.json`、記憶は `memory.json`
  - 読み込み前に本番欠落時だけバックアップを戻す
  - 解釈不能なら `json.bad` へ隔離する
  - 保存は `json.tmp` 経由。Windows では既存を `json.bak` へ退避する
  - JsonStore は項目意味を持たない
- **Implications**: 本仕様は load 先頭で復元を呼び、解釈失敗時に隔離を呼び、保存は JsonStore に渡す。手順自体は再定義しない

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| 現行の設定・記憶モジュール＋画面直列化 | `settings` / `memory` が検証と永続化、画面が編集、IPC が橋渡し | 既存境界と一致し、隣接 spec が値を消費しやすい | `lib.rs` に窓反映も同居する | as-is なので採用 |
| 会話 spec へ記憶を統合 | 追加判定とストアを一つにする | 呼び出しは追いやすい | 設定画面と上限規則まで会話が抱える | brief の境界違反 |
| 窓 spec へ設定画面を統合 | 設定窓の中身まで character-shell が持つ | 画面ファイルは一つ | 検証規則と窓枠の変更理由が混ざる | 隣接 brief と不一致 |

## Design Decisions

### Decision: 設定と記憶を別ストアとして固定する
- **Context**: 設定は項目ごとの丸めと拒否、記憶は件数と事実一覧で、失敗時の既定も違う
- **Alternatives Considered**:
  1. 永続化を一つの Store にまとめる
  2. 設定ストアと記憶ストアを分ける
- **Selected Approach**: SettingsStore と MemoryStore を分け、共通なのは PathCatalog の場所と JsonStore の手順だけにする
- **Rationale**: 読み込み失敗時、設定は既定値、記憶は空一覧であり、検証規則も独立している
- **Trade-offs**: 起動時読み込みは `lib.rs` が両方を呼ぶ
- **Follow-up**: 実装変更は行わず、既存テストと現行コードで検証する

### Decision: 立ち絵検証の実行と保存判断を分ける
- **Context**: `validate_character_dir` は character-shell の読み込みでも使う
- **Alternatives Considered**:
  1. 検証関数ごと本仕様が所有する
  2. 保存してよいパスの判断だけを本仕様が持つ
- **Selected Approach**: 保存時と設定画面表示時の検証呼び出し、正規化、使えない同一パスの保持は本仕様。画像読み込みと data URL 化は character-shell
- **Rationale**: brief の In は選択と検証結果の保存であり、描画は Out
- **Trade-offs**: 検証規則の詳細は両 spec を合わせて読む必要がある
- **Follow-up**: 再検証トリガーに立ち絵検証条件と保存パス規則を含める

### Decision: 事実検証規則は記憶ストアが使い、発話判定は持たない
- **Context**: `validate_fact` は `speech` にあり、会話の明示追加でも使う
- **Alternatives Considered**:
  1. 事実検証も会話 spec に全部渡す
  2. 記憶ストアが同じ検証規則を使い、接頭辞判定は会話に残す
- **Selected Approach**: 空・200 文字・trim の規則は本仕様の記憶契約。『覚えておいて』の判定とプロンプト組み立ては voice-conversation
- **Rationale**: brief は保存先の記憶ストアを本仕様に置き、追加判定は会話側としている
- **Trade-offs**: 検証関数の物理位置は `speech` だが、所有する振る舞いは記憶の追加・読み込みである
- **Follow-up**: 会話からの追加失敗時キャプションは voice-conversation

### Decision: 画面の保存直列化は設定画面が持つ
- **Context**: Rust 側の記憶追加はロックで守られるが、画面は設定保存と記憶操作を一本の待ち行列にしている
- **Alternatives Considered**:
  1. 直列化を IPC 側だけで説明する
  2. 画面の待ち行列を SettingsScreen の契約にする
- **Selected Approach**: 設定画面の保存・選択・記憶操作は直列。失敗しても後続を止めない
- **Rationale**: 要件 7 は設定画面からの操作順を観測対象にしている
- **Trade-offs**: 会話中の記憶追加はこの待ち行列を通らない。会話側は記憶ロックで直列になる
- **Follow-up**: 会話経路の追加は MemoryStore の規則だけを共有する

## Risks & Mitigations
- 読み込み時に使えない立ち絵フォルダを残すため、表示側は検証失敗時に同梱へ落ちる — 設定画面はその理由を出し、保存時の同一パス保持と新規検証を分けて固定する
- 読み込み後にファイルを書き戻さないため、ディスク上の範囲外値が残ることがある — メモリ上の丸めと、次回保存時の書き込みを現行どおり文書化する
- 公開リポジトリであるため、実ユーザーディレクトリや秘密値を spec に書かない — 立ち絵パスは正規化後の保存規則だけを書き、実パス例は置かない
- `lib.rs` が保存後に窓反映を呼ぶ — 本仕様は保存成功後の窓反映呼び出しと `character-updated` 発生までを文書化し、窓への反映の意味と立ち絵読み込みは character-shell の消費として境界に書く
- `voice::Shared` 型は voice-conversation が所有する — 本仕様はフィールド `settings` と `memory` だけを持つ
- IPC コマンド所有の正本表は character-shell — 本仕様は自身のコマンド入出力だけを詳述する

## References
- `.kiro/specs/settings-memory/brief.md` — 境界と as-is 方針
- `.kiro/specs/local-runtime/design.md` — PathCatalog と JsonStore
- `.kiro/steering/roadmap.md` — 4 spec 分割
- `.kiro/steering/tech.md` — JSON、設定画面、会話ログ非保存
- `.kiro/steering/structure.md` — Runtime Data と IPC 命名
- `src-tauri/src/settings.rs` — 設定の既定、丸め、読み書き
- `src-tauri/src/memory.rs` — 記憶の上限、追加、削除
- `src-tauri/src/speech.rs` — 事実の文字数検証
- `src-tauri/src/character.rs` — 立ち絵フォルダ検証
- `src-tauri/src/lib.rs` — 起動時読み込みと設定・記憶 IPC
- `src/settings.ts` — 設定画面の編集と直列化
- `settings.html` — 入力欄と上限
