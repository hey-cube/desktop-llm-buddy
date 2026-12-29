# Design Document: settings-memory

## Overview

**Purpose**: 本機能は、desktop-llm-buddy の設定と記憶について、項目、既定値、検証、永続化、設定画面での編集を現行実装どおり提供する。
**Users**: 利用者は設定画面で音量、表示、呼び方、立ち絵、覚える事実を残す。後続仕様の担当者は、保存済みの値を窓表示と会話に使う。
**Impact**: 既存の設定・記憶挙動を変えず、as-is の契約として固定する。アプリケーションのソースは変更しない。

### Goals
- 設定項目、既定値、丸め、文字数制限、読み込み失敗時の復帰を現行どおり固定する
- 立ち絵フォルダの選択、検証、正規化、同一パス保持を現行どおり固定する
- 記憶の一覧、追加、削除、30 件と 200 文字の上限を現行どおり固定する
- 設定画面の編集と保存直列化を現行どおり固定する
- 会話全文を設定ファイルと記憶ファイルへ書かない

### Non-Goals
- アプリデータルートの決定、JSON の一時書き込み・バックアップ・隔離手順そのもの
- キャラクター窓の描画、設定窓の枠と開閉、立ち絵の data URL 化
- 会話フェーズ、発話からの記憶追加判定、プロンプト組み立て、読み上げ音量の適用
- 依存更新、他 OS 対応、新しい設定項目

## Boundary Commitments

### This Spec Owns
- 設定の項目、既定値、欠けた項目の補完、読み込み時の丸めと不正時の既定復帰
- 設定保存時の丸め、一人称と呼び方の空白除去と文字数拒否
- 立ち絵フォルダの選択結果の検証、正規化、未設定化、同一パスの保持、設定画面での表示用検証結果
- 記憶の一覧、読み込み時の件数切り詰めと不正事実の除外、追加、削除、上限
- 設定画面からの編集操作、失敗時の表示復帰、保存操作の直列化
- 設定ファイルと記憶ファイルへ会話全文を書かないこと
- 会話側が依頼した事実追加を、記憶ストアの規則で保存すること
- `voice::Shared` のフィールド `settings` と `memory` の中身、読み書き、保存成功後の置き換え
- 本仕様の IPC コマンド（`get_settings`、`save_settings`、`pick_character_dir`、`character_dir_error`、`list_memory`、`add_memory`、`delete_memory`）の入出力
- `save_settings` と、選択できた `pick_character_dir` の保存成功後に、窓反映を呼び、`voice::publish_images` 経由で `character-updated` を出すこと

### Out of Boundary
- 設定ファイルと記憶ファイルの場所決定、JSON の復元・隔離・置換手順（local-runtime）
- キャラクター窓と設定窓の生成・枠・開閉、倍率と最前面の窓反映の意味、立ち絵の読み込みと描画、`character-updated` の消費（character-shell）
- 発話からの記憶追加判定、プロンプト組み立て、会話中の設定・記憶利用、読み上げへの音量適用（voice-conversation）
- `voice::Shared` 型そのもの。型の所有は voice-conversation。`paths` は local-runtime、`session` / `voice` / `stt` / `model` は voice-conversation
- IPC コマンド所有の正本表（character-shell）。本仕様は自身のコマンドだけを詳述する
- 起動時フォルダ作成、会話履歴の永続化

### Allowed Dependencies
- local-runtime の PathCatalog が決めた `settings.json` と `memory.json`
- local-runtime の JsonStore（読み込み前のバックアップ復元、解釈失敗時の隔離、保存時の一時書き込みと置換）
- 立ち絵フォルダ検証（正規化、`idle.png` と `talk.png`、PNG 署名、大きさ上限、配下チェック）。画像読み込みは使わない
- 事実の空白除去と 200 文字検証。発話接頭辞の判定は使わない
- フォルダ選択ダイアログ
- voice-conversation が所有する `voice::Shared` 型。本仕様はその `settings` と `memory` だけを読み書きする
- 保存成功後の窓反映呼び出し先は character-shell の窓更新。`character-updated` の発生は `voice::publish_images`
- 隣接仕様からの読み出し: character-shell は倍率、最前面、立ち絵フォルダ。voice-conversation は音量、一人称、呼び方、記憶一覧と追加

### Revalidation Triggers
- 設定項目、既定値、丸め範囲、一人称・呼び方の文字数の変更
- 設定または記憶の読み込み失敗時の復帰、隔離呼び出し、書き戻し方針の変更
- 立ち絵フォルダの検証条件、正規化、同一パス保持、未設定化の変更
- 記憶の件数上限、事実の文字数、追加・削除規則の変更
- 設定画面の保存契機、直列化、失敗時表示の変更
- 設定・記憶 IPC の入出力形の変更
- 会話全文を設定または記憶へ書く変更
- `scale`、`always_on_top`、`character_dir` の変更。character-shell の再検証が必要
- `volume`、`first_person`、`address`、記憶一覧の変更。voice-conversation の再検証が必要
- 保存成功後の窓反映呼び出し、または `character-updated` 発生の変更

## Architecture

### Existing Architecture Analysis
現行アプリは Tauri 2 のデスクトップ構成で、設定と記憶の正は Rust 側の共有状態にある。型 `voice::Shared` は voice-conversation が所有し、本仕様はそのフィールド `settings` と `memory` だけを持つ。起動時に PathCatalog の場所から読み、以後の保存は JsonStore を通す。設定画面は薄い Webview で、編集結果を IPC へ渡す。会話と窓は保存済みの値を読む。IPC コマンド所有の正本表は character-shell にあり、本仕様は自身のコマンドの入出力を詳述する。

