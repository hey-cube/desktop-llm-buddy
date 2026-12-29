# Design Document: character-shell

## Overview

**Purpose**: 本機能は、desktop-llm-buddy のキャラクター窓と設定窓について、生成、見た目、立ち絵、操作の受け口、状態表示を現行実装どおり提供する。
**Users**: 利用者はデスクトップ上のキャラクターに話しかけ、状態を見て操作し、設定窓を開く。後続仕様の担当者は、操作入力と表示状態の受け渡しを前提に会話を扱う。
**Impact**: 既存の窓と表示の挙動を変えず、as-is の契約として固定する。アプリケーションのソースは変更しない。

### Goals
- キャラクター窓の生成、透明、枠なし、ドラッグ、倍率と最前面の反映を現行どおり固定する
- 立ち絵の読み込み、検証失敗時の同梱フォールバック、待機と発話の切替を現行どおり固定する
- フェーズ名、キャプション、話すボタン、Space、古い表示状態の破棄を現行どおり固定する
- 設定窓の開閉、枠、入力欄配置を現行どおり固定する
- 会話の中身の状態遷移と設定値の検証は隣接仕様に残す

### Non-Goals
- 設定項目の意味、既定値、検証、保存、設定画面での編集操作
- 記憶の件数上限、文字数、編集の保存規則
- 会話フェーズの内部遷移、録音、認識、返事生成、読み上げ
- アプリデータ配置、実行時パスの決定、JSON 保存手順
- 依存更新、他 OS 対応、新しい画面やチャットログ

## Boundary Commitments

### This Spec Owns
- キャラクター窓の生成、透明、枠なし、大きさ変更不可、中央配置、背景の透明化
- 保存済みの倍率と最前面の窓への反映。設定窓が開いている間の最前面解除と、閉じたあとの復帰
- 立ち絵と状態名からのドラッグ移動
- 検証を通した立ち絵フォルダ、または同梱資源からの待機画像と発話画像の読み込みと data URL 化
- 発話中は発話画像、それ以外は待機画像を出す切替
- 表示状態の取得と購読、フェーズ名、キャプション、話すボタン文言の描画、小さい `seq` の破棄
- 「話す」と本文フォーカス時の Space による会話トグル呼び出し
- 設定窓の開閉、枠、大きさ、最前面、閉じる操作、入力欄の配置
- 本番 CSP と、キャラクター窓・設定窓のドラッグ開始および閉じる権限
- IPC コマンド一覧の正本（ShellBridge）。`lib.rs` の `generate_handler` に登録される 11 コマンドの列挙
- `open_settings` と `character_images` の処理。立ち絵ペイロード（`idle` / `talk` の data URL）の契約
- `buddy_state` と `toggle_talk` の登録と転送
- 設定保存成功後の窓反映と、`character-updated` の購読・立ち絵再読込

### Out of Boundary
- 倍率、最前面、立ち絵フォルダの値の範囲、既定、検証、保存（settings-memory）
- 設定画面での編集、百分率表示、失敗時の表示復帰、保存直列化、立ち絵フォルダの選択と失敗理由の表示（settings-memory）
- 立ち絵フォルダを保存してよいかの判断（settings-memory）。本仕様は読み込み時に同じ検証を使い、失敗時は同梱へ落ちる
- `get_settings`、`save_settings`、`character_dir_error`、`list_memory`、`add_memory`、`delete_memory`、`pick_character_dir` の処理（settings-memory）
- 会話フェーズの遷移、キャプション文言の発生、`BuddyView` の中身、`toggle_talk` の内部処理（voice-conversation）
- `voice::Shared` の型とフィールド。型の正は voice-conversation
- 設定保存成功後の `character-updated` 発生継ぎ目（`lib.rs` の `apply_saved` → `voice.rs` の `publish_images`）。本仕様は購読して立ち絵を読み直す。`character_images` の実装補助は `voice.rs` の `current_images`
- アプリデータ配置、実行時ルート解決、サイドカー位置（local-runtime）
- 会話全文の永続化、新しい画面

### Allowed Dependencies
- local-runtime。本仕様はアプリデータ配置も実行時パス解決も持たない。既定の同梱立ち絵は使ってよい
- settings-memory が保持する保存済みの `scale`、`always_on_top`、`character_dir`
- settings-memory が保存判断に使う立ち絵フォルダ検証。本仕様は読み込み時に同じ条件を使う
- voice-conversation が出す表示契約（領域型 `BuddyView` の `phase`、`caption`、`seq`）と、会話トグルの呼び出し口
- 同梱の `assets/default/idle.png` と `talk.png`
- Tauri 2 の窓、IPC、イベント、CSP、capabilities
- 隣接仕様からの利用: voice-conversation は操作入力と状態表示の受け口を使う。実行時の相互利用は現行どおり許容する

### Revalidation Triggers
- キャラクター窓または設定窓の生成条件、大きさ、透明、枠、最前面方針の変更
- 倍率の掛け方、設定窓の有無による最前面切替、閉じたあとの復帰の変更
- 立ち絵の読み込み元、検証失敗時のフォールバック、data URL 化、待機と発話の切替の変更
- 表示状態の形、`seq` の破棄条件、フェーズ名とボタン文言の変更
- Space と話すボタンの呼び出し条件の変更
- 設定窓の開閉手順、入力欄配置、閉じる操作の変更
- 本番 CSP、capabilities、IPC コマンド一覧、表示用 IPC とイベント名の変更
- 設定保存成功後の窓反映、または `apply_saved` → `voice::publish_images` による立ち絵更新通知の変更
- settings-memory が `scale`、`always_on_top`、`character_dir` の意味や形を変えたとき
- voice-conversation が `BuddyView` または `toggle_talk` の意味を変えたとき

