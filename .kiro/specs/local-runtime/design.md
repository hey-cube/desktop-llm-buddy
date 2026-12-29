# Design Document: local-runtime

## Overview

**Purpose**: 本機能は、desktop-llm-buddy の起動基盤として、アプリ専用データの配置、作業領域の用意、サンドボックス種付け、起動時掃除、子プロセス制約、実行時資源解決、JSON 保存手順を現行実装どおり提供する。
**Users**: 利用者は起動するだけで会話と設定保存に必要な場所が揃う。後続仕様の担当者は、この基盤を前提に設定、窓、会話を扱う。
**Impact**: 既存の起動挙動を変えず、as-is の契約として固定する。アプリケーションのソースは変更しない。

### Goals
- 起動時のパス決定、ディレクトリ作成、種ファイル書き出しを現行どおり固定する
- サンドボックスの CLI 拒否、一時ファイル掃除、セッション掃除を現行どおり固定する
- 子プロセス制約、資源解決、JSON 保存手順を後続仕様が依存できる契約にする
- 会話全文をこの層で永続化しない

### Non-Goals
- 設定項目の意味、既定値、検証、設定画面
- 記憶の件数上限、文字数、編集 UI
- 窓の生成、立ち絵描画、操作の受け口
- 録音、認識本文、プロンプト組み立て、読み上げ手順、会話フェーズ
- 依存更新、他 OS 対応、新しい配布方式

## Boundary Commitments

### This Spec Owns
- アプリ専用ルートと、その配下の sandbox / settings.json / memory.json / tmp / models / tts.ps1 / tmp/tts-cancel / sessions の場所決定
- 起動時の `ensure`、発話一時ファイル掃除、セッション掃除の起動時実行
- サンドボックスへ書き出す CLI 拒否設定の内容と毎回上書き
- 会話ターン用セッション記録の作成、プロンプト履歴の確認と削除、CLI セッション削除、未削除記録の再試行
- 子プロセス起動前の環境変数除去と Windows の窓なし起動
- 実行時ルートと音声認識スクリプト位置の解決、読み上げスクリプト配置
- JSON の一時書き込み、バックアップ、復元、隔離
- 会話全文をこの層の永続ファイルへ書かないこと
- `voice::Shared.paths` フィールド。型 `voice::Shared` は voice.rs にあり、所有者は voice-conversation
- `lib.rs` の起動順（パス決定、ensure、一時掃除、セッション掃除、設定・記憶読み込み）

### Out of Boundary
- 設定 JSON と記憶 JSON の項目意味、丸め、文字数、件数、立ち絵フォルダ検証（settings-memory）
- キャラクター窓と設定窓の表示、立ち絵の data URL 化（character-shell）
- 会話フェーズ、一時 WAV の作成と認識後削除、CLI 会話引数、読み上げ本文、応答後に掃除を依頼する判断（voice-conversation）
- モデルの初回取得手順そのもの（voice-conversation）。本仕様はモデル置き場の場所とキャッシュ受け渡しだけを持つ
- NSIS 以外の配布方式の新設
- `voice::Shared` 型そのものと、`settings` / `memory`（settings-memory）、`session` / `voice` / `stt` / `model`（voice-conversation）
- IPC コマンド一覧の正本（character-shell）。本仕様はその表を参照する
- 表示契約 `BuddyView` / `buddy-state` / `toggle_talk` の意味（voice-conversation）。character-shell が消費する
- 設定保存成功後の `apply_saved` と `character-updated`。`apply_saved` は `lib.rs` の継ぎ目、`publish_images` はその中で通知を出す実装。保存成功の契機は settings-memory、消費は character-shell

### Allowed Dependencies
- OS の `LOCALAPPDATA`、取得できない場合の一時ディレクトリ、ユーザープロファイル
- 同梱の `sandbox-cli.json`、`tts.ps1`、配布リソースのサイドカーと依存物
- ログイン済み Cursor CLI の `sessions delete` と、CLI が置くプロンプト履歴
- 隣接仕様からの呼び出し: settings-memory の load/save、voice-conversation のセッション開始・終了と子プロセス起動

### Revalidation Triggers
- アプリ専用ルートの決め方、または配下ファイル名の変更
- サンドボックス CLI 拒否内容、または毎回上書き方針の変更
- JSON の一時名・バックアップ名・隔離名、または置換手順の変更
- 子プロセスから外す環境変数規則、または窓なし起動の変更
- 実行時ルートの解決順、または配布同梱物の変更
- セッション記録の形式、履歴照合、削除成功条件の変更
- 起動順（ensure → 一時掃除 → セッション掃除 → 設定・記憶読み込み）の変更
- アプリデータ配置、または起動順が変わったときは、settings-memory、character-shell、voice-conversation を再検証する

## Architecture

### Existing Architecture Analysis
現行アプリは Tauri 2 のデスクトップ構成で、起動時処理は Rust 側にある。`paths` が配置と共通手順、`sessions` が CLI 痕跡掃除、`lib.rs` が起動順を持つ。設定と記憶の読み込みは起動直後に呼ばれるが、中身の検証は隣接モジュールにある。会話モジュールはパスと掃除契約を消費する。