守るべき既存境界:
- 永続化は設定と記憶に限り、会話全文はファイルへ書かない
- 立ち絵パスは正規化と検証を通してから新規保存する
- フロントは表示と入力に留め、子プロセスを直接起動しない
- JSON の置換手順は local-runtime が持ち、本仕様は中身だけを決める

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    PathCatalog[Path catalog]
    JsonStore[JSON store]
    SettingsStore[Settings store]
    MemoryStore[Memory store]
    DirKeeper[Character dir keeper]
    Commands[Settings commands]
    Screen[Settings screen]
    Shell[character-shell]
    Voice[voice-conversation]

    PathCatalog --> SettingsStore
    PathCatalog --> MemoryStore
    JsonStore --> SettingsStore
    JsonStore --> MemoryStore
    DirKeeper --> SettingsStore
    SettingsStore --> Commands
    MemoryStore --> Commands
    DirKeeper --> Commands
    Commands --> Screen
    SettingsStore --> Shell
    SettingsStore --> Voice
    MemoryStore --> Voice
```

**Architecture Integration**:
- Selected pattern: 既存の設定ストア＋記憶ストア＋設定画面。新規層は足さない
- Domain/feature boundaries: 本仕様は値の意味と編集。場所と JSON 手順、窓、会話手順は隣接仕様
- Existing patterns preserved: `settings` / `memory` / 設定画面の待ち行列 / snake_case の IPC
- New components rationale: 新規実装はしない。文書上のコンポーネントは現行責務の固定
- Steering compliance: 会話ログ非保存、IPC は snake_case、フロントは入力と表示

**Dependency direction**: PathCatalog / JsonStore → SettingsStore / MemoryStore / CharacterDirKeeper → SettingsCommands → SettingsScreen。隣接仕様は保存済みの値を読む。本仕様から窓描画、立ち絵読み込み、会話判定、プロンプト組み立てへは書き込まない。`save_settings` と選択できた `pick_character_dir` の保存成功後は `apply_saved` が character-shell の窓反映を呼び、`voice::publish_images` 経由で `character-updated` を出す。消費は character-shell である。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Frontend / CLI | TypeScript 5.9、設定画面 | 設定と記憶の編集、保存直列化 | UI フレームワークなし |
| Backend / Services | Rust 2021、Tauri 2 | 検証、共有状態、IPC | 既存 `src-tauri` |
| Data / Storage | `settings.json`、`memory.json` | 設定と記憶の永続化 | 場所と置換は local-runtime |
| Messaging / Events | Tauri コマンド | 取得、保存、一覧、追加、削除、フォルダ選択 | フィールドは snake_case |
| Infrastructure / Runtime | Windows 11、フォルダ選択 | 立ち絵フォルダ選択 | 対象 OS は現行どおり Windows |

## File Structure Plan

本仕様は既存ファイルの責務を固定する。アプリケーションソースの追加・変更はしない。

### Directory Structure
```
src-tauri/
└── src/
    ├── settings.rs            # 設定の既定、丸め、読み書き
    ├── memory.rs              # 記憶の上限、追加、削除、読み書き
    ├── lib.rs                 # 起動時読み込みと設定・記憶 IPC。窓生成は所有しない
    ├── character.rs           # 立ち絵フォルダ検証の実行。画像化は所有しない
    └── speech.rs              # 事実の文字数検証。発話判定は所有しない
src/
├── settings.ts                # 設定画面の編集、直列化、失敗時表示
└── types.ts                   # 設定の IPC 型
settings.html                  # 設定項目の入力欄と上限。窓枠は所有しない
```

### Modified Files
- なし。as-is 文書化のため、上記ファイルは現行責務の参照先である

各ファイルの責務:
- `settings.rs` — SettingsStore と、保存時の立ち絵パス判断
- `memory.rs` — MemoryStore
- `lib.rs` — SettingsCommands。起動後の設定・記憶読み込み呼び出し
- `character.rs` — CharacterDirKeeper が呼ぶ検証。読み込みと data URL は character-shell
- `speech.rs` — MemoryStore が使う事実検証。明示追加の判定は voice-conversation
- `settings.ts` — SettingsScreen
- `types.ts` — 設定の受け渡し型
- `settings.html` — 編集欄。閉じる操作と見た目の枠は character-shell

## System Flows

### 設定の読み込み

```mermaid
sequenceDiagram
    participant Boot as Startup
    participant Store as Settings store
    participant Json as JSON store

    Boot->>Store: load settings path
    Store->>Json: restore backup if needed
    Store->>Store: read file
    alt unreadable
        Store->>Store: use defaults
    else unparsable
        Store->>Json: quarantine
        Store->>Store: use defaults
    else parsed
        Store->>Store: keep trimmed folder without revalidate
        Store->>Store: clamp numbers and trim names
        alt names invalid
            Store->>Store: use defaults
        end
    end