## Architecture

### Existing Architecture Analysis
現行アプリは Tauri 2 のデスクトップ構成で、窓の生成と IPC は Rust 側、描画と入力は薄い Webview にある。キャラクター窓は設定ファイルから起動し、設定窓は操作時に作る。立ち絵は検証済みパスまたは同梱資源を data URL にして渡す。会話側は表示状態をイベントで送り、設定保存が成功すると `apply_saved` が窓反映のあと `voice::publish_images` で `character-updated` を出す。本仕様はその通知を購読して立ち絵を読み直す。

守るべき既存境界:
- フロントは表示と入力に留め、子プロセスを直接起動しない
- 立ち絵パスは正規化と配下チェックを通してから読む
- 本番 CSP は自己ソースと IPC に限る
- 会話フェーズ機械を迂回して UI から会話処理を始めない

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    SettingsMem[settings-memory]
    Voice[voice-conversation]
    Bundled[Bundled portraits]
    Host[Character window host]
    Images[Character image loader]
    View[Character view]
    SettingsHost[Settings window host]
    Chrome[Settings chrome]
    Bridge[Shell bridge]

    SettingsMem --> Host
    SettingsMem --> Images
    Bundled --> Images
    Host --> View
    Images --> Bridge
    Bridge --> View
    Voice --> Bridge
    View --> Bridge
    Bridge --> Voice
    View --> SettingsHost
    SettingsHost --> Chrome
    SettingsHost --> Host
    SettingsMem --> SettingsHost
```

**Architecture Integration**:
- Selected pattern: 既存の二窓＋薄い表示層。新規層は足さない
- Domain/feature boundaries: 本仕様は窓と表示。設定の意味、会話手順、起動基盤は隣接仕様
- Existing patterns preserved: `character` / `settings` の窓 label、snake_case の IPC、`buddy-state` と `character-updated`
- New components rationale: 新規実装はしない。文書上のコンポーネントは現行責務の固定
- Steering compliance: フロントは表示と入力、立ち絵は検証済みパス、CSP は現行設定

**Dependency direction**: settings-memory の保存値 / voice-conversation の表示契約（`BuddyView`）と会話トグル契約 / 同梱資源 → CharacterImageLoader / CharacterWindowHost → ShellBridge → CharacterView。本仕様は voice-conversation の表示契約と `toggle_talk` 契約を消費する。実行時の相互利用は現行どおり許容する。`BuddyView` または `toggle_talk` の意味が変わったら本仕様を再検証する。設定窓は CharacterView の操作から SettingsWindowHost へ進む。本仕様から設定の検証や会話フェーズへは書き込まない。アプリデータ配置と実行時パス解決は local-runtime に委ね、既定の同梱立ち絵は使ってよい。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Frontend / CLI | TypeScript 5.9、Vite 7、二画面の Webview | 描画、操作、設定窓の閉じる | UI フレームワークなし |
| Backend / Services | Rust 2021、Tauri 2 | 窓生成、立ち絵読み込み、表示用 IPC | 既存 `src-tauri` |
| Data / Storage | 同梱 PNG、保存済み立ち絵フォルダ | 待機画像と発話画像 | フォルダの値は settings-memory |
| Messaging / Events | Tauri コマンドとイベント | IPC 一覧の正本、表示状態、立ち絵、会話トグル、設定窓 | フィールドは snake_case。11 コマンドの処理所有は ShellBridge の一覧 |
| Infrastructure / Runtime | Windows 11、Webview2 | 透明窓と二窓 | 対象 OS は現行どおり Windows |

## File Structure Plan

本仕様は既存ファイルの責務を固定する。アプリケーションソースの追加・変更はしない。

### Directory Structure
```
index.html                      # キャラクター窓の配置
settings.html                   # 設定窓の入力欄配置と閉じる。編集契約は所有しない
src/
├── character.ts                # 描画、購読、話す、設定を開く
├── character.css               # キャラクター窓の見た目
├── settings.ts                 # 閉じる操作。編集と保存は所有しない
├── settings.css                # 設定窓の見た目
└── types.ts                    # 表示状態と立ち絵の IPC 型。設定型は隣接
src-tauri/
├── src/
│   ├── lib.rs                  # 窓生成、倍率と最前面、設定窓、IPC 登録。一覧の正本は本仕様
│   ├── character.rs            # 立ち絵読み込みと data URL。保存判断は所有しない
│   └── voice.rs                # 表示状態の発生、会話トグル、`Shared` 型。本仕様は消費だけ
├── tauri.conf.json             # キャラクター窓と本番 CSP
└── capabilities/default.json   # 二窓の権限
assets/default/
├── idle.png                    # 同梱の待機画像
└── talk.png                    # 同梱の発話画像
vite.config.ts                  # 二画面の入口
```

### Modified Files
- なし。as-is 文書化のため、上記ファイルは現行責務の参照先である

各ファイルの責務:
- `index.html` — CharacterView の配置。ドラッグ領域、話す、設定
- `settings.html` — SettingsChrome の欄配置と閉じるボタン
- `character.ts` — CharacterView
- `character.css` — 透明背景、キャプション、ボタンの見た目
- `settings.ts` — 閉じる操作だけ。編集は settings-memory
- `settings.css` — 設定窓の見た目
- `types.ts` — フロント型 `BuddyState`（`BuddyView` と同じ `phase`、`caption`、`seq`）と `CharacterImages`
- `lib.rs` — CharacterWindowHost、SettingsWindowHost、ShellBridge。`generate_handler` の 11 コマンド登録。処理所有は一覧どおり分かれる
- `character.rs` — CharacterImageLoader
- `voice.rs` — 表示状態の発生源と `voice::Shared` 型。本仕様は購読と取得だけ。`Shared` フィールドは所有しない
- `tauri.conf.json` — キャラクター窓の初期設定と CSP
- `capabilities/default.json` — ドラッグ開始と閉じる
- `assets/default/` — 同梱立ち絵
- `vite.config.ts` — `index.html` と `settings.html` の入口

## System Flows

### 起動時のキャラクター窓

```mermaid
sequenceDiagram
    participant Boot as App start
    participant Host as Character window host
    participant View as Character view
    participant Bridge as Shell bridge
    participant Images as Character image loader

    Boot->>Host: create character window
    Boot->>Host: apply saved scale and always on top
    Boot->>Host: set transparent background
    View->>Bridge: load images and current state
    Bridge->>Images: read verified or bundled portraits
    Images-->>View: idle and talk data URLs
    Bridge-->>View: phase caption seq
    View->>View: paint figure status caption talk label