守るべき既存境界:
- 永続化は設定と記憶に限り、会話全文はファイルへ書かない
- CLI の作業ディレクトリはアプリ専用サンドボックス
- 重い処理は Rust 側。フロントは子プロセスを直接起動しない

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    OsAppData[OS local app data]
    Bundled[Bundled seeds and sidecar]
    CliStore[CLI session store]
    Startup[Startup sequencer]
    Paths[Path catalog]
    Provision[Startup provisioner]
    TempClean[Temp cleaner]
    Sessions[Session janitor]
    Guard[Child process guard]
    Resolver[Runtime resolver]
    Json[JSON store]
    SettingsMem[settings-memory]
    Voice[voice-conversation]
    Shell[character-shell]

    OsAppData --> Paths
    Bundled --> Provision
    Bundled --> Resolver
    Startup --> Paths
    Startup --> Provision
    Startup --> TempClean
    Startup --> Sessions
    Paths --> Provision
    Paths --> TempClean
    Paths --> Sessions
    Paths --> Json
    Paths --> Resolver
    CliStore --> Sessions
    Guard --> Sessions
    Guard --> Voice
    Resolver --> Voice
    Json --> SettingsMem
    Paths --> SettingsMem
    Paths --> Voice
    Paths --> Shell
    Sessions --> Voice
```

**Architecture Integration**:
- Selected pattern: 既存のパスカタログ＋起動オーケストレーション。新規層は足さない
- Domain/feature boundaries: 本仕様は起動基盤。設定中身、窓、会話手順は隣接仕様
- Existing patterns preserved: `paths` / `sessions` / 起動順 / 共通 `prepare`
- New components rationale: 新規実装はしない。文書上のコンポーネントは現行モジュール責務の固定
- Steering compliance: Windows 前提、会話ログ非保存、サンドボックス拒否、子プロセス制約
- Integration: `lib.rs` の起動順は本仕様が所有する。IPC 登録カタログの正本は character-shell にあり、本仕様はその表を参照する。`apply_saved` は設定保存成功後の継ぎ目であり、`apply_saved` から `voice::publish_images` が `character-updated` を出し、character-shell が消費する。保存成功の契機は settings-memory が文書化する

**Dependency direction**: OS / 同梱資源 → PathCatalog → StartupProvisioner / TempCleaner / JsonStore / RuntimeResolver → SessionJanitor / ChildProcessGuard → 隣接仕様。隣接仕様から本仕様の内部へ書き戻さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Backend / Services | Rust 2021、Tauri 2 | 起動、パス、掃除、子プロセス準備 | 既存 `src-tauri` |
| Data / Storage | OS ローカルアプリデータ上のファイル | 設定・記憶の置き場、サンドボックス、tmp、models、sessions | 中身の意味は隣接仕様 |
| Infrastructure / Runtime | Windows 11、Cursor CLI、Node.js、PowerShell | 子プロセス、履歴、認識ワーカー、読み上げスクリプト | 対象 OS は現行どおり Windows |
| Bundling | NSIS | サイドカーと依存物の同梱 | 配布方式は変えない |

## File Structure Plan

本仕様は既存ファイルの責務を固定する。アプリケーションソースの追加・変更はしない。

### Directory Structure
```
src-tauri/
├── src/
│   ├── lib.rs                 # 起動順の統合。IPC 登録カタログは character-shell
│   ├── paths.rs               # パス、ensure、一時掃除、JSON、prepare、資源解決
│   └── sessions.rs            # セッション記録、履歴削除、CLI 削除、起動時再試行
├── sandbox-cli.json           # サンドボックスへ毎回書き出す CLI 拒否設定
├── tts.ps1                    # 起動時にアプリデータへ書き出す読み上げスクリプト
└── tauri.conf.json            # NSIS 同梱リソース
sidecar/
└── transcribe.mjs             # 実行時に解決する認識スクリプト。会話手順は所有しない
```

### Modified Files
- なし。as-is 文書化のため、上記ファイルは現行責務の参照先である

各ファイルの責務:
- `paths.rs` — PathCatalog、StartupProvisioner、TempCleaner、ChildProcessGuard、RuntimeResolver、JsonStore
- `sessions.rs` — SessionJanitor
- `lib.rs` — 起動シーケンスの呼び出し順。設定読み込みの呼び出しまで。検証本体は持たない。IPC 登録カタログは character-shell。`apply_saved` は設定保存の継ぎ目で character-shell が消費する
- `sandbox-cli.json` — 拒否方針の種
- `tts.ps1` — 読み上げスクリプトの種。読み上げ手順の詳細は voice-conversation
- `tauri.conf.json` — 配布時のサイドカー解決に必要な同梱
- `sidecar/transcribe.mjs` — RuntimeResolver が指す先。キャッシュ環境変数を読む

## System Flows

### 起動シーケンス

```mermaid
sequenceDiagram
    participant App as App start
    participant Paths as Path catalog
    participant Prov as Startup provisioner
    participant Temp as Temp cleaner
    participant Sess as Session janitor
    participant Adj as Adjacent loaders

    App->>Paths: resolve app data root
    App->>Prov: ensure dirs and seed files
    alt ensure failed
        App->>App: record error and continue
    end
    App->>Temp: delete leftover utterance files
    App->>Sess: clear sandbox history and retry leftover sessions
    App->>Adj: load settings and memory from resolved paths
