# Project Structure

## Organization Philosophy

層で分けます。Webview は薄い表示層、Rust が会話・永続化・子プロセスを持ち、音声認識だけを Node サイドカーへ出します。機能ごとのディレクトリ分割ではなく、Rust の責務モジュールと 2 画面のフロントで構成します。

## Directory Patterns

### Webview UI
**Location**: `/src/`, `/index.html`, `/settings.html`  
**Purpose**: キャラクター窓と設定窓の表示、入力、Tauri コマンド呼び出し  
**Example**: `character.ts` は `buddy-state` を購読し、古い `seq` を捨てる

### Desktop Core
**Location**: `/src-tauri/src/`  
**Purpose**: 起動、IPC、会話フェーズ、録音、認識、CLI、読み上げ、設定、記憶、パス  
**Example**: `voice.rs` が `toggle_talk` の状態遷移を持ち、録音や CLI は隣接モジュールへ委譲する

### Speech Sidecar
**Location**: `/sidecar/`  
**Purpose**: 常駐の音声認識ワーカー  
**Example**: `transcribe.mjs` がモデルを読み、認識結果を返す

### Bundled Assets
**Location**: `/assets/default/`, `/src-tauri/icons/`  
**Purpose**: 同梱の立ち絵とアプリアイコン  
**Example**: 既定の立ち絵は `idle.png` と `talk.png`

### Runtime Data
**Location**: OS のローカルアプリデータ配下（アプリ専用フォルダ）  
**Purpose**: 設定、記憶、一時ファイル、モデル、サンドボックス、読み上げスクリプト  
**Example**: リポジトリには置かず、起動時に `paths` が用意する

## Naming Conventions

- **Files**: Rust とフロントは機能名の短い識別子（`voice.rs`, `settings.ts`）
- **IPC**: コマンドと JSON フィールドは snake_case
- **Phases**: 小文字の英単語。フロントの型も同じ値を使う
- **Windows**: Tauri の window label は `character` と `settings`

## Import Organization

```typescript
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BuddyState, Settings } from "./types";
```

```rust
mod voice;
use crate::settings::Settings;
use crate::voice::Shared;
```

**Path Aliases**:
- フロントに `@/` エイリアスはない。相対 import を使う

## Code Organization Principles

- IPC の登録と窓の生成は `lib.rs` に集める
- 共有状態は `voice::Shared` に置き、各フィールドを `Mutex` で守る
- 新しい会話処理は、既存のフェーズ機械を迂回して UI から子プロセスを直接起動しない
- 永続化は設定と記憶に限り、会話全文をファイルへ書かない
- 立ち絵パスは正規化と配下チェックを通してから読む
- テストは対象モジュール末尾の `#[cfg(test)]` に置く