```

起動直後、表示状態が届く前の状態名は「待機」である。設定の読み込み自体は隣接仕様が起動時に済ませている。

### 表示状態の更新

```mermaid
sequenceDiagram
    participant Voice as voice-conversation
    participant View as Character view

    Voice->>View: buddy-state phase caption seq
    alt seq older than painted
        View->>View: discard
    else seq current or newer
        View->>View: paint status caption talk label
        View->>View: speaking uses talk otherwise idle
    end
```

フェーズの進め方とキャプション文言は本フローに含めない。

### 設定窓の開閉

```mermaid
sequenceDiagram
    participant View as Character view
    participant Host as Settings window host
    participant Char as Character window host

    View->>Host: open settings
    Host->>Char: drop always on top
    alt settings already open
        Host->>Host: show unminimize focus
    else create window
        Host->>Host: build settings window
        alt build failed
            Host->>Char: restore saved always on top
        end
    end
    Host->>Host: on destroyed restore scale and always on top
```

設定窓を開いている間に保存が成功しても、最前面の反映は設定窓の有無を見て決める。

### 立ち絵の読み込み

```mermaid
flowchart TD
    Start[Load portraits] --> HasDir{character dir set}
    HasDir -->|no| Bundled[Use bundled idle and talk]
    HasDir -->|yes| Validate{Folder validates and files read}
    Validate -->|yes| Custom[Use folder idle and talk]
    Validate -->|no| Bundled
    Custom --> Encode[Encode PNG data URLs]
    Bundled --> Encode