```

起動は ensure 失敗でも止まらない。一時掃除は `tmp` を読めなければ何もしない。セッション掃除は履歴削除を先に試み、残記録の CLI 削除は CLI が見つかったときだけ行う。

### 会話ターンのセッション掃除

```mermaid
sequenceDiagram
    participant Voice as voice-conversation
    participant Sess as Session janitor
    participant Hist as CLI prompt history
    participant Cli as Cursor CLI

    Voice->>Sess: begin turn and record session id
    Voice->>Voice: run reply in sandbox
    Voice->>Sess: finish turn
    Sess->>Hist: check sandbox history for session id
    alt last active turn
        Sess->>Hist: delete sandbox prompt history
    end
    Sess->>Cli: sessions delete id
    alt delete succeeded and history cleared
        Sess->>Sess: remove leftover record
    end
```

呼び出しタイミングは voice-conversation が決め、記録・照合・削除の実行は SessionJanitor が行う。最後の進行中ターンでないときは履歴ファイルを残す。

### 実行時ルート解決

```mermaid
flowchart TD
    Start[Resolve runtime root] --> DebugCheck{debug build and repo sidecar exists}
    DebugCheck -->|yes| Repo[Use repository root]
    DebugCheck -->|no| ExeCheck{sidecar next to executable}
    ExeCheck -->|yes| ExeDir[Use executable directory]
    ExeCheck -->|no| Fallback[Use repository root as fallback]
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | ローカルアプリデータ配下をルートにする | PathCatalog | Paths layout | 起動シーケンス |
| 1.2 | 取得失敗時は一時ディレクトリを使う | PathCatalog | Paths layout | 起動シーケンス |
| 1.3 | 配下の固定場所を決める | PathCatalog | Paths layout | 起動シーケンス |
| 1.4 | 会話全文を永続化しない | PathCatalog, SessionJanitor | Paths layout | 会話ターンのセッション掃除 |
| 1.5 | 設定・記憶の項目意味を持たない | PathCatalog, JsonStore | JSON store | 起動シーケンス |
| 2.1 | sandbox/.cursor、tmp、models を作る | StartupProvisioner | ensure | 起動シーケンス |
| 2.2 | CLI 拒否設定を毎回書き出す | StartupProvisioner | ensure | 起動シーケンス |
| 2.3 | 読み上げスクリプトを毎回書き出す | StartupProvisioner | ensure | 起動シーケンス |
| 2.4 | ensure 失敗でも起動継続 | StartupProvisioner | ensure | 起動シーケンス |
| 2.5 | 用意後に設定と記憶を読む | StartupProvisioner | 起動順 | 起動シーケンス |
| 3.1 | サンドボックスを CLI 作業場所にする | PathCatalog, StartupProvisioner | Paths layout | 会話ターンのセッション掃除 |
| 3.2 | 許可空、シェル・読書き・Web・MCP を拒否 | StartupProvisioner | sandbox seed | 起動シーケンス |
| 3.3 | 起動時に現行の拒否内容を適用 | StartupProvisioner | sandbox seed | 起動シーケンス |
| 3.4 | 拒否方針の変更を本仕様で行わない | StartupProvisioner | sandbox seed | 起動シーケンス |
| 4.1 | utt- 接頭辞の一時ファイルを消す | TempCleaner | cleanup_temp | 起動シーケンス |
| 4.2 | それ以外の tmp 項目は消さない | TempCleaner | cleanup_temp | 起動シーケンス |
| 4.3 | tmp を読めなければ掃除を打ち切る | TempCleaner | cleanup_temp | 起動シーケンス |
| 4.4 | 会話全文や設定記憶を一時掃除しない | TempCleaner | cleanup_temp | 起動シーケンス |
| 5.1 | ターン開始時にセッション識別子を記録 | SessionJanitor | Pending begin | 会話ターンのセッション掃除 |
| 5.2 | 記録失敗ならターンを始めない | SessionJanitor | Pending begin | 会話ターンのセッション掃除 |
| 5.3 | 終了時に履歴上のセッション有無を確認 | SessionJanitor | finish | 会話ターンのセッション掃除 |
| 5.4 | 最後のターンならサンドボックス履歴を消す | SessionJanitor | finish | 会話ターンのセッション掃除 |
| 5.5 | CLI にセッション削除を依頼する | SessionJanitor | sessions delete | 会話ターンのセッション掃除 |
| 5.6 | 履歴削除失敗を利用者へ知らせる | SessionJanitor | finish warning | 会話ターンのセッション掃除 |
| 5.7 | 返事があるのに履歴を確認できない旨を知らせる | SessionJanitor | finish warning | 会話ターンのセッション掃除 |
| 5.8 | 起動時に履歴削除と残セッション再試行 | SessionJanitor | cleanup | 起動シーケンス |
| 5.9 | サンドボックス以外の履歴は消さない | SessionJanitor | history match | 会話ターンのセッション掃除 |
| 5.10 | CLI 削除成功かつ履歴削除成功なら記録を消す | SessionJanitor | remove | 会話ターンのセッション掃除 |
| 5.11 | CLI が無ければ起動時再試行しない | SessionJanitor | cleanup | 起動シーケンス |
| 5.12 | UUID 形式の記録だけ再試行する | SessionJanitor | leftovers | 起動シーケンス |
| 6.1 | 秘密情報らしい環境変数を外す | ChildProcessGuard | prepare | 会話ターンのセッション掃除 |
| 6.2 | CLI 認証用接頭辞は残す | ChildProcessGuard | prepare | 会話ターンのセッション掃除 |
| 6.3 | Windows では窓なし起動 | ChildProcessGuard | prepare | 会話ターンのセッション掃除 |
| 6.4 | 認識ワーカーから NODE_OPTIONS を外す | ChildProcessGuard | sidecar spawn | 実行時ルート解決 |
| 6.5 | 各子プロセス起動へ制約を適用 | ChildProcessGuard | prepare | 会話ターンのセッション掃除 |
| 7.1 | debug かつリポジトリにスクリプトがあればリポジトリ | RuntimeResolver | runtime_root | 実行時ルート解決 |
| 7.2 | 実行ファイル隣にあればその場所 | RuntimeResolver | runtime_root | 実行時ルート解決 |
| 7.3 | 見つからなければリポジトリを控え | RuntimeResolver | runtime_root | 実行時ルート解決 |
| 7.4 | サイドカー位置を実行時ルート配下にする | RuntimeResolver | sidecar_script | 実行時ルート解決 |
| 7.5 | スクリプトが無ければ認識準備失敗 | RuntimeResolver | sidecar_script | 実行時ルート解決 |
| 7.6 | モデル置き場をキャッシュとして渡す | RuntimeResolver, PathCatalog | models path | 実行時ルート解決 |
| 7.7 | 書き出した読み上げスクリプトを使う | StartupProvisioner, PathCatalog | tts_script | 起動シーケンス |
| 7.8 | 現行の NSIS 同梱対象を維持 | RuntimeResolver | bundle resources | 実行時ルート解決 |
| 8.1 | `<name>.json.tmp` へ書いてから置換 | JsonStore | store_json | なし |
| 8.2 | Windows では既存を `<name>.json.bak` へ退避 | JsonStore | replace_file | なし |
| 8.3 | 置換失敗時はバックアップを戻す | JsonStore | replace_file | なし |
| 8.4 | 置換成功時はバックアップを消す | JsonStore | replace_file | なし |
| 8.5 | 本番が無くバックアップがあれば戻す | JsonStore | restore_backup | なし |
| 8.6 | 本番があれば復元しない | JsonStore | restore_backup | なし |
| 8.7 | 解釈不能なら `<name>.json.bad` へ移す | JsonStore | quarantine | なし |
| 8.8 | JSON の項目意味を決めない | JsonStore | JSON store | なし |
| 9.1 | 設定・記憶の意味は settings-memory | JsonStore, PathCatalog | JSON store | 起動シーケンス |
| 9.2 | 会話判断は voice-conversation、掃除実行は本仕様 | SessionJanitor | Pending | 会話ターンのセッション掃除 |
| 9.3 | 窓と立ち絵は character-shell | PathCatalog | 境界 | なし |
| 9.4 | 会話フェーズ・設定画面・立ち絵を変えない | 全コンポーネント | 境界 | なし |
| 9.5 | `Shared.paths` を所有し、型は voice-conversation | PathCatalog | Shared.paths | 起動シーケンス |
| 9.6 | IPC 一覧の正本は character-shell | 境界 | IPC カタログ参照 | なし |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| PathCatalog | Runtime | アプリ専用パスを決める | 1.1, 1.2, 1.3, 1.4, 1.5, 3.1, 7.6, 7.7, 9.1, 9.3, 9.5 | OS app data (P0) | State |
| StartupProvisioner | Runtime | 起動時にフォルダと種を用意する | 2.1, 2.2, 2.3, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 7.7 | PathCatalog (P0), bundled seeds (P0) | Batch |
| TempCleaner | Runtime | 発話一時ファイルを起動時に消す | 4.1, 4.2, 4.3, 4.4 | PathCatalog (P0) | Batch |
| SessionJanitor | Runtime | CLI セッションと履歴を掃除する | 1.4, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 9.2 | PathCatalog (P0), ChildProcessGuard (P0), CLI (P0) | Service, Batch, State |
| ChildProcessGuard | Runtime | 子プロセスの環境と窓を制限する | 6.1, 6.2, 6.3, 6.4, 6.5 | OS process (P0) | Service |
| RuntimeResolver | Runtime | サイドカーと実行時ルートを解決する | 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.8 | bundled sidecar (P0) | Service |
| JsonStore | Runtime | JSON を安全に保存・復元・隔離する | 1.5, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 9.1 | PathCatalog (P1) | Service |

