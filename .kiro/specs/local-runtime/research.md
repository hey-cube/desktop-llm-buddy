# Research & Design Decisions

## Summary
- **Feature**: `local-runtime`
- **Discovery Scope**: Extension（既存実装の as-is 文書化。新規機能ではない）
- **Key Findings**:
  - 起動基盤は `paths` と `sessions` に集約され、`lib.rs` の起動順が配置・掃除・読み込みを固定している
  - JSON の中身検証は settings-memory、会話手順は voice-conversation が持ち、本仕様はパス、種付け、掃除、子プロセス制約、保存手順だけを所有する
  - サンドボックス拒否は同梱 `sandbox-cli.json` の毎回上書きで維持され、会話側の CLI 引数拒否は voice-conversation 側の追加防御である

## Research Log

### 起動順とパス決定
- **Context**: 要件 1、2、4 が起動時の観測可能な結果を要求するため、現行の起動処理を確認した
- **Sources Consulted**: `src-tauri/src/lib.rs`, `src-tauri/src/paths.rs`
- **Findings**:
  - ルートは環境変数 `LOCALAPPDATA` 配下の `desktop-llm-buddy`。取得できないときは `temp_dir` 配下
  - `ensure` は `sandbox/.cursor`、`tmp`、`models` を作り、`cli.json` と `tts.ps1` を毎回上書きする
  - `sessions` ディレクトリは `ensure` では作らず、会話ターン開始時に作る
  - `ensure` 失敗時は標準エラーへ記録して起動を続ける
  - その後 `cleanup_temp`、`sessions::cleanup`、設定と記憶の読み込みが続く
- **Implications**: 設計は起動シーケンスを単一の順序として固定し、`sessions` の遅延作成を明記する

### サンドボックス種付け
- **Context**: 要件 3 の拒否方針が、どの同梱内容で実現されているかを確認した
- **Sources Consulted**: `src-tauri/sandbox-cli.json`, `src-tauri/src/paths.rs`, `src-tauri/src/agent.rs`
- **Findings**:
  - 書き出す内容は `allow: []` と、Shell / Read / Write / WebFetch / Mcp の deny
  - 会話呼び出し側でも `--deny` と作業ディレクトリ指定があるが、それは会話手順の防御であり本仕様の種付けとは別
- **Implications**: 本仕様は種ファイルの内容と毎回上書きだけを所有する。CLI 呼び出し引数は voice-conversation に残す

### 一時ファイル掃除
- **Context**: 要件 4 の掃除対象を実装どおりに限定する
- **Sources Consulted**: `src-tauri/src/paths.rs`, `src-tauri/src/voice.rs`
- **Findings**:
  - 起動時は `tmp` 直下の `utt-` 接頭辞ファイルだけを削除する
  - `tts-cancel` は掃除対象外
  - 会話中の WAV 作成と認識後削除は voice-conversation が行う
- **Implications**: 掃除対象を接頭辞で固定し、取り消し印や会話手順を飲み込まない

### セッションとプロンプト履歴
- **Context**: 要件 5 の記録、履歴削除、再試行条件を確認した
- **Sources Consulted**: `src-tauri/src/sessions.rs`, `src-tauri/src/voice.rs`, `src-tauri/src/agent.rs`
- **Findings**:
  - ターン開始時に UUID 名の空ファイルを `sessions` へ書き、進行中件数を増やす
  - 終了時、最後の進行中ターンならサンドボックスに紐づく `prompt_history.jsonl` を消す
  - 履歴ルートは `GROK_HOME` があればサンドボックス基準で結合し、なければユーザープロファイルの `.grok/sessions`
  - 履歴バケットは `.cwd` またはパーセントデコードしたディレクトリ名でサンドボックスと照合する
  - CLI の `sessions delete` が成功し、かつ履歴削除も成功したときだけ記録ファイルを消す
  - 起動時は履歴削除を先に試み、残記録をバックグラウンドで再削除する。CLI が無ければ再試行しない
  - `--all` のような非 UUID 名は再試行対象にしない
- **Implications**: SessionJanitor が記録・履歴・CLI 削除・再試行を所有する。呼び出しタイミングは voice-conversation

### 子プロセス制約
- **Context**: 要件 6 の環境変数除去と窓なし起動の適用範囲を確認した
- **Sources Consulted**: `src-tauri/src/paths.rs`, `src-tauri/src/agent.rs`, `src-tauri/src/stt.rs`, `src-tauri/src/tts.rs`, `src-tauri/src/sessions.rs`
- **Findings**:
  - 名前を大文字化し、`TOKEN` / `SECRET` / `PASSWORD` / `API_KEY` / `ACCESS_KEY` を含めば除去する
  - `CURSOR_` / `GROK_` / `XAI_` 接頭辞は残す
  - Windows では `CREATE_NO_WINDOW` を付ける
  - 適用先はモデル一覧、会話、セッション削除、認識、読み上げ、`taskkill`
  - 認識サイドカーだけ追加で `NODE_OPTIONS` を外す
- **Implications**: ChildProcessGuard を共通契約とし、`NODE_OPTIONS` 除去は認識起動の追加制約として記す

### 実行時リソース解決
- **Context**: 要件 7 の開発実行と配布後の解決順を確認した
- **Sources Consulted**: `src-tauri/src/paths.rs`, `src-tauri/src/stt.rs`, `src-tauri/tauri.conf.json`, `sidecar/transcribe.mjs`
- **Findings**:
  - debug かつリポジトリに `sidecar/transcribe.mjs` があればリポジトリを実行時ルートにする
  - なければ実行ファイル隣に同スクリプトがあればそのディレクトリ
  - どちらもなければリポジトリ位置を控えにする
  - サイドカーは `BUDDY_MODEL_CACHE` でモデル置き場をキャッシュにする
  - NSIS 配布はサイドカー、`package.json`、`node_modules`、ライセンス類を同梱する