```

検証条件の本体は settings-memory と共有する。本フローは読み込み時の利用と同梱フォールバックだけを持つ。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 起動時に透明で枠のない窓を中央へ出す | CharacterWindowHost | character window | 起動時のキャラクター窓 |
| 1.2 | 大きさを変えられない | CharacterWindowHost | character window | 起動時のキャラクター窓 |
| 1.3 | 背景を透明にする | CharacterWindowHost | background color | 起動時のキャラクター窓 |
| 1.4 | 立ち絵、状態名、キャプション、話す、設定を置く | CharacterView | index.html | 起動時のキャラクター窓 |
| 1.5 | キャプション以外の文字選択を抑える | CharacterView | character.css | 起動時のキャラクター窓 |
| 1.6 | キャプションを選択できる | CharacterView | character.css | 起動時のキャラクター窓 |
| 1.7 | 立ち絵または状態名で窓を移動する | CharacterView, CharacterWindowHost | drag region | 起動時のキャラクター窓 |
| 1.8 | 状態未着時は待機を示す | CharacterView | index.html | 起動時のキャラクター窓 |
| 2.1 | 倍率を掛けた大きさにする | CharacterWindowHost | apply_window | 起動時のキャラクター窓 |
| 2.2 | 基準は幅 320、高さ 460 | CharacterWindowHost | character window | 起動時のキャラクター窓 |
| 2.3 | 最前面オンかつ設定窓なしなら最前面 | CharacterWindowHost | apply_window | 起動時のキャラクター窓 |
| 2.4 | 最前面オフかつ設定窓なしなら最前面にしない | CharacterWindowHost | apply_window | 起動時のキャラクター窓 |
| 2.5 | 設定窓がある間は最前面を外す | CharacterWindowHost, SettingsWindowHost | apply_window | 設定窓の開閉 |
| 2.6 | 設定窓が閉じたら最前面を戻す | SettingsWindowHost | restore | 設定窓の開閉 |
| 2.7 | 倍率と最前面の値は持たない | CharacterWindowHost | 境界 | 起動時のキャラクター窓 |
| 3.1 | フォルダ未設定なら同梱を使う | CharacterImageLoader | images | 立ち絵の読み込み |
| 3.2 | 検証成功ならフォルダの画像を使う | CharacterImageLoader | load_dir | 立ち絵の読み込み |
| 3.3 | 検証失敗なら同梱を出す | CharacterImageLoader | images | 立ち絵の読み込み |
| 3.4 | 検証済みの待機と発話だけ読む | CharacterImageLoader | contained_file | 立ち絵の読み込み |
| 3.5 | 発話中は発話画像 | CharacterView | paint | 表示状態の更新 |
| 3.6 | 発話中以外は待機画像 | CharacterView | paint | 表示状態の更新 |
| 3.7 | 立ち絵更新で読み直して描く | CharacterView, CharacterImageLoader | character-updated | 立ち絵の読み込み |
| 3.8 | 重なった読み込みは後勝ち | CharacterView | loadImages | 立ち絵の読み込み |
| 3.9 | フォルダ選択と保存は持たない | CharacterImageLoader | 境界 | 立ち絵の読み込み |
| 4.1 | 開始時に現在状態を描く | CharacterView, ShellBridge | buddy_state | 起動時のキャラクター窓 |
| 4.2 | 更新を受けて描き直す | CharacterView | buddy-state | 表示状態の更新 |
| 4.3 | フェーズ名を日本語で出す | CharacterView | statusLabel | 表示状態の更新 |
| 4.4 | 話すボタン文言をフェーズで変える | CharacterView | talkLabel | 表示状態の更新 |
| 4.5 | 空キャプションは背景を出さない | CharacterView | caption empty | 表示状態の更新 |
| 4.6 | 長いキャプションは欄内で縦に読む | CharacterView | caption overflow | 表示状態の更新 |
| 4.7 | 小さい seq を捨てる | CharacterView | remember | 表示状態の更新 |
| 4.8 | 遷移と文言発生は持たない | CharacterView | 境界 | 表示状態の更新 |
| 5.1 | 話すボタンで会話トグルを呼ぶ | CharacterView, ShellBridge | toggle_talk | なし |
| 5.2 | 本文フォーカスの Space で会話トグル | CharacterView, ShellBridge | toggle_talk | なし |
| 5.3 | 会話トグルの内部は持たない | ShellBridge | 境界 | なし |
| 5.4 | 子プロセスを直接起動しない | CharacterView | 境界 | なし |
| 6.1 | 設定ボタンで設定窓を開く | CharacterView, SettingsWindowHost | open_settings | 設定窓の開閉 |
| 6.2 | 開く前にキャラクターの最前面を外す | SettingsWindowHost | open_settings | 設定窓の開閉 |
| 6.3 | 既存の設定窓を再表示する | SettingsWindowHost | show_settings | 設定窓の開閉 |
| 6.4 | 新規設定窓の枠と属性 | SettingsWindowHost | settings window | 設定窓の開閉 |
| 6.5 | 設定窓の初期大きさと下限 | SettingsWindowHost | settings window | 設定窓の開閉 |
| 6.6 | 作成失敗時は最前面を戻して知らせる | SettingsWindowHost | open_settings | 設定窓の開閉 |
| 6.7 | 閉じるで設定窓を閉じる | SettingsChrome | destroy | 設定窓の開閉 |
| 6.8 | 閉じたら大きさと最前面を戻す | SettingsWindowHost | restore | 設定窓の開閉 |
| 6.9 | 入力値の検証と保存は持たない | SettingsChrome | 境界 | 設定窓の開閉 |
| 7.1 | 設定窓の欄を置く | SettingsChrome | settings.html | なし |
| 7.2 | 音量と大きさをつまみと数値で置く | SettingsChrome | settings.html | なし |
| 7.3 | 立ち絵欄の配置 | SettingsChrome | settings.html | なし |
| 7.4 | 記憶欄の配置 | SettingsChrome | settings.html | なし |
| 7.5 | 編集と保存操作は持たない | SettingsChrome | 境界 | なし |
| 8.1 | 本番読み込みを自己ソースと IPC に限る | ShellBridge | CSP | なし |
| 8.2 | ドラッグ開始と閉じるを許す | ShellBridge | capabilities | なし |
| 8.3 | 保存成功後に窓と立ち絵を更新する | CharacterWindowHost, CharacterView | apply_saved | 設定窓の開閉 |
| 8.4 | 配置と実行時パスは local-runtime | CharacterImageLoader | 境界 | なし |
| 8.5 | 検証と編集は settings-memory | SettingsChrome | 境界 | なし |
| 8.6 | 会話手順は voice-conversation | ShellBridge | 境界 | 表示状態の更新 |
| 8.7 | 隣接領域を変更しない | 全コンポーネント | 境界 | なし |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| CharacterWindowHost | Window | キャラクター窓の生成と倍率・最前面を持つ | 1.1, 1.2, 1.3, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 8.3 | settings-memory の保存値 (P0) | State |
| CharacterImageLoader | Assets | 検証済みまたは同梱の立ち絵を data URL にする | 3.1, 3.2, 3.3, 3.4, 3.7, 3.9, 8.4 | 同梱 PNG (P0), character_dir (P0) | Service |
| CharacterView | UI | 描画、購読、話す、設定を開く | 1.4, 1.5, 1.6, 1.7, 1.8, 3.5, 3.6, 3.7, 3.8, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 5.1, 5.2, 5.4, 6.1, 8.3 | ShellBridge (P0) | Event, State |
| SettingsWindowHost | Window | 設定窓の開閉と枠を持つ | 2.5, 2.6, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.8 | CharacterWindowHost (P0) | Service, State |
| SettingsChrome | UI | 設定窓の欄配置と閉じるを持つ | 6.7, 6.9, 7.1, 7.2, 7.3, 7.4, 7.5, 8.5 | SettingsWindowHost (P0) | State |
| ShellBridge | IPC | IPC 一覧の正本、表示用コマンド、イベント購読、CSP、権限を持つ | 4.1, 5.1, 5.2, 5.3, 8.1, 8.2, 8.6 | CharacterImageLoader (P0), voice-conversation (P0) | API, Event |

起動時の窓反映は `lib.rs` の統合点であり、設定読み込みのあと CharacterWindowHost が保存済みの倍率と最前面を適用する。

### Window

#### CharacterWindowHost

| Field | Detail |
|-------|--------|
| Intent | キャラクター窓を出し、保存済みの大きさと最前面を反映する |
| Requirements | 1.1, 1.2, 1.3, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 8.3 |

**Responsibilities & Constraints**
- 起動時の窓は label `character`。幅 320、高さ 460、透明、枠なし、大きさ変更不可、影なし、中央
- setup で背景を透明にし、保存済み設定で大きさと最前面を適用する
- 大きさは幅 `320 * scale`、高さ `460 * scale`
- 設定窓が無いときは `always_on_top` に従う。あるときは最前面を外す
- 倍率と最前面の範囲、既定、保存は持たない
- ドラッグ移動の許可は capabilities とドラッグ領域に依存する

**Dependencies**
- Inbound: 起動、設定保存成功、設定窓の開閉 (P0)
- Outbound: settings-memory の保存済み `scale` と `always_on_top` (P0)

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### State Management
- State model: キャラクター窓 1 つ。大きさと最前面は保存済み設定と設定窓の有無から決める
- Persistence & consistency: 窓の見た目だけ。設定値は保存しない
- Concurrency strategy: 窓操作は UI スレッド。設定値の読み取りは共有状態

**Implementation Notes**
- Integration: 保存成功後の反映呼び出しは `apply_saved` の継ぎ目。反映の意味は本コンポーネント。続けて `voice::publish_images` が `character-updated` を出す
- Validation: 起動後の大きさが基準×倍率であること、設定窓の有無で最前面が切り替わること
- Risks: 設定窓がある間に最前面設定が変わっても、閉じるまでキャラクター窓は最前面に戻さない

#### SettingsWindowHost

| Field | Detail |
|-------|--------|
| Intent | 設定窓を開き、閉じたあとキャラクター窓の重なりを戻す |
| Requirements | 2.5, 2.6, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.8 |

**Responsibilities & Constraints**
- 開く前にキャラクター窓の最前面を外す
- 既存の設定窓があれば新規作成せず、最前面、最小化解除、表示、フォーカスを行う
- 新規は `settings.html`。題名「設定」、内側 440×720、下限 360×520、大きさ変更可、枠あり、閉じられる、不透明、影あり、最前面、中央、フォーカス
- 背景色は設定画面の地色に合わせる
- 作成失敗時はキャラクター窓の最前面を保存済み設定へ戻し、失敗文字列を返す
- 破棄時に大きさと最前面を保存済み設定へ戻す
- 入力値の検証と保存は持たない

**Dependencies**
- Inbound: CharacterView の設定操作 (P0)
- Outbound: CharacterWindowHost (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface
```rust
async fn open_settings(app: AppHandle) -> Result<(), String>;
fn show_settings(window: &WebviewWindow) -> Result<(), String>;
fn restore_character_layer(app: &AppHandle);
```
- Preconditions: キャラクター窓が存在しうること
- Postconditions: 成功時は設定窓が表示されフォーカスされる。失敗時はキャラクター窓の最前面が保存済み設定へ戻る
- Invariants: 設定窓は同時に 1 つ。開いている間キャラクター窓は最前面ではない

##### State Management
- State model: 設定窓 0..1
- Persistence & consistency: 窓の有無だけ。設定値は持たない
- Concurrency strategy: 既存窓の再利用で二重作成を避ける

**Implementation Notes**
- Integration: 欄の中身と保存は settings-memory。本コンポーネントは枠と開閉
- Validation: 再操作で窓が増えないこと、閉じたあと最前面が設定どおり戻ること
- Risks: 作成失敗時に最前面を戻し忘れると、キャラクター窓が背面に残る

### Assets

#### CharacterImageLoader

| Field | Detail |
|-------|--------|
| Intent | 検証済みフォルダまたは同梱資源から立ち絵を読み、data URL にする |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.7, 3.9, 8.4 |

**Responsibilities & Constraints**
- `character_dir` が未設定なら同梱の待機画像と発話画像を使う
- 設定済みで検証と読み込みに成功すれば、そのフォルダの `idle.png` と `talk.png` を使う
- 検証または読み込みに失敗すれば同梱へ落ちる
- 読むファイル名は `idle.png` と `talk.png` だけ。正規化と配下チェックを通す
- 画像は PNG の data URL にする。立ち絵ペイロード契約の正は本仕様
- `character_images` の実装補助は `voice::current_images`。中身は `character::images`
- フォルダの選択、保存判断、設定画面での失敗理由表示は持たない
- アプリデータ配置と実行時パス解決は持たない。同梱資源はバイナリ埋め込みであり、既定の立ち絵として使ってよい

**Dependencies**
- Inbound: ShellBridge の立ち絵取得、`character-updated` 購読後の再読込 (P0)
- Outbound: settings-memory の `character_dir` (P0)
- External: 同梱 PNG、利用者の立ち絵フォルダ (P0)
- Runtime: local-runtime の配置と実行時パス解決は使わない。同梱立ち絵は使ってよい

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
struct CharacterImages {
    idle: String,
    talk: String,
}

fn images(character_dir: Option<&str>) -> CharacterImages;
```
- Preconditions: `character_dir` は保存済みの値または未設定
- Postconditions: 常に待機と発話の data URL を返す。失敗時も同梱を返す
- Invariants: フォルダ外のファイルは読まない。返すのは検証を通した画像か同梱だけ