起動シーケンス自体は `lib.rs` の統合点であり、上表のコンポーネントをこの順で呼ぶ: PathCatalog → StartupProvisioner → TempCleaner → SessionJanitor → 隣接の設定・記憶読み込み。

### Runtime Foundation

#### PathCatalog

| Field | Detail |
|-------|--------|
| Intent | アプリ専用ルートと配下パスを毎回同じ規則で決める |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 3.1, 7.6, 7.7, 9.1, 9.3, 9.5 |

**Responsibilities & Constraints**
- ルートは `LOCALAPPDATA/desktop-llm-buddy`。取得できないときは一時ディレクトリ配下の同名フォルダ
- 配下: `sandbox`、`settings.json`、`memory.json`、`tmp`、`models`、`tts.ps1`、`tmp/tts-cancel`、`sessions`
- 会話全文の永続ファイルは持たない
- 設定・記憶ファイルの場所だけを隣接仕様へ渡し、中身は持たない
- 起動時に決めたパス集合は `voice::Shared.paths` に載る。本仕様が所有するのはこのフィールドである。型 `voice::Shared` は voice-conversation が所有する

**Dependencies**
- Inbound: StartupProvisioner、TempCleaner、SessionJanitor、JsonStore、隣接仕様 — パス参照 (P0)
- External: OS のローカルアプリデータまたは一時ディレクトリ (P0)

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### State Management
- State model: 起動時に決めたパス集合。`Shared.paths` に載り、実行中は変えない
- Persistence & consistency: パス文字列の決定のみ。ファイル作成は StartupProvisioner
- Concurrency strategy: 起動後は読み取り共有

