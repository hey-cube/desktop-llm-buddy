# Roadmap

## Overview

desktop-llm-buddy の既存実装を、現行挙動のまま as-is で文書化する。新しい機能追加や実装変更は対象にしない。利用者から見た責務で 4 つの spec に分け、起動基盤、設定と記憶、キャラクター窓、音声会話の順に境界を固定する。

## Approach Decision

- **Chosen**: 利用者から見た 4 領域への分割（local-runtime / settings-memory / character-shell / voice-conversation）
- **Why**: 既存挙動を追いやすく、今後の変更も領域ごとに spec を更新できる。単一 spec では要件が巨大になり、Rust モジュール単位では `voice` の共有状態で分割しすぎる
- **Rejected alternatives**: アプリ全体を 1 spec にまとめる案、`audio` / `stt` / `agent` などモジュール単位に細分化する案

## Scope

- **In**: 現行の起動、窓、設定、記憶、録音、音声認識、CLI 応答、読み上げ、キャンセル、掃除、同梱と配布の既存挙動
- **Out**: 未実装の変更予定、依存の更新、新規テスト追加、他 OS 対応、会話ログの永続化

## Constraints

- 対象は Windows 11。パス、プロセス終了、読み上げ、NSIS 配布は現行実装に合わせる
- 返事はログイン済み Cursor CLI 経由で、モデルは現行どおり Grok 4.7 に固定する
- 会話全文は保存しない。設定と記憶だけをアプリデータ配下へ置く
- 本体は GPL-3.0-or-later、同梱キャラクター素材は CC BY-SA 4.0。ライセンスを付け替えない
- 同梱依存の既知アドバイザリやバージョン遅れは、as-is 文書化の阻害にはしない。更新作業は別判断とする
- spec 本文は日本語

## Boundary Strategy

- **Why this split**: 起動と隔離、永続化、表示、会話パイプラインは変更理由が異なる。会話 spec が他領域を飲み込むと、設定や窓の変更まで巻き込む
- **Shared seams to watch**: `voice::Shared`（型は voice-conversation、フィールドは paths=local-runtime、settings/memory=settings-memory、session/voice/stt/model=voice-conversation）、IPC コマンド一覧の正本は character-shell、表示状態の正は voice-conversation で character-shell が消費する、`character-updated` は設定保存成功後に character-shell が消費する、立ち絵フォルダ検証、アプリデータパス

## Specs (dependency order)

- [x] local-runtime -- アプリデータ配置、サンドボックス、起動時準備と掃除、子プロセス制約。Dependencies: none
- [x] settings-memory -- 設定と記憶の検証・保存、設定画面での編集。Dependencies: local-runtime
- [x] character-shell -- キャラクター窓と設定窓の表示、立ち絵、最前面、操作の受け口。Dependencies: local-runtime, settings-memory
- [x] voice-conversation -- 話す操作から録音、認識、CLI 応答、読み上げ、キャンセルまでの会話ループ。Dependencies: local-runtime, settings-memory, character-shell