**Implementation Notes**
- Integration: 検証関数は settings-memory の保存判断でも使う。本コンポーネントは読み込み時の利用。`character_images` は `voice::current_images` を実装補助にし、ペイロード契約は本仕様
- Validation: 既存単体テストが両方の PNG があるフォルダの受理と欠落拒否を確認する。読み込みフォールバックは現行コードで確認する
- Risks: 読み込み時に残った使えないパスは、表示では同梱、理由表示は設定画面側

### UI

#### CharacterView

| Field | Detail |
|-------|--------|
| Intent | キャラクター窓に立ち絵と状態を描き、話すと設定の操作を受ける |
| Requirements | 1.4, 1.5, 1.6, 1.7, 1.8, 3.5, 3.6, 3.7, 3.8, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 5.1, 5.2, 5.4, 6.1, 8.3 |

**Responsibilities & Constraints**
- 立ち絵、状態名、キャプション、「話す」、「設定」を置く
- キャプション以外の文字選択を抑え、キャプションは選択できる
- 立ち絵と状態名をドラッグ領域にする
- 状態未着時の状態名は「待機」
- 発話中は発話画像、それ以外は待機画像
- 状態名は「待機」「聞いています」「考えています」「話しています」
- 話すボタンは「話す」「送る」「止めて聞く」「止めて聞く」
- 空のキャプションは背景を出さない。長い文言は欄内で縦に読む
- 小さい `seq` は捨てる
- 開始時に立ち絵と現在状態を読む。フロント型は `BuddyState`。`buddy-state` で更新する
- `character-updated` を購読し、立ち絵を読み直し、現在状態を取り直す。発生は保存成功後の `apply_saved` → `voice::publish_images`
- 読み込みが重なったら後から始まった結果だけを使う
- 「話す」と、本文フォーカス時の Space（繰り返しなし）で会話トグルを呼ぶ
- 「設定」で設定窓を開く
- 子プロセスを直接起動しない。フェーズ遷移は持たない