**Implementation Notes**
- Integration: 実ユーザーのホームパスは文書に書かず、環境変数と OS プロファイル位置で表す。隣接仕様は `Shared.paths` と本仕様の公開契約を読む
- Validation: ルート配下の相対名が現行一覧と一致すること
- Risks: `LOCALAPPDATA` 欠落時の一時ディレクトリ利用を落とさないこと

#### StartupProvisioner

| Field | Detail |
|-------|--------|
| Intent | 起動時に作業フォルダを作り、CLI 拒否設定と読み上げスクリプトを種付けする |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 7.7 |

**Responsibilities & Constraints**
- `sandbox/.cursor`、`tmp`、`models` を作成する
- `sandbox/.cursor/cli.json` へ同梱拒否設定を毎回上書きする
- ルートの `tts.ps1` へ同梱スクリプトを毎回上書きする
- `sessions` はここでは作らない
- 失敗時は誤りを記録し、起動は続ける

**Dependencies**
- Inbound: 起動シーケンス (P0)
- Outbound: PathCatalog (P0)
- External: 同梱 `sandbox-cli.json` と `tts.ps1` (P0)

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [x] / State [ ]

##### Batch / Job Contract
- Trigger: アプリ起動直後
- Input / validation: PathCatalog のパス
- Output / destination: 作成済みディレクトリと上書き済み種ファイル
- Idempotency & recovery: 再起動のたびに同じ種を上書きする。失敗しても起動継続

サンドボックス種の拒否:
- `allow` は空
- deny: `Shell(*)`、`Read(**)`、`Read(*)`、`Write(**)`、`Write(*)`、`WebFetch(*)`、`Mcp(*)`

**Implementation Notes**
- Integration: 会話時の CLI `--deny` は voice-conversation の追加防御
- Validation: 起動後に `cli.json` と `tts.ps1` が同梱内容と一致すること
- Risks: 利用者がサンドボックス設定を手で変えても、次回起動で上書きされる現行挙動を維持する

#### TempCleaner

| Field | Detail |
|-------|--------|
| Intent | 起動時に前回の発話一時音声だけを消す |
| Requirements | 4.1, 4.2, 4.3, 4.4 |

**Responsibilities & Constraints**
- `tmp` 直下で名前が `utt-` で始まるファイルを削除する
- `tts-cancel` など他の項目は消さない
- ディレクトリを読めなければ何もしない
- 設定・記憶・会話全文は対象外

**Dependencies**
- Inbound: 起動シーケンス (P0)
- Outbound: PathCatalog (P0)

**Contracts**: Service [ ] / API [ ] / Event [ ] / Batch [x] / State [ ]

##### Batch / Job Contract
- Trigger: ensure のあと
- Input / validation: `tmp` のディレクトリ一覧
- Output / destination: 該当一時ファイルの削除
- Idempotency & recovery: 対象が無ければ何もしない。削除失敗は無視して起動継続