```

読み込み成功時もファイルへは書き戻さない。立ち絵フォルダは読み込みでは再検証しない。

### 設定画面からの保存

```mermaid
sequenceDiagram
    participant Screen as Settings screen
    participant Cmd as Settings commands
    participant Store as Settings store
    participant Dir as Character dir keeper
    participant Json as JSON store
    participant Saved as apply_saved
    participant Shell as character-shell
    participant Voice as voice::publish_images

    Screen->>Screen: enqueue save
    Screen->>Cmd: get current settings
    Screen->>Cmd: save merged settings
    Cmd->>Store: sanitize keeping unchanged folder
    alt folder changed
        Store->>Dir: validate and canonicalize
    end
    alt rejected
        Cmd->>Screen: Japanese error
        Screen->>Screen: restore unchanged fields
    else accepted
        Store->>Json: store pretty JSON
        Cmd->>Saved: apply_saved
        Saved->>Shell: apply saved window values
        Saved->>Saved: replace shared settings
        Saved->>Voice: publish_images
        Voice->>Shell: character-updated
        Cmd->>Screen: saved settings
    end
```

フォルダ選択は取り消しなら `null` を返し、何も保存しない。選択できたときは常に検証と正規化を通し、保存成功後に `save_settings` と同じく `apply_saved` を呼ぶ。`apply_saved` は窓反映のあと `voice::publish_images` 経由で `character-updated` を出す。窓反映の意味と立ち絵の読み込みは character-shell が持つ。

### 記憶の追加と削除

```mermaid
flowchart TD
    Add[Add fact] --> Limit{Already 30}
    Limit -->|yes| RejectLimit[Reject with limit error]
    Limit -->|no| Check[Trim and validate length]
    Check -->|invalid| RejectFact[Reject with fact error]
    Check -->|valid| PersistAdd[Save then replace list]
    Del[Delete fact] --> Match{Index text matches}
    Match -->|yes| PersistDel[Save then replace list]
    Match -->|no| Search{Same text exists}
    Search -->|yes| PersistDel
    Search -->|no| RejectDel[Reject missing fact]