**Dependencies**
- Inbound: 利用者の操作、表示状態イベント (P0)
- Outbound: ShellBridge (P0)

**Contracts**: Service [ ] / API [ ] / Event [x] / Batch [ ] / State [x]

##### Event Contract
- Published events: なし
- Subscribed events: `buddy-state`、`character-updated`
- Ordering / delivery guarantees: `seq` が既知より小さい `buddy-state` は捨てる。立ち絵読み込みは後勝ち

##### State Management
- State model: 最新の表示状態、読み込み済み立ち絵、読み込み世代
- Persistence & consistency: 正は Rust 側。画面は届いた状態を描く
- Concurrency strategy: 立ち絵読み込みは世代番号で古い結果を捨てる

**Implementation Notes**
- Integration: 表示契約の正は voice-conversation の `BuddyView`。本コンポーネントはフロント型 `BuddyState` で描画する
- Validation: フェーズごとの文言と、発話中だけ発話画像になること
- Risks: Space は本文フォーカス時だけを追加の受け口とし、ボタン上の Space はボタン操作に任せる現行を維持する

#### SettingsChrome

| Field | Detail |
|-------|--------|
| Intent | 設定窓の欄を配置し、閉じる操作を持つ |
| Requirements | 6.7, 6.9, 7.1, 7.2, 7.3, 7.4, 7.5, 8.5 |

**Responsibilities & Constraints**
- 見出し「設定」と「閉じる」、音量、大きさ、最前面、一人称、呼び方、立ち絵、覚えていること、状態表示を置く
- 音量と大きさは横方向のつまみと数値
- 立ち絵欄は現在の場所、「フォルダを選ぶ」、「同梱に戻す」、必要なファイルの案内
- 覚えていること欄は入力、追加、一覧
- 「閉じる」は現在の設定窓を破棄する
- 入力値の意味、文字数制限の本体、保存、失敗時復帰は持たない

**Dependencies**
- Inbound: 利用者の設定窓操作 (P0)
- Outbound: SettingsWindowHost の破棄 (P0)

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### State Management
- State model: 設定窓の見た目と欄の配置
- Persistence & consistency: 編集値の正は settings-memory
- Concurrency strategy: 閉じるは窓破棄。保存直列化は持たない

**Implementation Notes**
- Integration: 編集操作は settings-memory の SettingsScreen。本コンポーネントは配置と閉じる
- Validation: 欄の見出しとボタンが現行の配置どおりであること
- Risks: 閉じると破棄イベントでキャラクター窓の最前面が戻る

