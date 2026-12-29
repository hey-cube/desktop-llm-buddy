# Brief: character-shell

## Problem

利用者はデスクトップ上のキャラクターに話しかけ、状態を見て操作する。窓、立ち絵、キャプション、設定窓の開き方が曖昧だと、会話 spec が表示責務まで抱える。

## Current State

キャラクター窓は透明・フレームレスで、設定の倍率に応じた大きさ、最前面、ドラッグ移動ができる。待機と発話で立ち絵を切り替え、フェーズ名とキャプションを出す。「話す」ボタンと、窓にフォーカスがあるときの Space が会話トグルを呼ぶ。設定は別窓で、開いている間はキャラクター窓の最前面を外す。立ち絵は既定素材または設定フォルダから読み、検証に失敗するとエラーを出す。表示状態は `buddy-state` で受け、古い `seq` は捨てる。

## Desired Outcome

二窓の表示、立ち絵、操作の受け口、状態表示が現行実装どおり文書化されている。会話の中身の状態遷移は voice-conversation に残す。

## Approach

`index.html`、`settings.html`、`src/`、窓生成、立ち絵読み込み、表示用 IPC を読み、画面に出る挙動を as-is で書く。録音や CLI の内部手順は書かない。

## Scope

- **In**: キャラクター窓の生成と見た目、設定窓の開閉、最前面と倍率の反映、ドラッグ、立ち絵の読み込みと切替、フェーズとキャプションの表示、話すボタンと Space、設定窓の入力欄配置、`buddy-state` と `character-updated` の購読
- **Out**: 設定値の検証ルール本体、記憶の上限、録音、認識、CLI、読み上げ、セッション掃除

## Boundary Candidates

- キャラクター窓のライフサイクルと表示
- 設定窓の表示枠
- 立ち絵ファイルの読み込みと安全な受け渡し
- IPC コマンド一覧の正本と、会話トグル・設定窓・立ち絵の呼び出し口

## Out of Boundary

- `toggle_talk` の内部状態遷移
- 設定・記憶の永続化ルール
- アプリデータ配置
- 新しい画面やチャットログ UI の追加

## Upstream / Downstream

- **Upstream**: local-runtime（アプリデータ配置と実行時パス。本仕様は所有せず、既定の同梱立ち絵は使ってよい）、settings-memory（倍率、最前面、立ち絵フォルダ、設定・記憶の値）
- **Downstream**: voice-conversation（操作入力と状態表示）。本仕様は表示契約 `BuddyView` と `toggle_talk` を消費する

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: settings-memory（設定窓の中身）、voice-conversation（フェーズとキャプションの発生源）

## Constraints

- 本番 CSP は自己ソースと IPC に限る現行設定を維持する
- 立ち絵は検証済みパスからだけ読む
- フロントは表示と入力に留め、子プロセスを直接起動しない