```

会話側からの追加も同じ追加規則を使う。発話が追加依頼かどうかの判定は本フローに含めない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 設定項目を保持する | SettingsStore | Settings | 設定の読み込み |
| 1.2 | 失敗時は既定値を使う | SettingsStore | Settings defaults | 設定の読み込み |
| 1.3 | 欠けた項目を既定で補う | SettingsStore | Settings | 設定の読み込み |
| 1.4 | フォルダなしは同梱扱い | SettingsStore, CharacterDirKeeper | character_dir | 設定の読み込み |
| 1.5 | 会話全文を設定へ書かない | SettingsStore | settings.json | 設定画面からの保存 |
| 2.1 | 起動基盤の設定場所を使う | SettingsStore | PathCatalog | 設定の読み込み |
| 2.2 | 読み込み前にバックアップ復元 | SettingsStore | JsonStore restore | 設定の読み込み |
| 2.3 | 読めなければ既定で続行 | SettingsStore | load | 設定の読み込み |
| 2.4 | 解釈不能なら隔離して既定 | SettingsStore | JsonStore quarantine | 設定の読み込み |
| 2.5 | 範囲外の数値を丸める | SettingsStore | sanitize | 設定の読み込み |
| 2.6 | 不正な名前なら全体を既定へ | SettingsStore | sanitize | 設定の読み込み |
| 2.7 | 空白だけのフォルダは未設定 | SettingsStore | load | 設定の読み込み |
| 2.8 | 使えないフォルダを読み込みで捨てない | SettingsStore | load | 設定の読み込み |
| 2.9 | 読み込み結果を書き戻さない | SettingsStore | load | 設定の読み込み |
| 3.1 | 保存時に音量を丸める | SettingsStore | sanitize | 設定画面からの保存 |
| 3.2 | 保存時に倍率を丸める | SettingsStore | sanitize | 設定画面からの保存 |
| 3.3 | 名前の前後空白を除く | SettingsStore | sanitize | 設定画面からの保存 |
| 3.4 | 一人称の不正を拒否する | SettingsStore | sanitize | 設定画面からの保存 |
| 3.5 | 呼び方の不正を拒否する | SettingsStore | sanitize | 設定画面からの保存 |
| 3.6 | 文字数は文字単位で数える | SettingsStore | sanitize | 設定画面からの保存 |
| 3.7 | 成功時に保存し以降の読み出しに使う | SettingsStore, SettingsCommands | save_settings | 設定画面からの保存 |
| 3.8 | 保存失敗時は直前の設定を保つ | SettingsStore, SettingsCommands | save_settings | 設定画面からの保存 |
| 3.9 | 保存成功後に窓反映と character-updated | SettingsCommands | apply_saved | 設定画面からの保存 |
| 4.1 | フォルダ選択して検証する | CharacterDirKeeper, SettingsCommands | pick_character_dir | 設定画面からの保存 |
| 4.2 | 選択取り消しでは変えず null を返す | SettingsCommands | pick_character_dir | 設定画面からの保存 |
| 4.3 | 読めないフォルダを拒否する | CharacterDirKeeper | validate | 設定画面からの保存 |
| 4.4 | フォルダ以外を拒否する | CharacterDirKeeper | validate | 設定画面からの保存 |
| 4.5 | 立ち絵ファイル不正を拒否する | CharacterDirKeeper | validate | 設定画面からの保存 |
| 4.6 | フォルダ外のファイルを拒否する | CharacterDirKeeper | validate | 設定画面からの保存 |
| 4.7 | 正規化した場所だけ保存する | CharacterDirKeeper, SettingsStore | sanitize | 設定画面からの保存 |
| 4.8 | 同梱へ戻すと未設定にする | SettingsScreen, SettingsStore | save_settings | 設定画面からの保存 |
| 4.9 | 同じ使えないフォルダは残す | SettingsStore | sanitized_keeping | 設定画面からの保存 |
| 4.10 | 変わった不正フォルダは保存しない | SettingsStore, CharacterDirKeeper | sanitize | 設定画面からの保存 |
| 4.11 | 設定画面でフォルダ状態を示す | SettingsScreen, SettingsCommands | character_dir_error | 設定画面からの保存 |
| 4.12 | 新規保存は検証済みパスだけ | SettingsStore, CharacterDirKeeper | sanitize | 設定画面からの保存 |
| 4.13 | 選択保存の成功後に窓反映と character-updated | SettingsCommands | apply_saved | 設定画面からの保存 |
| 4.14 | フォルダ検証結果は string または null | SettingsCommands | character_dir_error | 設定画面からの保存 |
| 5.1 | 事実の一覧として保持する | MemoryStore | Memory | 記憶の追加と削除 |
| 5.2 | 起動基盤の記憶場所を使う | MemoryStore | PathCatalog | 記憶の追加と削除 |
| 5.3 | 読み込み前にバックアップ復元 | MemoryStore | JsonStore restore | 記憶の追加と削除 |
| 5.4 | 読めなければ空一覧 | MemoryStore | load | 記憶の追加と削除 |
| 5.5 | 解釈不能なら隔離して空一覧 | MemoryStore | JsonStore quarantine | 記憶の追加と削除 |
| 5.6 | 30 件を超えたら先頭 30 件 | MemoryStore | load | 記憶の追加と削除 |
| 5.7 | 不正な事実を一覧から外す | MemoryStore | load | 記憶の追加と削除 |
| 5.8 | 読み込み結果を書き戻さない | MemoryStore | load | 記憶の追加と削除 |
| 5.9 | 30 件なら追加を拒否する | MemoryStore | add | 記憶の追加と削除 |
| 5.10 | 空の事実を拒否する | MemoryStore | validate_fact | 記憶の追加と削除 |
| 5.11 | 200 文字超を拒否する | MemoryStore | validate_fact | 記憶の追加と削除 |
| 5.12 | 追加成功で保存し一覧を返す | MemoryStore, SettingsCommands | add_memory | 記憶の追加と削除 |
| 5.13 | 位置一致または文言一致で削除 | MemoryStore | delete | 記憶の追加と削除 |
| 5.14 | 無い記憶の削除を拒否する | MemoryStore | delete | 記憶の追加と削除 |
| 5.15 | 削除成功で保存し一覧を返す | MemoryStore, SettingsCommands | delete_memory | 記憶の追加と削除 |
| 5.16 | 同じ文言の重複追加を許す | MemoryStore | add | 記憶の追加と削除 |
| 5.17 | 保存失敗時は直前の一覧を保つ | MemoryStore | add, delete | 記憶の追加と削除 |
| 5.18 | 会話全文を記憶へ書かない | MemoryStore | memory.json | 記憶の追加と削除 |
| 6.1 | 現在の設定と記憶を表示する | SettingsScreen, SettingsCommands | get_settings, list_memory | 設定画面からの保存 |
| 6.2 | 音量と倍率を百分率で示す | SettingsScreen | SettingsScreen | 設定画面からの保存 |
| 6.3 | 変更確定で保存する | SettingsScreen | save_settings | 設定画面からの保存 |
| 6.4 | 入力欄の文字数上限 | SettingsScreen | settings.html | 設定画面からの保存 |
| 6.5 | 保存失敗時に表示を戻す | SettingsScreen | save | 設定画面からの保存 |
| 6.6 | 保存成功時に失敗表示を消す | SettingsScreen | save | 設定画面からの保存 |
| 6.7 | 中身のある事実を追加する | SettingsScreen | add_memory | 記憶の追加と削除 |
| 6.8 | 空の事実は追加しない | SettingsScreen | addFact | 記憶の追加と削除 |
| 6.9 | 追加失敗時に入力を戻す | SettingsScreen | addFact | 記憶の追加と削除 |
| 6.10 | 削除成功で一覧を更新する | SettingsScreen | delete_memory | 記憶の追加と削除 |
| 6.11 | 削除失敗時に再操作できる | SettingsScreen | delete_memory | 記憶の追加と削除 |
| 6.12 | 変換中でなければ確定キーで追加 | SettingsScreen | addFact | 記憶の追加と削除 |
| 7.1 | 進行中は後続保存を待たせる | SettingsScreen | enqueue | 設定画面からの保存 |
| 7.2 | 失敗しても後続を止めない | SettingsScreen | enqueue | 設定画面からの保存 |
| 7.3 | 画面の保存操作を同時に走らせない | SettingsScreen | enqueue | 設定画面からの保存 |
| 8.1 | 起動基盤の場所と手順を使う | SettingsStore, MemoryStore | JsonStore | 設定の読み込み |
| 8.2 | 窓と立ち絵描画は character-shell | SettingsCommands | 境界 | 設定画面からの保存 |
| 8.3 | 発話判定と会話利用は voice-conversation | MemoryStore, SettingsStore | 境界 | 記憶の追加と削除 |
| 8.4 | 会話からの追加は記憶規則で保存 | MemoryStore | add | 記憶の追加と削除 |
| 8.5 | 会話フェーズと窓枠と配置を変えない | 全コンポーネント | 境界 | なし |
| 8.6 | Shared の settings と memory だけを持つ | SettingsStore, MemoryStore, SettingsCommands | Shared | 設定の読み込み |
| 8.7 | 自身の IPC を詳述し正本表は持たない | SettingsCommands | 境界 | なし |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| SettingsStore | Persistence | 設定の既定、検証、読み書きを持つ | 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 4.7, 4.8, 4.9, 4.10, 4.12, 8.1, 8.3, 8.6 | PathCatalog (P0), JsonStore (P0), CharacterDirKeeper (P0) | Service, State |
| MemoryStore | Persistence | 記憶の一覧、上限、追加、削除を持つ | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 5.13, 5.14, 5.15, 5.16, 5.17, 5.18, 8.1, 8.3, 8.4, 8.6 | PathCatalog (P0), JsonStore (P0) | Service, State |
| CharacterDirKeeper | Validation | 立ち絵フォルダの検証と正規化を保存判断に使う | 1.4, 4.1, 4.3, 4.4, 4.5, 4.6, 4.7, 4.10, 4.11, 4.12 | filesystem (P0) | Service |
| SettingsCommands | IPC | 設定画面と共有状態の橋渡しをする | 3.7, 3.8, 3.9, 4.1, 4.2, 4.11, 4.13, 4.14, 5.12, 5.15, 6.1, 8.2, 8.6, 8.7 | SettingsStore (P0), MemoryStore (P0), CharacterDirKeeper (P0) | API, Event, State |
| SettingsScreen | UI | 設定と記憶の編集と保存直列化を行う | 4.8, 4.11, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12, 7.1, 7.2, 7.3 | SettingsCommands (P0) | API, State |

起動時の読み込みは `lib.rs` の統合点であり、local-runtime の用意のあと SettingsStore と MemoryStore をこの順で呼ぶ。

### Persistence

#### SettingsStore

| Field | Detail |
|-------|--------|
| Intent | 設定の既定値、丸め、読み込み復帰、保存を行う |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 4.7, 4.8, 4.9, 4.10, 4.12, 8.1, 8.3, 8.6 |

**Responsibilities & Constraints**
- 項目は音量、表示倍率、最前面、立ち絵フォルダ、一人称、呼び方
- 既定は 0.85、1.0、最前面オン、フォルダなし、「わたし」、「あなた」
- 欠けた項目は既定で補う
- 読み込み先頭でバックアップ復元を呼ぶ。読めなければ既定。解釈不能なら隔離して既定
- 読み込み時、立ち絵フォルダは trim し、空なら未設定、それ以外は再検証せず残す
- 読み込み時の名前不正は設定全体を既定へ戻す。数値は丸める。書き戻さない
- 保存時は音量 0.0–1.0、倍率 0.6–1.8 に丸め、名前を trim する
- 一人称は 1–24 文字、呼び方は 1–40 文字。文字数は Unicode の文字単位
- 保存する立ち絵フォルダが現在値と同じなら検証せず残す。違うなら検証と正規化を通す
- 会話全文は書かない。pretty JSON で JsonStore へ渡す

**Dependencies**
- Inbound: SettingsCommands、起動時読み込み、voice-conversation の読み出し (P0)
- Outbound: PathCatalog の settings パス (P0), JsonStore (P0), CharacterDirKeeper (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface
```rust
struct Settings {
    volume: f32,
    scale: f32,
    always_on_top: bool,
    character_dir: Option<String>,
    first_person: String,
    address: String,
}

