# Brief: local-runtime

## Problem

アプリは起動のたびに、作業用フォルダ、サンドボックス、一時ファイル、モデル置き場、読み上げスクリプトを用意し、前回残った一時データと CLI 痕跡を掃除する必要がある。ここが欠けると、会話も設定保存も安全な作業ディレクトリも成立しない。

## Current State

`paths` がローカルアプリデータ配下のアプリ専用フォルダを決め、起動時に sandbox、tmp、models、`tts.ps1`、`.cursor/cli.json` を用意する。一時ファイルを掃除し、`sessions` が CLI セッションと、サンドボックスに紐づくプロンプト履歴を削除する。子プロセス起動前に秘密情報らしい環境変数を落とし、ウィンドウなしで起動する。サイドカー資源の解決と JSON の原子的保存・退避もここにある。

## Desired Outcome

起動時の配置、掃除、サンドボックス種付け、子プロセス制約、パス解決が、現行実装どおり要件と設計に固定されている。後続 spec はこの基盤を前提にできる。

## Approach

既存の `paths`、`sessions`、起動処理、サンドボックス設定、配布リソース解決を読み、利用者から見える起動結果と、会話モジュールが依存する制約だけを as-is で文書化する。実装は変えない。

## Scope

- **In**: アプリデータ配置、ディレクトリ作成、サンドボックスと CLI 拒否設定、起動時の一時ファイル掃除とセッション掃除、環境変数の除去、子プロセス起動制約、サイドカーと読み上げスクリプトの配置、JSON 保存の共通手順、同梱リソースからの実行時解決
- **Out**: 設定項目の意味、記憶の編集 UI、窓の見た目、録音・認識・応答・読み上げの会話手順、依存更新

## Boundary Candidates

- アプリデータ上のパス決定と起動時の `ensure`
- CLI サンドボックスとセッション／プロンプト履歴の掃除
- 子プロセス向け環境と実行時リソース解決
- JSON の保存・バックアップ・隔離

## Out of Boundary

- 会話フェーズ機械と `toggle_talk`
- 設定値・記憶内容の検証ルール本体
- キャラクター窓のレイアウトと立ち絵描画
- NSIS 以外の配布方式の新設

## Upstream / Downstream

- **Upstream**: OS のローカルアプリデータ、同梱リソース、Cursor CLI のセッション配置
- **Downstream**: settings-memory、character-shell、voice-conversation

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: settings-memory（JSON ファイルの中身）、voice-conversation（掃除対象のセッション発生源）、character-shell（立ち絵の既定資源）

## Constraints

- Windows のローカルアプリデータを使う現行配置を変えない
- サンドボックスではシェル、ファイル読み書き、Web 取得、MCP を拒否する現行方針を維持する
- 会話全文をこの層で保存しない