**Implementation Notes**
- Integration: WAV の作成と認識後削除は voice-conversation
- Validation: 起動後に `utt-` ファイルが残っていないこと。`tts-cancel` は残ってよい
- Risks: 接頭辞以外まで消すと取り消し印を壊す

#### SessionJanitor

| Field | Detail |
|-------|--------|
| Intent | 会話ターンのセッション記録と、サンドボックスに紐づく CLI 痕跡を掃除する |
| Requirements | 1.4, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 9.2 |

**Responsibilities & Constraints**
- ターン開始時に `sessions` を作り、UUID 名の空ファイルを書く
- 記録失敗時は日本語の失敗を返し、ターンを始めさせない
- 終了時に履歴上の `session_id` を確認する
- 進行中ターンが他に無いときだけ、サンドボックスに紐づく `prompt_history.jsonl` を消す
- CLI へ `--cwd` サンドボックス、`sessions delete <id>` を依頼する。待ち時間は 30 秒
- 履歴削除失敗時は「次回の起動時に再試行します」
- 返事が得られたのに履歴を確認できないときは、保存場所変更の可能性を知らせる
- 起動時は履歴削除を試み、残った UUID 記録を再削除する。CLI が無ければ再試行しない
- サンドボックス以外の履歴バケットは消さない
- CLI 削除成功かつ履歴削除成功のときだけ記録ファイルを消す

**Dependencies**
- Inbound: 起動シーケンス、voice-conversation (P0)
- Outbound: PathCatalog (P0), ChildProcessGuard (P0)
- External: Cursor CLI、CLI のプロンプト履歴置き場 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [x] / State [x]

##### Service Interface
```rust
struct Pending {
    fn begin(paths: &Paths, program: &Path) -> Result<Pending, String>;
    fn id(&self) -> &str;
    fn finish(self, responded: bool) -> &'static str;
}

fn cleanup(paths: &Paths);
```
- Preconditions: begin 時に CLI プログラムパスが渡される。finish は対応する begin のあと
- Postconditions: finish 後、履歴確認結果に応じた警告文字列または空文字。Drop 時に CLI 削除を非同期で試みる
- Invariants: 記録名は UUID。進行中件数は begin で増え、履歴解放で減る

##### Batch / Job Contract
- Trigger: アプリ起動時の `cleanup`
- Input / validation: `sessions` 内の UUID 名、サンドボックスパス
- Output / destination: 履歴ファイル削除、CLI セッション削除、条件付きの記録削除
- Idempotency & recovery: 対象が無ければ戻る。失敗した記録は残し、次回起動で再試行する

##### State Management
- State model: `sessions/<uuid>` の空ファイルと、進行中件数
- Persistence & consistency: 記録はディスク、進行中件数はプロセス内
- Concurrency strategy: 進行中件数は排他。最後の 1 件のときだけ履歴ファイルを消す

履歴ルート:
- `GROK_HOME` が空でなければ、サンドボックスパスへそれを結合した位置の `sessions`
- なければユーザープロファイルの `.grok/sessions`
- バケット照合は `.cwd` の内容、またはディレクトリ名のパーセントデコード
- 比較は Windows 向けに区切りを揃え、大文字小文字を無視する

**Implementation Notes**
- Integration: いつ begin/finish するかは voice-conversation。本コンポーネントは実行だけを持つ
- Validation: 既存単体テストが UUID 以外の残件除外と、サンドボックス履歴だけを消すことを確認する
- Risks: CLI の履歴配置が変わると 5.7 の警告になる。現行警告を残す

#### ChildProcessGuard

| Field | Detail |
|-------|--------|
| Intent | 子プロセスから秘密情報らしい環境変数を外し、Windows では窓を出さない |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5 |

**Responsibilities & Constraints**
- 環境変数名を大文字化し、`TOKEN`、`SECRET`、`PASSWORD`、`API_KEY`、`ACCESS_KEY` を含めば除去する
- `CURSOR_`、`GROK_`、`XAI_` で始まる名前は除去しない
- Windows では作成フラグでコンソール窓を出さない
- 認識ワーカー起動時は追加で `NODE_OPTIONS` を外す
- 適用先: モデル一覧、会話、セッション削除、認識、読み上げ、プロセス終了