fn load(path: &Path) -> Settings;
fn save(path: &Path, settings: &Settings) -> Result<(), String>;
fn sanitized(self) -> Result<Settings, String>;
fn sanitized_keeping(self, kept: Option<&str>) -> Result<Settings, String>;
```
- Preconditions: path は PathCatalog の設定ファイル。save 前に sanitize 済みであること
- Postconditions: load は常に使える Settings を返す。save 成功時はファイルが新しい内容
- Invariants: 会話全文を持たない。読み込みはファイルを書き換えない

##### State Management
- State model: `voice::Shared.settings` 上の Settings 1 件。型の所有は voice-conversation。本仕様はフィールド `settings` だけを持つ
- Persistence & consistency: 保存成功後に共有状態を置き換える。失敗時は直前値
- Concurrency strategy: 共有状態は排他。画面保存は SettingsScreen が直列化する

**Implementation Notes**
- Integration: 保存成功後は `apply_saved` が窓反映を呼び、`voice::publish_images` 経由で `character-updated` を出す。消費と立ち絵読み込みは character-shell
- Validation: 既存単体テストが範囲丸め、空白の呼び方拒否、同一の使えないフォルダ保持、読み込み時のフォルダ保持と音量丸めを確認する
- Risks: 読み込みで書き戻さないため、ディスク上に範囲外値が残ることがある

#### MemoryStore

| Field | Detail |
|-------|--------|
| Intent | 事実一覧の読み込み、追加、削除、上限を行う |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 5.13, 5.14, 5.15, 5.16, 5.17, 5.18, 8.1, 8.3, 8.4, 8.6 |

**Responsibilities & Constraints**
- 記憶は事実文字列の配列。最大 30 件、1 件は trim 後 1–200 文字
- 読み込み先頭でバックアップ復元を呼ぶ。読めなければ空。解釈不能なら隔離して空
- 読み込み時は先頭 30 件に切り、検証に落ちた事実を外す。書き戻さない
- 追加は 30 件以上なら拒否。重複文言は許す。成功時は trim 済み事実を末尾へ足す
- 削除は位置と文言が一致すればその件、ずれていれば同じ文言を探す
- 保存成功後にだけメモリ上の一覧を差し替える
- 会話全文は書かない。pretty JSON で JsonStore へ渡す

**Dependencies**
- Inbound: SettingsCommands、voice-conversation の追加と読み出し (P0)
- Outbound: PathCatalog の memory パス (P0), JsonStore (P0)
- External: 事実検証規則 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface
```rust
struct Memory {
    facts: Vec<String>,
}

