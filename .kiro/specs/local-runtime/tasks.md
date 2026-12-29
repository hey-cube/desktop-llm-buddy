# Implementation Plan

本計画は既存実装の as-is 検証である。アプリケーションのソースは変更しない。成果物は現行挙動が要件と設計に一致することの確認である。

- [x] 1. 検証の前提を揃える
  - `.kiro/specs/local-runtime/brief.md` の In / Out と、design の Boundary Commitments を読み、隣接仕様の領域を検証対象に含めない
  - `src-tauri` で既存の単体テストを実行できることを確認する
  - アプリケーションソース、配布設定、同梱スクリプトを変更しない
  - 完了時、検証対象が `paths`、`sessions`、起動順、サンドボックス種、読み上げスクリプト種、配布同梱に限られている
  - _Requirements: 9.4
  - _Boundary: PathCatalog, StartupProvisioner, TempCleaner, SessionJanitor, ChildProcessGuard, RuntimeResolver, JsonStore

- [ ] 2. 配置と起動用意を検証する
- [x] 2.1 アプリ専用パスの現行規則を確認する
  - ルートが `LOCALAPPDATA` 配下のアプリ専用フォルダであること、取得できないときは一時ディレクトリ配下であることを確認する
  - 配下の sandbox、settings.json、memory.json、tmp、models、tts.ps1、tmp/tts-cancel、sessions が固定されていることを確認する
  - 会話全文をこのルートの永続ファイルへ書かないこと、設定と記憶の項目意味をこの層が持たないことを確認する
  - 起動時に決めたパスが `voice::Shared.paths` に載ること、型 `voice::Shared` の所有者は voice-conversation であることを確認する
  - 完了時、パス決定が要件 1 の配置規則と一致している
  - _Boundary: PathCatalog
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 9.1, 9.3, 9.5

- [x] 2.2 起動時のフォルダ作成と種付けを確認する
  - 起動時に `sandbox/.cursor`、`tmp`、`models` が作られ、`sessions` はここでは作られないことを確認する
  - `cli.json` と `tts.ps1` が毎回同梱内容で上書きされることを確認する
  - サンドボックス設定の許可が空で、シェル、読み取り、書き込み、Web 取得、MCP が拒否されることを確認する
  - ensure 失敗時は記録して起動が続くこと、その後に設定と記憶の読み込みが行われることを確認する
  - 完了時、起動後の作業領域と種ファイルが要件 2、3、および読み上げスクリプト配置と一致している
  - _Depends: 2.1
  - _Boundary: StartupProvisioner
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 7.7

- [ ] 3. 掃除を検証する
- [x] 3.1 (P) 起動時の一時ファイル掃除を確認する
  - `tmp` 直下の `utt-` 接頭辞ファイルだけが削除対象であることを確認する
  - `tts-cancel` など他の項目、設定、記憶、会話全文がこの掃除の対象外であることを確認する
  - `tmp` を読めないときは掃除を打ち切り、起動を止めないことを確認する
  - 完了時、一時掃除の対象と失敗時継続が要件 4 と一致している
  - _Boundary: TempCleaner
  - _Requirements: 4.1, 4.2, 4.3, 4.4

- [ ] 3.2 (P) セッション記録と履歴掃除を確認する
  - ターン開始時の UUID 記録、記録失敗時のターン中止、終了時の履歴確認を確認する
  - 最後の進行中ターンだけがサンドボックス履歴を消し、他作業場所の履歴は残すことを確認する
  - CLI のセッション削除、履歴削除失敗時と履歴未確認時の警告、起動時再試行、CLI 不在時の記録残しを確認する
  - UUID 以外の残件を再試行しないこと、CLI 削除成功かつ履歴削除成功のときだけ記録を消すことを確認する
  - 完了時、セッション掃除の実行条件と警告が要件 5 および会話側との境界に一致している
  - _Boundary: SessionJanitor
  - _Requirements: 1.4, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 9.2

- [ ] 4. 子プロセス制約と資源解決を検証する
- [ ] 4.1 (P) 子プロセス起動制約を確認する
  - 秘密情報らしい環境変数が外れ、`CURSOR_` / `GROK_` / `XAI_` 接頭辞は残ることを確認する
  - Windows で窓なし起動になること、認識ワーカーから `NODE_OPTIONS` が外れることを確認する
  - モデル一覧、会話、セッション削除、認識、読み上げ、プロセス終了の各起動に制約が掛かることを確認する
  - 完了時、子プロセス制約が要件 6 と一致している
  - _Boundary: ChildProcessGuard
  - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5

- [ ] 4.2 (P) 実行時ルートと配布同梱を確認する
  - debug かつリポジトリに認識スクリプトがある場合、実行ファイル隣にある場合、どちらも無い場合の解決順を確認する
  - スクリプト位置が実行時ルート配下のサイドカーであること、欠落時は認識準備が失敗することを確認する
  - モデル置き場がキャッシュとして渡ること、NSIS 同梱がサイドカー、依存一覧、依存パッケージを含む現行対象であることを確認する
  - 完了時、資源解決と配布同梱が要件 7 と一致している
  - _Boundary: RuntimeResolver
  - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.8

- [ ] 5. JSON の保存・復元・隔離を検証する
  - 保存が `<name>.json.tmp` 経由であること、`settings.json` なら `settings.json.tmp`、`memory.json` なら `memory.json.tmp` になることを確認する
  - Windows では既存を `<name>.json.bak` へ退避してから置換することを確認する
  - 置換失敗時はバックアップを戻し、成功時はバックアップを消すことを確認する
  - 読み込み前の復元は本番欠落時だけ行い、解釈不能なら `<name>.json.bad` へ移すことを確認する
  - 項目意味、既定値、文字数、件数をこの手順が決めないことを確認する
  - 完了時、JSON 手順が要件 8 と settings-memory への受け渡し境界に一致している
  - _Boundary: JsonStore
  - _Requirements: 1.5, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 9.1

- [ ] 6. 起動統合と隣接境界を検証する
  - 起動順がパス決定、ensure、一時掃除、セッション掃除、設定・記憶読み込みであることを確認する。この起動順は本仕様が所有する
  - 設定の意味、窓と立ち絵、会話フェーズと一時 WAV 作成の所有者は隣接仕様であることを確認する
  - IPC コマンド一覧の正本が character-shell にあり、本仕様はその表を参照することを確認する
  - `apply_saved` が設定保存成功後の `lib.rs` 継ぎ目であり、窓反映のあと `voice::publish_images` が `character-updated` を出し、character-shell が購読することを確認する。保存成功の契機は settings-memory が文書化する
  - 完了時、起動順と隣接境界が要件 2.5 および 9 と一致し、アプリケーションソースは未変更である
  - _Depends: 2.2, 3.1, 3.2, 5
  - _Boundary: PathCatalog, StartupProvisioner, TempCleaner, SessionJanitor, JsonStore
  - _Requirements: 2.5, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6

- [ ] 7. 既存単体テストで契約を確認する
  - `src-tauri` で既存の単体テストを実行する
  - JSON 置換とバックアップ復元、秘密情報らしい環境変数の除去と接頭辞保持、UUID 以外の残件除外、サンドボックス履歴だけの削除が成功することを確認する
  - 完了時、既存テストが成功し、アプリケーションソースは未変更である
  - _Depends: 3.2, 4.1, 5
  - _Boundary: JsonStore, ChildProcessGuard, SessionJanitor
  - _Requirements: 5.4, 5.9, 5.12, 6.1, 6.2, 8.1, 8.4, 8.5