**Dependencies**
- Inbound: SessionJanitor、voice-conversation の各子プロセス起動 (P0)
- External: OS のプロセス起動 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn prepare(command: &mut Command);
fn is_secret_env(name: &str) -> bool;
```
- Preconditions: まだ spawn していない Command
- Postconditions: 対象環境変数が子へ渡らず、Windows では窓なし
- Invariants: 認証用接頭辞は残る。`PATH` のような通常変数は残る

**Implementation Notes**
- Integration: 会話・認識・読み上げの本体手順は隣接仕様。本契約は起動直前の共通処理
- Validation: 既存単体テストが `GH_TOKEN` 除去と `XAI_API_KEY` および `PATH` の保持を確認する
- Risks: 接頭辞判定を外すと CLI 認証が壊れる

#### RuntimeResolver

| Field | Detail |
|-------|--------|
| Intent | 開発実行と配布後で、認識スクリプトと実行時ルートを解決する |
| Requirements | 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.8 |

**Responsibilities & Constraints**
- debug かつリポジトリに `sidecar/transcribe.mjs` があればリポジトリを実行時ルートにする
- そうでなく、実行ファイルの親に同スクリプトがあればその親を使う
- どちらもなければリポジトリ位置を控えにする
- スクリプト位置は実行時ルートの `sidecar/transcribe.mjs`
- ファイルが無ければ認識準備は失敗
- 認識起動時、モデル置き場を `BUDDY_MODEL_CACHE` として渡す
- 配布は NSIS で、サイドカー、`package.json`、`node_modules`、ライセンス類を同梱する現行対象を維持する

**Dependencies**
- Inbound: 認識ワーカー起動 (P0)
- Outbound: PathCatalog の models (P0)
- External: 同梱またはリポジトリのサイドカー、配布レイアウト (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn runtime_root() -> PathBuf;
fn sidecar_script() -> PathBuf;
```
- Preconditions: なし
- Postconditions: 解決順に従ったルートとスクリプトパス
- Invariants: スクリプト相対位置は `sidecar/transcribe.mjs`

**Implementation Notes**
- Integration: モデル推論と ready 待ちは voice-conversation
- Validation: 開発実行ではリポジトリのスクリプト、配布後は実行ファイル隣の同梱を指すこと
- Risks: 解決順を変えると配布後に認識が起動しない

#### JsonStore

| Field | Detail |
|-------|--------|
| Intent | 設定・記憶が使う JSON を、一時書き込みとバックアップ付きで保存する |
| Requirements | 1.5, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 9.1 |

**Responsibilities & Constraints**
- 親ディレクトリが無ければ作る
- 本文は本番と同じ場所の `<name>.json.tmp` へ書き、本番へ置き換える。実装は `path.with_extension("json.tmp")` であり、`settings.json` は `settings.json.tmp`、`memory.json` は `memory.json.tmp` になる
- Windows で本番が既にあるときは、既存バックアップを消してから本番を `<name>.json.bak` へ退避し、一時ファイルを本番へ移す。`settings.json` の退避先は `settings.json.bak`、`memory.json` の退避先は `memory.json.bak`
- 移動失敗時はバックアップを本番へ戻す
- 成功時はバックアップを消す
- Windows 以外は一時ファイルを本番へ rename する。対象 OS は Windows
- 読み込み前、本番が無く `<name>.json.bak` があれば本番へ戻す。本番があれば何もしない
- 隔離は本番を `<name>.json.bad` へ rename する。`settings.json` は `settings.json.bad`、`memory.json` は `memory.json.bad` になる
- 項目意味は持たない

**Dependencies**
- Inbound: settings-memory の load/save (P0)
- Outbound: PathCatalog が決めたファイル位置 (P1)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface
```rust
fn store_json(path: &Path, text: &str) -> Result<(), String>;
fn restore_backup(path: &Path);
fn quarantine(path: &Path);
```
- Preconditions: store は書き込む文字列が確定していること。restore と quarantine は対象パスが決まっていること
- Postconditions: 成功時は本番が新しい内容。失敗時は可能な範囲で直前の本番が残る
- Invariants: 中身の検証はしない。隔離後の既定値復帰は呼び出し側

**Implementation Notes**
- Integration: settings-memory は load の先頭で restore を呼び、解釈失敗時に quarantine を呼ぶ
- Validation: 既存単体テストが置換後の内容と、欠落ファイルのバックアップ復元を確認する
- Risks: バックアップ削除失敗は現行どおり無視される。手順自体は変えない

## Data Models

### Domain Model
- AppDataRoot: アプリ専用ルート。配下パスの集約
- SandboxSeed: CLI 拒否設定。起動のたびに同梱内容で置き換わる
- UtteranceTemp: `tmp` 上の発話一時ファイル。本仕様は起動時削除だけを持つ
- SessionRecord: 未削除セッションの UUID 記録
- PromptHistory: CLI がサンドボックス作業場所ごとに持つ履歴。本仕様は削除だけを持つ
- JsonDocument: 設定または記憶のファイル。中身の型は隣接仕様

不変条件:
- 会話全文は AppDataRoot の永続文書にしない
- SessionRecord の名前は UUID
- PromptHistory の削除対象はサンドボックスに照合できたバケットだけ

### Logical Data Model

**Structure Definition**:
- ルート 1 に対し、sandbox / tmp / models / sessions は各 1
- settings.json と memory.json は各 0..1。未作成でも起動できる
- sessions 配下の SessionRecord は 0 件以上
- PromptHistory は CLI 側の 0 件以上のバケット。本仕様はサンドボックス一致分だけを対象にする

**Consistency & Integrity**:
- JSON 保存は一時ファイル経由。Windows ではバックアップ退避
- SessionRecord は CLI 削除と履歴削除の両方が成功するまで残す
- 起動時 ensure は種ファイルを常に同梱内容へ揃える