fn load(path: &Path) -> Memory;
fn add(&mut self, fact: String, path: &Path) -> Result<(), String>;
fn delete(&mut self, index: usize, fact: &str, path: &Path) -> Result<(), String>;
fn validate_fact(fact: &str) -> Result<String, String>;
```
- Preconditions: path は PathCatalog の記憶ファイル
- Postconditions: 追加・削除の成功時はファイルとメモリが同じ一覧。失敗時は直前の一覧
- Invariants: 件数は読み込み後 30 以下。会話全文を持たない

##### State Management
- State model: `voice::Shared.memory` 上の Memory 1 件。型の所有は voice-conversation。本仕様はフィールド `memory` だけを持つ
- Persistence & consistency: 先に保存し、成功したらメモリを置き換える
- Concurrency strategy: 記憶ロックで追加と削除を直列化する。会話経路も同じロックを使う

**Implementation Notes**
- Integration: 発話判定は voice-conversation。本コンポーネントは判定後の追加だけを受ける
- Validation: 既存単体テストが、一覧がずれたあとの文言削除を確認する
- Risks: 読み込みで不正事実を外しても、次の保存までディスクに残る

### Validation

#### CharacterDirKeeper

| Field | Detail |
|-------|--------|
| Intent | 立ち絵フォルダを検証し、保存してよい正規化パスを決める |
| Requirements | 1.4, 4.1, 4.3, 4.4, 4.5, 4.6, 4.7, 4.10, 4.11, 4.12 |

**Responsibilities & Constraints**
- 正規化できない場所は読めないとして拒否する
- ディレクトリでなければ拒否する
- `idle.png` と `talk.png` がフォルダ配下にあり、読めて、PNG 署名を持ち、各 8,000,000 バイト以下であること
- フォルダ外を指すファイルは拒否する
- 成功時だけ正規化パスを返す
- 画像バイトの読み込みと data URL 化は行わない
- 設定画面向けに、現在のフォルダ検証エラーまたは問題なしを返す。未設定と問題なしは `null`

**Dependencies**
- Inbound: SettingsStore の保存検証、SettingsCommands の選択と表示 (P0)
- External: 利用者のファイルシステム (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn validate_character_dir(dir: &Path) -> Result<(), String>;
```
- Preconditions: 保存候補または表示中のフォルダパス
- Postconditions: 成功時は保存可能なフォルダ。失敗時は日本語の理由
- Invariants: 読むファイル名は `idle.png` と `talk.png` だけ

**Implementation Notes**
- Integration: 同じ検証を character-shell の画像読み込みも使う。本仕様は保存判断と設定画面表示に使う
- Validation: 既存単体テストが、両方の PNG があるフォルダの受理と、欠落時の拒否を確認する
- Risks: 読み込み時に残した使えないパスは、表示時の再検証で理由を出す

### IPC

#### SettingsCommands

| Field | Detail |
|-------|--------|
| Intent | 設定画面と会話・窓が使う設定・記憶操作を IPC で公開する |
| Requirements | 3.7, 3.8, 3.9, 4.1, 4.2, 4.11, 4.13, 4.14, 5.12, 5.15, 6.1, 8.2, 8.6, 8.7 |

**Responsibilities & Constraints**
- 現在の設定、記憶一覧を返す
- 設定保存は現在の立ち絵フォルダを保持条件にして検証し、成功時だけ共有状態を更新する
- フォルダ選択は取り消しなら `null` を返し、選択時は常に検証して保存する
- 記憶の追加と削除は更新後の一覧を返す
- 立ち絵フォルダの検証エラーを返す。問題なしと未設定は `null`
- `save_settings` と、選択できた `pick_character_dir` の保存成功後に `apply_saved` を呼ぶ
- `apply_saved` は character-shell の窓反映を呼び、共有状態の `settings` を置き換え、`voice::publish_images` 経由で `character-updated` を出す
- 窓の生成と開閉、窓反映の意味、立ち絵の読み込みは持たない
- IPC コマンド所有の正本表は character-shell。本コンポーネントは上記コマンドの入出力だけを詳述する

**Dependencies**
- Inbound: SettingsScreen (P0)
- Outbound: SettingsStore (P0), MemoryStore (P0), CharacterDirKeeper (P0), character-shell の窓反映 (P0), `voice::publish_images` (P0)

**Contracts**: Service [ ] / API [x] / Event [x] / Batch [ ] / State [x]