### IPC

#### ShellBridge

| Field | Detail |
|-------|--------|
| Intent | IPC コマンド一覧の正本を持ち、表示用の取得と操作呼び出し、CSP、窓権限を公開する |
| Requirements | 4.1, 5.1, 5.2, 5.3, 8.1, 8.2, 8.6 |

**Responsibilities & Constraints**
- `lib.rs` の `generate_handler` に登録される 11 コマンドの一覧正本を持つ
- 現在の表示状態と立ち絵を返す。表示契約の正は voice-conversation の `BuddyView`
- 会話トグルを転送し、内部遷移は持たない
- 設定窓を開く呼び出しを SettingsWindowHost へ渡す
- `character_images` の立ち絵ペイロード契約を持つ。実装補助は `voice::current_images`
- 本番 CSP は自己ソース、data 画像、IPC に限る
- capabilities は `character` と `settings` に既定権限、ドラッグ開始、閉じるを許す
- 設定の取得・保存・記憶操作の意味は持たない
- `voice::Shared` の型とフィールドは持たない。型の正は voice-conversation
- `character-updated` は購読して立ち絵を読み直す。発生継ぎ目は保存成功後の `apply_saved` → `voice::publish_images`

**Dependencies**
- Inbound: CharacterView (P0)
- Outbound: CharacterImageLoader (P0), voice-conversation の表示契約と会話トグル (P0), SettingsWindowHost (P0)

**Contracts**: Service [ ] / API [x] / Event [x] / Batch [ ] / State [ ]

##### IPC コマンド一覧（正本）

`lib.rs` の `generate_handler` に登録されるコマンドは次の 11 件である。一覧の正本は本コンポーネントに置く。

| コマンド | 登録・転送 | 処理の正 | 本仕様の役割 |
|----------|------------|----------|--------------|
| `buddy_state` | character-shell | voice-conversation | 登録と転送。現在の表示状態を返す |
| `toggle_talk` | character-shell | voice-conversation | 登録と転送。会話トグルを呼ぶ |
| `open_settings` | character-shell | character-shell | 設定窓を開く |
| `get_settings` | 一覧は本仕様 | settings-memory | 処理は持たない |
| `character_dir_error` | 一覧は本仕様 | settings-memory | 処理は持たない |
| `save_settings` | 一覧は本仕様 | settings-memory | 処理は持たない。成功後の窓反映と立ち絵更新通知は消費する |
| `character_images` | character-shell | character-shell | 立ち絵ペイロードの契約。実装補助は `voice::current_images` |
| `list_memory` | 一覧は本仕様 | settings-memory | 処理は持たない |
| `add_memory` | 一覧は本仕様 | settings-memory | 処理は持たない |
| `delete_memory` | 一覧は本仕様 | settings-memory | 処理は持たない |
| `pick_character_dir` | 一覧は本仕様 | settings-memory | 処理は持たない。成功後の窓反映と立ち絵更新通知は消費する |

##### 表示契約の対応

表示契約の正は voice-conversation の `BuddyView` である。本仕様はこれを消費する。

| 層 | 名前 | フィールド / 役割 |
|----|------|-------------------|
| Rust / 領域 | `BuddyView` | `phase`、`caption`、`seq`。中身の正は voice-conversation |
| フロント型 | `BuddyState` | 同じ `phase`、`caption`、`seq` |
| コマンド | `buddy_state` | 現在の表示状態を返す |
| イベント | `buddy-state` | 表示状態の更新 |

##### API Contract
本仕様が処理または転送する呼び出しは次のとおり。設定・記憶コマンドの入出力形は settings-memory が持つ。

| Method | Endpoint | Request | Response | Errors |
|--------|----------|---------|----------|--------|
| invoke | buddy_state | なし | `BuddyView` / フロント `BuddyState`（phase, caption, seq） | なし |
| invoke | character_images | なし | idle, talk の data URL | 実行失敗 |
| invoke | toggle_talk | なし | なし | なし |
| invoke | open_settings | なし | なし | 窓作成失敗 |

##### Event Contract
- Published events: `buddy-state` の発生は voice-conversation。`character-updated` は設定保存成功後に `apply_saved` が `voice::publish_images` を呼んで出す。本仕様は両イベントを購読する
- Subscribed events: CharacterView が `buddy-state` と `character-updated` を購読する。`character-updated` では立ち絵を読み直し、現在状態を取り直す
- Ordering / delivery guarantees: 表示状態は `seq` 付き。立ち絵更新は空の通知

**Implementation Notes**
- Integration: `toggle_talk` と `BuddyView` の本体は voice-conversation。本コンポーネントは登録・転送と描画側の消費
- Validation: フロントは snake_case の `BuddyState` で受け取る
- Risks: CSP を緩めると埋め込み以外の画像や外部通信が通る

## Data Models

### Domain Model
- CharacterWindow: 透明で枠のない表示窓。大きさと最前面は保存済み設定から決まる
- SettingsWindow: 設定用の別窓。同時に 1 つ
- PortraitPair: 待機画像と発話画像。同梱または検証済みフォルダ
- BuddyView: 表示用のフェーズ、キャプション、通し番号。中身の正は voice-conversation。フロント型は `BuddyState`

不変条件:
- 立ち絵は検証済みパスまたは同梱だけ
- 設定窓がある間、キャラクター窓は最前面ではない
- 表示は受け取った `seq` より古い状態へ戻さない
- 会話全文を窓の永続データにしない