### Physical Data Model
ファイル配置のみ。データベースは使わない。

| 場所 | 役割 |
|------|------|
| `<root>/sandbox/.cursor/cli.json` | CLI 拒否設定 |
| `<root>/settings.json` | 設定。中身は settings-memory |
| `<root>/memory.json` | 記憶。中身は settings-memory |
| `<root>/tmp/utt-*` | 発話一時音声。起動時削除対象 |
| `<root>/tmp/tts-cancel` | 読み上げ取り消し印。起動時掃除の対象外 |
| `<root>/models` | 認識モデルキャッシュ |
| `<root>/tts.ps1` | 読み上げスクリプト |
| `<root>/sessions/<uuid>` | 未削除セッション記録 |
| `settings.json.tmp` / `settings.json.bak` / `settings.json.bad` | 設定の保存一時、バックアップ、隔離。実装は `with_extension` に `json.tmp` / `json.bak` / `json.bad` を渡す |
| `memory.json.tmp` / `memory.json.bak` / `memory.json.bad` | 記憶の保存一時、バックアップ、隔離。同じ拡張子規則 |

### Data Contracts & Integration

**API Data Transfer**
- IPC コマンド一覧の正本は character-shell にあり、本仕様はその表を参照する
- 隣接仕様へ渡すのはパスと、セッション警告の日本語文字列
- 起動時に決めたパスは `voice::Shared.paths` として共有する。型の所有者は voice-conversation

**Cross-Service Data Management**
- CLI 履歴は外部プロセスのファイル。本仕様は照合と削除だけを行う
- 認識サイドカーへはモデル置き場パスを環境変数で渡す

## Error Handling

### Error Strategy
起動を止める失敗と、記録して続ける失敗を現行どおり分ける。利用者向け文言は既存の日本語を維持する。

### Error Categories and Responses
**起動継続**:
- ensure 失敗: 標準エラーへ「設定フォルダを作れません」と記録し、起動継続
- 一時フォルダが読めない: 掃除せず継続
- 起動時セッション掃除で CLI が無い: 記録を残して継続

**会話ターン開始失敗**:
- セッション記録失敗: 「会話の削除予定を記録できません」を含む失敗を返す

**掃除警告**:
- 履歴削除失敗: 「CLI のプロンプト履歴を削除できませんでした。次回の起動時に再試行します」
- 返事ありかつ履歴未確認: 「CLI のプロンプト履歴を確認できませんでした。CLI の更新で保存場所が変わり、会話が残っている可能性があります」

**JSON**:
- 保存失敗: 呼び出し側へ文字列エラー
- 解釈失敗: 隔離し、呼び出し側が既定内容で続行

**資源**:
- 認識スクリプト欠落: 「音声認識スクリプトがありません」
- 認識準備の詳細手順は voice-conversation

### Monitoring
専用の監視基盤は持たない。起動時の ensure 失敗と認識準備失敗は標準エラーへ出す現行どおりとする。

## Testing Strategy

既存の `src-tauri` 単体テストを、as-is 契約の確認に使う。新規テスト追加は本仕様の実装対象にしない。

### Unit Tests
- JsonStore: 既存ファイルの置換後内容が新しい本文になる（8.1, 8.4）
- JsonStore: 本番欠落時にバックアップから復元する（8.5）
- ChildProcessGuard: 無関係な秘密情報らしい名前は除去し、`XAI_` 接頭辞と `PATH` は残す（6.1, 6.2）
- SessionJanitor: UUID 以外の残件を再試行対象にしない（5.12）
- SessionJanitor: サンドボックスに紐づく履歴だけを、最後の解放時に消す（5.4, 5.9）

### Integration Tests
- 起動後に sandbox/.cursor、tmp、models、cli.json、tts.ps1 が揃う（2.1, 2.2, 2.3）
- 起動後に `utt-` 一時ファイルが消え、`tts-cancel` は残る（4.1, 4.2）
- 設定・記憶の保存が JsonStore 経由で同じ場所へ書ける（8.1, 9.1）

### E2E
- 配布物または開発実行で認識スクリプトが解決できる（7.1, 7.2, 7.4）
- 会話ターン後にセッション記録とサンドボックス履歴が残らない（5.5, 5.10）

### Performance
- 起動時掃除は一時ファイルと残セッションに対する現行の同期／非同期分担を維持する。新しい性能目標は置かない

## Security Considerations
- サンドボックスではシェル、ファイル読み書き、Web 取得、MCP を拒否する
- 子プロセスへ秘密情報らしい環境変数を渡さない。CLI 認証用接頭辞は残す
- 会話全文をディスクへ残さない
- プロンプト履歴はサンドボックス一致分だけを消す
- 公開文書に秘密値や実ユーザーディレクトリを書かない

## Supporting References
- 調査の詳細は `research.md`
- サンドボックス種の正本は `src-tauri/sandbox-cli.json`
- 読み上げスクリプト種の正本は `src-tauri/tts.ps1`