##### API Contract
| Method | Endpoint | Request | Response | Errors |
|--------|----------|---------|----------|--------|
| invoke | get_settings | なし | Settings | なし |
| invoke | save_settings | Settings | 保存後の Settings | 検証失敗、保存失敗 |
| invoke | pick_character_dir | なし | `Settings \| null`。取り消しは `null` | 検証失敗、保存失敗 |
| invoke | character_dir_error | なし | `string \| null`。問題なしは `null` | 実行失敗 |
| invoke | list_memory | なし | 事実の配列 | なし |
| invoke | add_memory | fact | 更新後の配列 | 上限、事実不正、保存失敗 |
| invoke | delete_memory | index, fact | 更新後の配列 | 対象なし、保存失敗 |

##### Event Contract
- Published events: 保存成功後の `character-updated`。発生は `voice::publish_images`
- Subscribed events: なし
- Ordering / delivery guarantees: `save_settings` と選択できた `pick_character_dir` の保存成功後に出す。取り消しと保存失敗では出さない
- Consumers: character-shell。本仕様は立ち絵を読み込まない

##### State Management
- State model: `voice::Shared` 上の `settings` と `memory`。型の所有は voice-conversation
- Persistence & consistency: 保存成功後に共有状態を更新する
- Concurrency strategy: 記憶操作は memory ロック。設定保存は検証後に settings を置き換える

**Implementation Notes**
- Integration: 保存成功後の窓反映呼び出しと `character-updated` の消費は character-shell。反映の意味と画像読み込みは本仕様が持たない
- Validation: 画面は snake_case の Settings 型で受け渡す。`pick_character_dir` は `Settings | null`、`character_dir_error` は `string | null`
- Risks: 設定保存は保持フォルダの読み取り後にロックを外して保存する。画面側の直列化が連続操作の取り違えを防ぐ

### UI

#### SettingsScreen

| Field | Detail |
|-------|--------|
| Intent | 設定画面で値を編集し、保存操作を直列化する |
| Requirements | 4.8, 4.11, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12, 7.1, 7.2, 7.3 |

**Responsibilities & Constraints**
- 開始時に設定と記憶一覧を表示する
- 音量と倍率は百分率で示し、保存時は 0–1 と 0.6–1.8 に戻す
- 音量、倍率、最前面、一人称、呼び方は変更確定で保存する
- 入力上限は一人称 24、呼び方 40、事実 200
- 保存失敗時、その項目が続けて編集されていなければ表示を戻す
- 成功時は失敗表示を消し、保存後の値を示す
- 事実追加は trim 後が空なら何もしない。失敗時は入力欄が空なら文言を戻す
- 削除失敗時は再度押せるようにする
- 確定キーは変換中でなければ追加する
- 立ち絵フォルダは未設定なら同梱、検証失敗なら場所と理由と同梱表示中を示す
- 同梱へ戻す操作はフォルダを未設定として保存する
- 保存、選択、記憶操作は一本の待ち行列で直列化し、失敗しても後続を止めない
- 閉じる操作は持たない

**Dependencies**
- Inbound: 利用者の設定画面操作 (P0)
- Outbound: SettingsCommands (P0)

**Contracts**: Service [ ] / API [x] / Event [ ] / Batch [ ] / State [x]

##### API Contract
SettingsScreen は SettingsCommands の API を呼ぶ。独自の永続化は持たない。

##### State Management
- State model: 画面上の入力値、項目ごとの編集回数、保存待ち行列
- Persistence & consistency: 正は Rust 側。画面は成功結果で表示を揃える
- Concurrency strategy: 待ち行列で同時保存を防ぐ

**Implementation Notes**
- Integration: 設定窓の枠、入力欄の見た目配置、閉じる操作は character-shell
- Validation: 画面上限はサーバ側の文字数制限と揃える
- Risks: フォルダ選択成功直後はパスだけを出し、検証失敗の併記は再表示時の確認に任せる現行挙動を維持する

## Data Models

### Domain Model
- Settings: 利用者が残す表示と会話の前提。1 アプリに 1 件
- CharacterDir: 立ち絵フォルダ。未設定または正規化済みパス
- Memory: 事実の順序付き一覧
- Fact: 1 件の覚える文言

不変条件:
- 会話全文は Settings にも Memory にも入れない
- 新規保存する CharacterDir は検証済み
- Memory の件数は読み込み後および追加成功後に 30 以下
- Fact は追加時 trim 後 1–200 文字

### Logical Data Model

**Structure Definition**:
- Settings 1 に対し CharacterDir は 0..1
- Memory 1 に対し Fact は 0..30
- Fact に識別子はなく、位置と文言で削除する

**Consistency & Integrity**:
- 設定保存と記憶保存はそれぞれ独立したファイル
- 記憶の追加・削除は保存成功までメモリを変えない
- 設定の読み込み失敗は Settings 全体の既定復帰。記憶の読み込み失敗は空一覧

### Physical Data Model
ファイル配置のみ。データベースは使わない。場所は local-runtime の PathCatalog に従う。

| 場所 | 役割 |
|------|------|
| `<root>/settings.json` | 設定。pretty JSON |
| `<root>/memory.json` | 記憶。`facts` 配列の pretty JSON |
| `settings.json.tmp` / `settings.json.bak` / `settings.json.bad` | 設定 JSON の一時、バックアップ、隔離。実装は `with_extension` に `json.tmp` / `json.bak` / `json.bad` を渡す。手順の正本は local-runtime |
| `memory.json.tmp` / `memory.json.bak` / `memory.json.bad` | 記憶 JSON の一時、バックアップ、隔離。手順の正本は local-runtime |

設定の物理項目:

