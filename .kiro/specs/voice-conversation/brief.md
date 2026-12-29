# Brief: voice-conversation

## Problem

このアプリの中心は、話す、聞く、考える、読み上げる、という短い会話ループです。キャンセル、無音、認識失敗、CLI 失敗の現行挙動が文書化されていないと、後からの変更で会話の約束が崩れます。

## Current State

`toggle_talk` が `idle` / `listening` / `thinking` / `speaking` を進める。聞き取り中の再操作で送信し、思考中・発話中の再操作で止めて聞き直す。マイク音声は 16kHz mono WAV にし、Node サイドカーで日本語認識する。短すぎる録音、無音、空の認識結果はキャプションで知らせる。返事は一人称、呼び方、記憶、起動中の直近会話、今回の発話を CLI へ渡し、最大 4 文を読み上げる。ツール呼び出しを検出したら中断する。「覚えておいて」で始まる発話は記憶へ追加する。応答後に CLI セッション掃除を依頼する。会話全文はディスクへ残さない。

## Desired Outcome

話す操作から返事の読み上げ、停止、失敗時のキャプションまでが、現行実装どおり要件と設計に固定されている。

## Approach

`voice`、`audio`、`stt`、サイドカー、`agent`、`speech`、`tts` を読み、会話ループの入力・出力・失敗時挙動を as-is で書く。窓のレイアウトや設定保存の詳細は隣接 spec に任せる。

## Scope

- **In**: 会話フェーズと `toggle_talk` / `buddy_state`、`BuddyView` と `buddy-state`、`voice::Shared` 型と `session` / `voice` / `stt` / `model`、録音と無音判定、サイドカー認識とモデル準備、プロンプト組み立て、CLI 呼び出しとストリーム制限、読み上げと音量、キャンセル、明示的な記憶依頼の判定、直近会話のメモリ保持、応答後のセッション掃除呼び出し、失敗時キャプション
- **Out**: 設定画面の編集 UI と設定の永続化、窓の装飾、話す操作の UI 呼び出し口、アプリデータ配置の詳細、`Shared.paths` / `Shared.settings` / `Shared.memory` の中身、`character-updated`、依存更新、会話ログの新規保存

## Boundary Candidates

- 会話フェーズ機械とキャンセル
- 録音と音声認識
- CLI 応答と読み上げ
- プロンプト文脈と直近ターン

## Out of Boundary

- 設定・記憶ストアの永続化ルール本体と `Shared.settings` / `Shared.memory`
- キャラクター窓のレイアウト、`BuddyView` の描画、話す操作の UI 呼び出し口
- IPC コマンド一覧の正本（character-shell）
- `character-updated` と `publish_images` / `current_images`
- サンドボックスの種付け手順そのものと `Shared.paths`
- テキストチャットやツール実行の許可

## Upstream / Downstream

- **Upstream**: local-runtime（パス、サイドカー、サンドボックス、掃除）、settings-memory（音量、一人称、呼び方、記憶）、character-shell（操作と状態表示）
- **Downstream**: 今後の会話品質や操作改善。現行 as-is の消費者はキャラクター窓

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: local-runtime（セッション掃除の実行、`Shared.paths`）、settings-memory（記憶追加の保存、`Shared.settings` / `Shared.memory`）、character-shell（`BuddyView` の表示、UI 呼び出し口、IPC 一覧の正本）。`BuddyView` 契約が変わると character-shell を再検証する

## Constraints

- モデルは現行どおり Grok 4.7 に固定する
- CLI ではシェル、ファイル操作、Web 取得、MCP を使わせない
- 会話の直近履歴は起動中のメモリだけに置く
- 読み上げは現行の Windows 音声合成を使う
