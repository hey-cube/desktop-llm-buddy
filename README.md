# desktop-llm-buddy

Windows 11 上で気軽におしゃべりを楽しめるデスクトップマスコット。

## 事前準備

[Tauri の事前準備](https://v2.tauri.app/ja/start/prerequisites/)に従って、Windows 向けの依存関係を入れてください。`rust-toolchain.toml` は rustup の形式なので、Rust は rustup で入れてください。

[Cursor CLI](https://docs.grok.com/build/overview#install) を入れ、ログインしてください。アプリは `agent.exe` を PATH、`%USERPROFILE%\.grok\bin`、`%USERPROFILE%\.local\bin`、`%LOCALAPPDATA%\cursor-agent` から探します。

音声認識には Node.js を使います。インストーラーで入れた場合も、`node` が PATH から実行できる必要があります。

## 動かし方

```powershell
fnm use
npm install
npm run tauri dev
```

初回の起動時に、日本語の音声認識モデルをローカルへダウンロードします。マイクはボタンか、ウィンドウにフォーカスがあるときの Space で使います。もう一度押すと、そこまでの音声を送って返事を読み上げます。返事の途中でもう一度押すと、読み上げを止めて聞き直します。

返事は、ログイン済みの Cursor CLI (`agent`) に、Grok 4.7 へ固定して送ります。作業ディレクトリはアプリ専用の空フォルダで、シェル・ファイルの読み書き・Web 取得・MCP は拒否します。発話と、設定画面に書いた記憶は、その CLI 経由でモデルへ渡ります。アプリは会話の全文を保存せず、起動中の直近だけをメモリに置きます。CLI が作るセッションと、アプリ専用フォルダに紐づく CLI のプロンプト履歴は応答のたびに削除し、消し損ねた分は次回の起動時に削除します。

## ライセンス

Copyright (C) 2026 Shota Nakahara

アプリ本体は [GPL-3.0-or-later](LICENSE) です。キャラクター素材（`assets/default/` と `src-tauri/icons/`）は [CC BY-SA 4.0](LICENSE-ASSETS) です。範囲と第三者の条件は [NOTICE](NOTICE) を見てください。