| 項目 | 型 | 既定 |
|------|----|------|
| volume | 数値 | 0.85 |
| scale | 数値 | 1.0 |
| always_on_top | 真偽 | true |
| character_dir | 文字列または空 | 空 |
| first_person | 文字列 | わたし |
| address | 文字列 | あなた |

記憶の物理項目:

| 項目 | 型 | 既定 |
|------|----|------|
| facts | 文字列配列 | 空配列。項目欠落は解釈失敗 |

### Data Contracts & Integration

**API Data Transfer**
- 設定は snake_case の JSON オブジェクト
- `pick_character_dir` は `Settings | null`。取り消しは `null`
- `character_dir_error` は `string | null`。問題なしは `null`
- 記憶一覧は文字列配列
- エラーは日本語文字列
- IPC コマンド所有の正本表は character-shell。本仕様は自身のコマンドだけを詳述する

**Cross-Service Data Management**
- `voice::Shared` の型所有は voice-conversation。本仕様はフィールド `settings` と `memory` だけを持つ
- character-shell は保存済みの倍率、最前面、立ち絵フォルダを読む。保存成功後の窓反映と `character-updated` を消費する
- voice-conversation は音量、一人称、呼び方、記憶一覧を読み、判定後の事実追加を MemoryStore へ渡す

## Error Handling

### Error Strategy
読み込み失敗は会話を止めず既定または空一覧へ戻す。保存失敗は直前の値を残し、日本語で知らせる。利用者向け文言は既存の日本語を維持する。

### Error Categories and Responses
**読み込み**:
- 設定ファイルが読めない: 既定の設定で続行
- 設定を解釈できない: 隔離して既定の設定で続行
- 読み込んだ名前が不正: 設定全体を既定へ戻す
- 記憶ファイルが読めない: 空一覧で続行
- 記憶を解釈できない: 隔離して空一覧で続行

**設定保存**:
- 一人称不正: 「一人称は1文字から24文字にしてください」
- 呼び方不正: 「呼び方は1文字から40文字にしてください」
- 立ち絵フォルダ不正: 「フォルダを読めません」「フォルダを選んでください」「idle.png がありません」など検証理由
- 保存失敗: 呼び出し側へ文字列エラー。共有状態は直前のまま

**記憶**:
- 30 件: 「記憶は30件までです」
- 空: 「空の記憶は追加できません」
- 200 文字超: 「記憶は200文字までです」
- 削除対象なし: 「その記憶はありません」
- 保存失敗: 直前の一覧を保つ

**設定画面**:
- 失敗理由を状態表示へ出す
- 保存失敗時は未編集の項目を直前表示へ戻す
- 立ち絵フォルダの検証失敗は、場所と理由と同梱表示中である旨を出す

### Monitoring
専用の監視基盤は持たない。保存失敗は設定画面または会話側の既存表示へ出す現行どおりとする。

## Testing Strategy

既存の `src-tauri` 単体テストを、as-is 契約の確認に使う。新規テスト追加は本仕様の実装対象にしない。フロントに自動テストはないため、画面契約は現行コードの確認で固定する。

### Unit Tests
- SettingsStore: 範囲外の音量と倍率を丸め、空白の呼び方を拒否する（3.1, 3.2, 3.5）
- SettingsStore: 使えないフォルダは同一なら残し、保持条件が無ければ拒否する（4.9, 4.10）
- SettingsStore: 読み込み時に使えないフォルダを残し、音量を丸める（2.5, 2.8）
- MemoryStore: 一覧がずれたあとでも文言で削除できる（5.13, 5.14）
- CharacterDirKeeper: 両方の PNG があるフォルダを受理し、欠落を拒否する（4.5）

### Integration Tests
- 起動後に PathCatalog の settings.json と memory.json から読む（2.1, 5.2, 8.1）
- 設定保存が JsonStore 経由で同じ場所へ書ける（3.7, 8.1）
- 会話側の追加依頼が MemoryStore の上限と文字数で拒否または保存される（8.4, 5.9, 5.11）

### E2E
- 設定画面で音量を変え、再表示で保存値が百分率で出る（6.2, 6.3, 6.6）
- 設定画面で事実を追加・削除し、一覧が更新される（6.7, 6.10）
- 使えない立ち絵フォルダが残っているとき、設定画面が理由と同梱表示中を出す（4.11）

### Performance
- 新しい性能目標は置かない。画面の保存直列化と記憶ロックの現行分担を維持する

## Security Considerations
- 立ち絵パスは正規化と配下チェックを通した値だけを新規保存する
- 会話全文を設定ファイルと記憶ファイルへ残さない
- 公開文書に秘密値や実ユーザーディレクトリを書かない
- 設定画面は子プロセスを直接起動しない

## Supporting References
- 調査の詳細は `research.md`
- JSON の置換・復元・隔離手順の正本は local-runtime の JsonStore
- IPC コマンド所有の正本表は character-shell
- `voice::Shared` 型の所有は voice-conversation
- 立ち絵検証の実行は `src-tauri/src/character.rs`
- 事実の文字数検証は `src-tauri/src/speech.rs` の `validate_fact`
- 保存成功後の `character-updated` 発生は `src-tauri/src/voice.rs` の `publish_images`
- 継ぎ目関数: `apply_saved` は設定保存成功後の `src-tauri/src/lib.rs` 継ぎ目。`publish_images` はその中で `character-updated` を出す実装。`current_images` は `character_images` の実装補助で、所有は character-shell の立ち絵契約側