### Logical Data Model

**Structure Definition**:
- CharacterWindow 1 に対し PortraitPair は 1
- SettingsWindow は 0..1
- BuddyView は表示時点の 1 件。履歴は持たない

**Consistency & Integrity**:
- 立ち絵の再読込は、保存成功後に `apply_saved` → `voice::publish_images` が出す `character-updated` を購読して行う
- 設定窓の破棄と最前面復帰は同じ閉じる流れで行う
- 古い表示状態は画面側で捨てる

### Physical Data Model
ファイル配置のみ。データベースは使わない。

| 場所 | 役割 |
|------|------|
| `assets/default/idle.png` | 同梱の待機画像 |
| `assets/default/talk.png` | 同梱の発話画像 |
| 保存済み立ち絵フォルダの `idle.png` / `talk.png` | 差し替え画像。値は settings-memory |

### Data Contracts & Integration

**API Data Transfer**
- 表示状態は `phase`、`caption`、`seq`。領域型は `BuddyView`、フロント型は `BuddyState`
- 立ち絵は `idle` と `talk` の data URL。ペイロード契約の正は character-shell
- フェーズは `idle`、`listening`、`thinking`、`speaking`
- エラーは日本語文字列

**Event Schemas**
- `buddy-state`: `BuddyView` と同じ表示状態オブジェクト。フロントは `BuddyState` で受ける
- `character-updated`: 空の通知。設定保存成功後に `apply_saved` が `voice::publish_images` で出す。本仕様は購読し、立ち絵と現在状態を取り直す

**Cross-Service Data Management**
- settings-memory は倍率、最前面、立ち絵フォルダを保存する。成功後の継ぎ目は `apply_saved` で、窓反映のあと `voice::publish_images` が `character-updated` を出す
- 本仕様は保存成功後の窓反映を行い、`character-updated` を購読して立ち絵を読み直す
- voice-conversation は `BuddyView` を送り、会話トグルを受ける。本仕様は表示契約とトグル契約を消費する
- `voice::Shared` の型の正は voice-conversation。本仕様は Shared フィールドを所有しない

## Error Handling

### Error Strategy
立ち絵の読み込み失敗は表示を止めず同梱へ落ちる。設定窓の作成失敗はキャラクター窓の最前面を戻し、日本語で知らせる。利用者向け文言は既存の日本語を維持する。

### Error Categories and Responses
**立ち絵**:
- フォルダ未設定: 同梱を使う
- 検証失敗または読み込み失敗: 同梱を使う。失敗理由の画面表示は settings-memory

**設定窓**:
- 作成失敗: キャラクター窓の最前面を保存済み設定へ戻し、失敗文字列を返す
- 既存窓の再表示失敗: フォーカス失敗を呼び出し側へ返す

**表示状態**:
- 古い `seq`: 捨てて今の描画を保つ
- 立ち絵の古い読み込み結果: 捨てる

**会話トグル**:
- 呼び出し自体は結果を待たない。失敗時のキャプションは voice-conversation

### Monitoring
専用の監視基盤は持たない。設定窓の作成失敗は呼び出し側へ返す現行どおりとする。

## Testing Strategy

既存の `src-tauri` 単体テストを、立ち絵検証の as-is 契約確認に使う。新規テスト追加は本仕様の実装対象にしない。フロントに自動テストはないため、窓と画面の契約は現行コードの確認で固定する。

### Unit Tests
- CharacterImageLoader が使う検証: 両方の PNG があるフォルダを受理し、欠落を拒否する（3.4）

### Integration Tests
- 起動後にキャラクター窓が透明・枠なしで、保存済み倍率の大きさになる（1.1, 1.2, 2.1, 2.2）
- 設定保存成功後に大きさと最前面が変わり、`apply_saved` → `voice::publish_images` の `character-updated` を受けて立ち絵を読み直す（8.3, 2.1, 2.3）
- 設定フォルダが使えないとき、立ち絵取得が同梱の data URL を返す（3.3）

### E2E
- 話すボタンと本文フォーカス時の Space が会話トグルを呼ぶ（5.1, 5.2）
- 設定を開き、閉じるとキャラクター窓の最前面が戻る（6.1, 6.2, 6.7, 6.8, 2.5, 2.6）
- 発話中は発話画像、キャプションと状態名がフェーズに合わせて変わる（3.5, 4.3, 4.4）

### Performance
- 新しい性能目標は置かない。立ち絵は data URL で渡し、重い処理は Rust 側に置く現行分担を維持する

## Security Considerations
- 立ち絵は正規化と配下チェックを通した `idle.png` と `talk.png` だけを読む
- 本番 CSP は自己ソース、data 画像、IPC に限る
- フロントは子プロセスを直接起動しない
- 公開文書に秘密値や実ユーザーディレクトリを書かない
- 窓権限はキャラクター窓と設定窓に限る

## Supporting References
- 調査の詳細は `research.md`
- IPC コマンド一覧の正本は本仕様の ShellBridge
- 立ち絵検証条件の保存判断は settings-memory
- 表示契約（`BuddyView`）の発生と会話トグルの本体、`voice::Shared` 型は voice-conversation
- 実行時パスとアプリデータ配置は local-runtime。本仕様は既定の同梱立ち絵を使ってよい
