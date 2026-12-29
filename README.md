# みことば字幕（試作）

教会の説教を、大きな字幕でその場に映す Windows アプリです。macOS 用の「おおきな字幕」を、低スペックの Windows PC でも動くように Tauri v2 で作り直しました。
教会の説教で出てくる言葉を正しく出すため、Haas-ja v1.5 のキーワード（カスタム語彙）を設定画面で編集できます。

## 構成

- `src-tauri/src/speech.rs`: speech.cpp（libspeech）の C API を呼ぶ部分と、60 秒ごとにストリームを作り直す `Transcriber`
- `src-tauri/src/audio.rs`: マイク入力（cpal）と、16 kHz モノラルへの変換
- `src-tauri/src/paragraphs.rs`: 1 文を 1 段落にまとめる処理
- `src-tauri/src/main.rs`: 音声認識をすべて 1 本のスレッドで順番に処理する部分
- `src/`: 画面（HTML・CSS・JS。ビルドの手順はありません）

## 動かす

[mise](https://mise.jdx.dev/) で Node.js と Rust の版をそろえます。Windows と Mac で同じ手順です。

```sh
mise install      # Node.js 22 と Rust 1.98.1 を入れる
mise run setup    # speech.cpp 0.20.3 を vendor/speech に取得し、npm の依存を入れる
mise run dev      # 開発モードで起動する
mise run test     # Rust のテスト
mise run build    # インストーラーを作る
```

Windows では setup が `scripts/fetch-speech.ps1`、Mac では `scripts/fetch-speech.sh`（Apple Silicon 用の Metal 版）を使います。

モデル `Haas-629M-ja-v1.5-Q4_K.gguf`（約 380 MB、[Hugging Face](https://huggingface.co/sakasegawa/Haas-ja-v1.5-GGUF)）は、
初めて起動したときに画面のボタンを押すとダウンロードされます。ボタンを押すまで通信はしません。
取得したファイルは SHA-256 で照合してから `%APPDATA%\com.tataeru.mikotoba-jimaku\` に置きます。
インターネットにつながらない PC では、このファイルを手で同じ場所に置いてください。環境変数 `MIKOTOBA_MODEL` で場所を変えられます。
実際にダウンロードできるかは `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored` で確かめられます。

## キーワードの書き方

1 行に 1 つ、`正しい表記=字幕で間違って出た書き方,よみ` と書きます。
ひらがなの読みを書くだけでは、モデルが漢字で書き間違える言葉（聖霊→精霊）は直りません。間違って出た表記を `=` の右側に足すと直ります。

## 録音で確かめる

```sh
MIKOTOBA_DEMO=talk.wav MIKOTOBA_KEYWORDS=$'聖霊=精霊' npm run tauri dev
```

16 ビット PCM の WAV をマイクの代わりに実時間で流します。終わると認識結果を標準出力に書きます。

## インストーラーを配る

`src-tauri/tauri.conf.json` の `version` を上げてコミットし、同じ番号のタグを push します。

```sh
git tag v0.2.0 && git push origin v0.2.0
```

GitHub Actions がインストーラーをビルドして、Releases に下書きとして載せます。中身を確かめてから公開してください。
署名はしていないので、初回の起動時に SmartScreen の警告が出ます。

## ライセンス

MIT。同梱する [speech.cpp](https://github.com/nyosegawa/speech.cpp) は MIT、モデル Haas-ja v1.5 は Apache-2.0 です。