- **Implications**: RuntimeResolver が解決順を固定する。モデル取得手順自体は voice-conversation

### JSON 保存手順
- **Context**: 要件 8 の原子的保存と、settings-memory との境界を確認した
- **Sources Consulted**: `src-tauri/src/paths.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/memory.rs`
- **Findings**:
  - 保存は `json.tmp` へ書き、Windows では既存を `json.bak` へ退避してから置換する
  - 置換失敗時はバックアップを戻し、成功時はバックアップを消す
  - 読み込み前、本番が無くバックアップがあれば戻す。本番があれば戻さない
  - 解釈失敗時は `json.bad` へ隔離する
  - 項目の丸め、件数、文字数は settings / memory 側
- **Implications**: JsonStore は手順だけを所有し、中身の意味は隣接仕様へ渡す

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| 現行のパス＋起動オーケストレーション | `paths` が配置と共通手順、`sessions` が痕跡掃除、`lib.rs` が起動順 | 既存境界と一致し、後続 spec が前提にしやすい | `lib.rs` に窓や IPC も同居する | as-is なので採用 |
| モジュール単位の細分化 | audio / stt / agent ごとに spec を分ける | ファイル対応は単純 | 利用者から見た起動責務が散る | roadmap で却下済み |
| 会話 spec へ統合 | 起動基盤を voice-conversation に含める | 呼び出し関係は追いやすい | 設定保存や窓まで巻き込む | 境界違反になる |

## Design Decisions

### Decision: 起動基盤を 6 コンポーネントで固定する
- **Context**: 配置、種付け、掃除、子プロセス、資源解決、JSON 手順は変更理由が近いが、隣接 spec との継ぎ目が異なる
- **Alternatives Considered**:
  1. `paths` を単一コンポーネントとして全部入れる
  2. ファイルごとにコンポーネントを切る
- **Selected Approach**: PathCatalog、StartupProvisioner、TempCleaner、SessionJanitor、ChildProcessGuard、RuntimeResolver、JsonStore のうち、起動用意は StartupProvisioner にまとめ、掃除は TempCleaner と SessionJanitor に分ける
- **Rationale**: 後続 spec が依存する契約（パス、JSON、掃除、子プロセス、資源）を名前で指せる
- **Trade-offs**: `lib.rs` は起動順の統合点として残し、窓生成は所有しない
- **Follow-up**: 実装変更は行わず、既存テストと起動結果で検証する

### Decision: サンドボックス種付けと会話時 CLI 引数を分離する
- **Context**: 拒否は設定ファイルと会話呼び出しの両方にある
- **Alternatives Considered**:
  1. 両方を local-runtime が所有する
  2. 種ファイルだけを所有する
- **Selected Approach**: 種ファイルの内容と毎回上書きを本仕様が所有し、会話時の `--deny` やストリーム処理は voice-conversation に残す
- **Rationale**: brief の In はサンドボックスと CLI 拒否設定であり、会話手順は Out
- **Trade-offs**: 拒否の全体像は 2 spec を合わせて読む必要がある
- **Follow-up**: 再検証トリガーに CLI 設定内容の変更を含める

### Decision: JSON 手順と中身検証を分離する
- **Context**: settings-memory は保存先として local-runtime に依存する
- **Alternatives Considered**:
  1. 設定・記憶の load/save 全体を本仕様へ含める
  2. 共通の保存・復元・隔離だけを含める
- **Selected Approach**: JsonStore が `store_json` / `restore_backup` / `quarantine` を所有し、項目意味は settings-memory
- **Rationale**: brief と settings-memory brief の境界と一致する
- **Trade-offs**: 読み込み失敗時の既定値復帰は隣接仕様の観測結果になる
- **Follow-up**: 拡張子 `json.tmp` / `json.bak` / `json.bad` を契約として固定する

## Risks & Mitigations
- `ensure` 失敗でも起動が続くため、後続の読み込みや会話が場所不足で失敗しうる — 現行どおり記録して継続することを設計に固定し、失敗を隠して成功扱いにしない
- 履歴ルートが CLI の保存場所変更に依存する — 確認できない場合の現行警告を要件どおり残す
- `GROK_HOME` が相対値のときサンドボックス配下を見る — 現行の結合規則を変えずに文書化する
- 公開リポジトリであるため、実ユーザーディレクトリや秘密値を spec に書かない — 環境変数と OS プロファイル位置で記述する

## References
- `.kiro/specs/local-runtime/brief.md` — 境界と as-is 方針
- `.kiro/steering/roadmap.md` — 4 spec 分割
- `.kiro/steering/tech.md` — Windows、CLI、子プロセス、NSIS
- `.kiro/steering/structure.md` — Runtime Data とモジュール配置
- `src-tauri/src/paths.rs` — パス、ensure、掃除、JSON、prepare、資源解決
- `src-tauri/src/sessions.rs` — セッション記録と履歴掃除
- `src-tauri/src/lib.rs` — 起動順
- `src-tauri/sandbox-cli.json` — 拒否設定
- `src-tauri/tts.ps1` — 読み上げスクリプト種
- `src-tauri/tauri.conf.json` — 配布リソース
