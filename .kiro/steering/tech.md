# Technology Stack

## Architecture

Tauri 2 のデスクトップアプリです。見た目は Vite の Webview、会話制御と OS 連携は Rust、日本語音声認識は常駐 Node サイドカーが担当します。返事の生成は外部の Cursor CLI (`agent`) に任せ、読み上げは PowerShell の音声合成を使います。

対象は Windows 11 です。パス、プロセス終了、読み上げ、配布形式は Windows 前提で実装されています。

## Core Technologies

- **Language**: Rust 2021、TypeScript 5.9（strict）
- **Framework**: Tauri 2、Vite 7
- **Runtime**: Webview2、Node.js（`.node-version` で固定）、Cursor CLI

## Key Libraries

- `@tauri-apps/api`: コマンド呼び出しとイベント購読
- `cpal`: 既定マイクからの録音
- `@huggingface/transformers`: サイドカー上の Whisper 推論
- `rfd`: 立ち絵フォルダ選択
- `serde` / `serde_json`: 設定・記憶・IPC の JSON

## Development Standards

### Type Safety

TypeScript は `strict` です。IPC の設定・状態型は Rust の serde 名（snake_case）に合わせます。会話フェーズは `idle` | `listening` | `thinking` | `speaking` です。

### Code Quality

フロントに UI フレームワークはありません。重い処理は Rust 側の `spawn_blocking` に寄せ、Webview は表示と入力に留めます。ユーザー向けエラーは日本語の `String` で返します。

### Testing

Rust モジュールに `#[cfg(test)]` の単体テストがあります。`src-tauri` で `cargo test` を実行します。フロントと `sidecar/transcribe.mjs` に自動テストはありません。

## Development Environment

### Required Tools

- rustup（`rust-toolchain.toml` は stable / `x86_64-pc-windows-msvc`）
- Node.js（PATH 上の `node`）
- Tauri 2 の Windows 向け依存
- ログイン済み Cursor CLI（`agent`）

### Common Commands

```powershell
fnm use
npm install
npm run tauri dev
npm run build
```

Rust の単体テストは `src-tauri` で `cargo test` です。

## Key Technical Decisions

- 返事モデルは CLI の利用可能一覧から Grok 4.7 に固定する
- CLI の作業ディレクトリはアプリ専用サンドボックスとし、シェル・ファイル操作・Web 取得・MCP を拒否する
- 子プロセス起動前に、名前が秘密情報らしい環境変数を落とす。CLI 認証に必要な接頭辞は残す
- 音声認識モデルは初回起動時にローカルへ取得し、以後は端末内キャッシュを使う
- 会話の直近履歴はメモリ上だけに置き、設定と記憶だけをアプリデータ配下の JSON に保存する
- 本番 Webview の CSP は自己ソースと IPC に限定する
- 配布は NSIS。サイドカー、`package.json`、`node_modules` をリソースとして同梱する
