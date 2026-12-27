# Addness CLI

<p align="center">
  <img src="assets/addness-cli-demo.gif" alt="Addness CLI デモ" width="900">
</p>

Addness CLI is the command-line interface for [Addness](https://hp.addness.com/), a goal and task management tool for teams that works with AI agents such as Claude Code and Codex. Read and update goals, to-dos and comments from your terminal, scripts and CI. The rest of this README is in Japanese. English overview: https://hp.addness.com/connect/cli . To connect an AI over MCP instead, see https://github.com/AddnessTech/addness-mcp .

Addness CLI は、ローカルの開発環境・スクリプト・AIコーディングエージェントから Addness を操作するためのターミナルインターフェースです。Addness（アドネス）は、AIとつなぐチーム向けの目標・タスク管理ツールです（[製品サイト](https://hp.addness.com/ja)・[CLI の紹介](https://hp.addness.com/ja/connect/cli)・[MCP でつなぐ場合](https://github.com/AddnessTech/addness-mcp)）。

コマンドラインから離れることなく、ゴールの確認、進捗の更新、コメントの記入、組織の切り替え、プルリクエストと Addness の紐付けを行えます。

## 主な機能

- ターミナルから Addness のゴールを閲覧・確認する。
- スクリプトやローカルのワークフローからゴールのステータス・進捗を更新する。
- ゴールにコメントを作成する。
- GitHub のプルリクエストを Addness のゴールに紐付ける。
- 組織を切り替える。
- 自動化向けに機械可読な JSON 出力を使う。
- macOS・Linux・Windows 上で単一の Rust バイナリとして動作する。

## インストール

macOS・Linux:

```bash
curl -fsSL https://d22sm2skny3y0p.cloudfront.net/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://d22sm2skny3y0p.cloudfront.net/install.ps1 | iex
```

ソースから:

```bash
git clone https://github.com/AddnessTech/Addness-cli.git
cd Addness-cli
cargo build --release
```

### アップデート

```bash
addness update --check
addness update
```

v0.16.0以前は更新先が `cli.addness.com` に固定されています。上のインストールコマンドを一度実行して移行してください。認証情報・設定はそのまま使えます。v0.16.1以降はCloudFrontの配布URLから更新します。

更新は実行中のCLIの場所へ、確認したバージョンを指定して行います。ダウンロード・SHA-256・実行ファイルのバージョン検証に失敗した場合は更新を中断します。`--check` は確認のみで、インストールしません。

## ログイン

`addness login` を実行し、ブラウザでの認証フローを完了してください。

### 環境変数によるトークン認証（CI 向け）

ブラウザ認証が使えない CI 等では、環境変数で API トークンを渡して認証できます。
以下の環境変数が設定されている場合、`~/.addness/credentials.json` より **優先** されます:

| 環境変数 | 必須 | 説明 |
|---|---|---|
| `ADDNESS_API_TOKEN` | 必須 | Bearer トークン（発行済み API キー）。空文字・空白のみは未設定として扱われる |
| `ADDNESS_API_URL` | 任意 | API ベース URL。未設定時は既定の `https://vt.api.addness.com` |
| `ADDNESS_ORG_ID` | 任意 | 対象組織 ID。`--org` フラグ未指定時のデフォルト組織としても使われる |

```bash
ADDNESS_API_TOKEN=<api-key> ADDNESS_ORG_ID=<org-id> \
  addness goal create --title "CI から作成" --json
```

`ADDNESS_API_TOKEN` が未設定（または空白のみ）の場合は、従来どおり
`~/.addness/credentials.json` の資格情報が使われます。

DNS が制限された環境で `failed to lookup address information` が出る場合は、一時回避として
`ADDNESS_API_RESOLVE` で API ホストの解決先を固定できます:

```bash
ADDNESS_API_RESOLVE=vt.api.addness.com=<api-ip> addness goal get <goal-id>
```

IP は運用環境で変わる可能性があるため、通常は設定しないでください。

## REST に直接つながる CLI

CLI は各機能の REST API を直接呼び出します。`addness mcp` と MCP の初期化・カタログ取得・ツール実行は撤去しました。

```bash
# 本文と版だけを1回で取得（子孫や関連情報を読み足さない）
addness goal detail <GOAL_ID> --json
# 担当ゴールの1ページ。続きは --offset、完了分は --include-completed
addness member objectives <MEMBER_ID> --limit 100 --offset 0 --json
# リスト設定と顧客行を必要な時だけ取得
addness crm list --query 商談 --json
addness crm get <LIST_ID> --json
addness crm rows <LIST_ID> --limit 100 --json

# 自分のクイックメモと推薦の状態を1ページ取得
addness quick-memo list --limit 20 --json
# チャット画像を新しいファイルへ保存して表示ツールで開く
addness chat attachment --room <ROOM_ID> --message <MESSAGE_ID> --attachment <ATTACHMENT_ID> --output ./image.png --json
```

同じ接続先・APIキーのREST送信を、直近60秒で60回・直近3600秒で600回までに制限します。並列プロセスでも上限を共有し、成功する読み取りの無限ループも送信前に止めます。接続失敗や読み取りの再試行も回数に含みます。上限到達時は通信せず非ゼロ終了するため、表示された待機時間を守り、取得済みの結果を再利用してください。

429 を受けると `Retry-After`（秒数・HTTP日付）を尊重し、最低60秒の待機期限を保存します。待機後も429なら待機を倍増し、クライアント側の待機は最大1時間、サーバー指定がそれ以上ならそちらを優先します。同じ接続先・APIキーを使う次のCLIプロセスも、期限前は通信せず非ゼロ終了します。429の自動再送はしません。

待機状態はOSのキャッシュディレクトリ内 `addness/rate-limits` に保存します。`ADDNESS_CACHE_DIR` はCLI専用キャッシュの保存先を指定します。同じキーの自動処理では保存先を共有してください。キーの生値は保存しません。

変更点・取得範囲・未対応機能は [REST CLI への移行](docs/rest-cli-migration.md) を参照してください。

## 使い方

自分にアサインされたゴールを一覧表示する:

```bash
addness goal list --assigned-to me --status NOT_STARTED
```

スクリプトやエージェント向けに JSON 出力を使う:

```bash
addness goal list --assigned-to me --status NOT_STARTED --json
```

進捗を更新する:

```bash
addness goal update <goal-id> --status IN_PROGRESS
addness goal update <goal-id> --body "現在の状態や次にやること"
addness goal update <goal-id> --due-date 2026-07-01
addness comment create --goal <goal-id> --body "実装を開始しました"
```

完了が確認できたゴールと、その配下をまとめて完了する:

```bash
addness goal complete <goal-id> --recursive --dry-run --json
addness goal complete <goal-id> --recursive --json
# フィードバック待ちなど、未完了で残す枝をIDで指定する（複数指定可）
addness goal complete <goal-id> --recursive --exclude <feedback-goal-id> --json
```

`--recursive` は子一覧の全ページを全階層から取得し、子から順に完了して最後に指定ゴールを完了します。
`--exclude` で指定した未完了の枝と、それを含む親ゴールは未完了のままです。
途中で失敗した場合は完了済みIDと失敗したIDを表示して停止し、終了コードは非ゼロになります。
同じコマンドを再実行すると、完了済みゴールを飛ばして残りを処理します。
`--recursive` を省略すると指定した1件だけを完了し、未完了の子があれば停止します。
`goal tree` / `goal get` の子一覧は標準で深さ2のプレビューです。全件完了の対象確認には上記の `--dry-run` を使ってください。

プルリクエストを紐付ける:

```bash
addness link pr --goal <goal-id> --url https://github.com/org/repo/pull/42
```

リンク成果物を追加する:

```bash
addness deliverable add --goal <goal-id> --link-url https://example.com --name "参考リンク"
```

コマンドのヘルプを表示する:

```bash
addness --help
addness goal --help
addness org --help
addness comment --help
addness link --help
```

## チャレンジ

```bash
addness challenge list --json
addness challenge start <key> --json
addness challenge verify <key> <run-id> --json
addness challenge complete <key> <run-id> --manual-step <completed-step> --json
addness challenge --help
```

一覧の `openRun` を先に確認してください。開始すると既存の開いた券は破棄されます。
完了時には実際に終えた manual 手順を `--manual-step` で繰り返し指定し、その他の手順はサーバーが検証します。
`--org` と `--platform` で対象を選べます。対象組織に束縛された組織APIキーと、対応バックエンドが必要です。
`count-roads` は到達済みの節目に加点する場合があります。

## CLIコマンド一覧

主なコマンドグループの概要です。各コマンドのフラグとサブコマンドの詳細は
`addness <コマンド> --help` を、AIエージェント向けの網羅的な使い方は
`addness skills` を参照してください。

### 認証・設定

- `login` / `logout` / `status` / `configure` — ブラウザ認証・資格情報と API 設定の管理。
- `desktop-auth` — デスクトップ認証の browser handoff 補助操作。例: `addness desktop-auth redeem --start-token <token> --browser-nonce-hash <hash>`
- `update` / `completions` — CLI 自体の更新、シェル補完の生成。

### ゴール・成果物

- `goal` — ゴールの作成・更新・削除・ツリー表示・検索・アーカイブ・共有リンク。
  `goal report-schedule` で活動レポート配信を管理。予定の素材は `today planned --help` で確認。
- `deliverable` — 成果物（ドキュメント/リンク/ファイル）の管理。例: `addness deliverable list --goal <goal-id>`
- `assignment` — ゴールへのメンバー割り当て。
- `link` — GitHub PR や URL をゴールに紐付け。例: `addness link pr --goal <goal-id> --url <pr-url>`
- `summary` / `detect-goal` — 全ゴールの進捗サマリ表示、git ブランチ名からのゴール ID 検出。

### コミュニケーション

- `comment` — ゴールコメントの作成・一覧・リアクション・解決管理・投稿者別一覧。
  例: `addness comment list-all --author <member-id> --json`
- `issue` — Goal Issue（ゴール上の v2 チャットスレッド）とゴールセクションの管理。
  例: `addness issue list --goal <goal-id>`、`addness issue delete <issue-id> --goal <goal-id>`
- `chat` — 組織チャット（DM/グループのルーム・メッセージ・招待・横断検索）。
  例: `addness chat room list`
- `notification` — 通知の一覧・未読数・既読/未読管理・購読チャネル（Slack/Email/LINE/Discord）設定・作業通知送信。
  例: `addness notification count`

### 組織・メンバー

- `org` — 組織の CRUD・切り替え・タイムゾーン・ロゴ・オンボーディング課金/広告設定。
  例: `addness org get <org-id>`
- `member` — メンバーの一覧/検索/詳細・管理者権限・ピン留め・タグ・アバター・削除プレビュー。
  例: `addness member browse --limit 20`
- `invitation` — メール招待・招待リンクに加え、招待状況の確認。承諾・辞退・参加はWeb画面で行います。
  例: `addness invitation overview --json`
- `user` — 自分のプロフィール・ユーザー設定・所属組織の管理。例: `addness user me`

### 実行・計画（今日のタスク）

- `today` — 今日のゴールの読み書きに加え、`today todo`（今日の ToDo 行）、
  `today planned`（予定/定期/バックログの素材プール）、`today calendar`（外部カレンダーとヒートマップ）。
  例: `addness today todo list`
- `execution` — 実行タブのサマリ・実行レコードの更新/履歴・ゴール折りたたみ設定・
  アクティブハドル・Codex エージェントビュー。例: `addness execution summary`
- `meeting` — Huddle の状態/録音/招待と Meeting Bot。対応コマンドは `meeting --help` で確認。
- `activity` — メンバー別/ゴール別/組織全体のアクティビティログと集計。例: `addness activity list`
- `streak` — 連続達成ストリークの確認・フリーズ・復活・公開共有。例: `addness streak get`
- `challenge` — 自分のチャレンジの一覧・開始・進捗確認・完了。例: `addness challenge list --json`

### CRM

- `crm` — 閲覧可能な顧客リストの検索、設定の取得、顧客行のページ取得。例: `addness crm rows <list-id> --limit 100 --json`

### 個人スペース・横断機能

- `quick-memo` — 自分の保存済みメモと推薦状態を取得。`list --limit 20 --cursor <cursor> --org <organization-id> --json` でページ・組織を指定でき、後続ページは自動取得しない。
- `personal` — 個人組織の作成、組織横断の today 一覧・活動ヒートマップ。例: `addness personal today-list --json`
- `search` — 目標・コメント・メンバーの横断検索。例: `addness search "リリース" --json`
- `diagnosis` — 診断結果（ゴールスタイル・価値観・コアバリュー・マスタープラン）の保存・参照。
- `referral` — 紹介リンクの作成と紹介実績の確認。
- `media` — エディタ内インライン画像/動画のアップロードと表示 URL 取得。

## Dots・Claude Duet で本人宛のメンションに返信する（macOS / Chrome、試験機能）

Addness Direct は、この Mac の CLI と Chrome 拡張を直接つなぎます。本人が Addness チャットで自分の AI をメンションしたとき、そのメッセージ本文を指定の会話に送り、照合できた回答を元のスレッドに掲載します。**元の部屋の参加者全員が回答を読めます。** AI 側の会話にも送信内容が残ります。秘密情報を含む依頼には使わないでください。

1. `addness status --json` でログインと対象組織を確認します。Chrome から起動するため、ターミナルだけの環境変数に依存しないログイン設定が必要です。Addness の個人設定で利用する AI を有効にしてください。ほかの受信設定が有効だと接続できません。
2. このリポジトリで次を実行します。dot の URL は `https://chatgpt.com/dots/<UUID>~<会話ID>` 形式の本人のメイン会話を指定します。Duet の対象は `https://claude.ai/duet` 固定です。

   ```sh
   cargo build --release --locked
   scripts/install-chat-direct-macos.sh target/release/addness '<組織UUID>' '<dotのURL>'
   ```

3. Chrome の `chrome://extensions` でデベロッパーモードを有効にし、「パッケージ化されていない拡張機能を読み込む」で表示されたフォルダを選びます。Addness Direct の拡張機能 ID をコピーして登録します。

   ```sh
   scripts/install-chat-direct-macos.sh target/release/addness '<組織UUID>' '<dotのURL>' '<拡張機能ID>'
   ```

4. 本人のアカウントで対象の会話を再読み込みします。入力欄を空にして「Addness Direct」から「接続テストを送る」を選ぶと、その会話に計算問題を1通送ります。Addness への投稿はありません。実際の受信には会話ごとに「待ち受けを開始」を押します。

Mac を起動し、対象タブを開いたままにしてください。「Addness Direct を停止」、ページ移動、再読み込み、タブを閉じる操作で停止します。再開には改めて開始操作が必要です。ブラウザ側の表示変更、下書き、55秒以内に照合できない回答などで停止した場合、再送前に AI の会話と元の部屋を確認してください。

拡張には Addness の認証情報を渡しません。`addness chat direct --native` が組織と AI を固定して受信します。待機時の API 要求は約25秒に1回、2つの AI で合計約288回/時です。回答ごとに返信と次の受信が発生し、ほかの CLI コマンドと送信上限を共有します。受信の診断には `addness chat direct --org '<組織UUID>' --agent dots --once --json` が使えます。診断中も実際の依頼を受け取るため、拡張を停止し、依頼が来ない時間に実行してください。

削除時は受信を停止し、Chrome からこの拡張を削除します。ローカルのファイルは `~/Library/Application Support/Addness Direct/` と `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` 内の `com.addness.direct.dots.json`、`com.addness.direct.duet.json` です。

### 常時稼働する Linux に受信を移す（試験機能）

自分だけが使う Linux 上の Chromium に同じ拡張を導入できます。受信中はスマホからも Addness でメンションできます。PC の電源を切っても Linux 側の会話を開いておく必要があります。サーバー管理者はブラウザのログイン情報や CLI の認証情報にアクセスし得るため、信頼できる専用環境を使ってください。

手順は [Linux での受信と停止](scripts/chat-direct-linux/README.md) を参照してください。受信先は AI ごとに1つです。既存の接続は、新しい環境で接続テストが通ってから停止してください。

## TUI（ターミナル UI）

サブコマンドなしで起動すると、ゴールツリーを操作できる対話的な TUI が開きます:

```bash
addness
```

主な操作はアプリ内で `?` を押すとヘルプが表示されます。

### Codex / Claude Code の対応状況

v0.11.0 は Codex CLI **0.153.4**、Claude Code **2.1.266** で検証しています。

- Codex の `/model` / F2 から `gpt-6-astra`、`/reasoning` / F3 から `max` / `ultra` を選択できます。
  推論強度の対応範囲は使用モデルに従います。既定の `config` は上流設定を使用します。
- Claude の `/permissions auto` と `/permissions manual` に対応します。`auto` と `dontAsk` は別のモードです。
- Codex の `/sessions` は新しいページング履歴も取得し、`/rename` は上流の履歴名を更新します。
- 両バックエンドの `/add-dir list` / `/add-dir clear` を使用でき、常駐中の変更も次ターンへ反映します。
  Claude の追加先にある agent file の inline MCP を使うには、対象フォルダーで `claude` を
  対話起動してフォルダーの信頼確認を完了してください。

検証内容と上流機能との対応範囲は [互換性監査](docs/compatibility-2026-09-09.md) を参照してください。

### TUI 内での codex 連携

ゴール上でアクションメニュー（`o` または `Space`）から **「codexで作業」** を選ぶと、
選択中ゴールの文脈（タイトル・完了基準(DoD)・説明）を渡した状態で
[codex](https://github.com/openai/codex) を `codex exec --json` で起動し、
Addness 側の独自会話ペインに JSONL イベントを表示します。
起動直後は軽量コンテキストだけで即入力でき、実依頼を受けた時に必要に応じて
`addness goal get --json --with-deliverable --with-comment` で対象ゴールを読みます。
実装・バグ修正・リファクタ・ドキュメント/設定変更・テスト追加の依頼では、TUI が
「必須小ゴールゲート」を Codex に渡します。Codex は最初のファイル変更より前に、
選択中ゴールの直下へ今回の作業用子ゴールを1件作成し、DoD・対象ファイル・方針・検証方法を
記録してから実装します。同じ依頼の継続ターンでは既存の作業中子ゴールを使い、重複作成しません。
子ゴールの作成または記録に失敗した場合は、コード変更を行わず停止して失敗内容を報告します。
長い運用ルールはチャット本文ではなく `developer_instructions` に渡します。
codex は Addness をその組織/プロジェクト専用の
作業DBとして読み、DoD や子ゴール分解の不足を確認します。Addness への書き込みは、
追加の子ゴール作成やコンテキスト書き込みが必要な時は、軽量/低コストの記録専用
サブエージェントへ委任するよう `developer_instructions` で指示します。
codex は Addness を「タスク DB」として扱い、`addness` CLI 経由で DoD の具体化・
子ゴール作成・進捗コメントを書き戻します。
左の Addness ペインには、対象ゴールのステータス、DoD、子ゴール、コメント数、
Addness への更新ログがライブ表示されます。更新ログは `body`、`DoD`、子ゴール、
コメント/通知、成果物など、どの領域が動いたか分かる文言で出ます。
codex の終了時またはペインを閉じる時には、作業フォルダ・ブランチ・git status・
diff stat が対象ゴールの body に自動記録されます。
codex が作業完了を通知したい時は
`addness notification send --kind done --body "実装が完了しました"` を使えます。
確認依頼は `--kind review`、ブロック中は `--kind blocked` です。TUI から起動した
codex では対象ゴール ID が環境変数で渡されるため、`--goal` は省略できます。
通知は Addness には対象ゴールのコメントとして残し、同時に TUI が動いている端末へ
BEL/OSC で送ります。

`codex exec` は非対話ターン実行のため、Codex TUI そのものの見た目や承認UIは使いません。
Addness 側では会話履歴・スクロール・入力欄を保持し、各入力ごとに 1 ターン実行します。
2 ターン目以降は `codex exec resume <thread_id> --json` で同じ Codex セッションを継続します。
Codex が実行したコマンドやツール実行の開始・終了・出力イベントは、Addness 側の履歴に
`Tool` 行として表示されます。履歴上部には現在状態、表示フィルタ、検索語、thread id、
履歴保存状態を固定表示します。
Codex 起動中は左上の「Codex 作業ダッシュボード」に短い操作一覧が常時表示され、
詳細な一覧は `Ctrl-?` で開けます。
`/goal <目標>` で Addness 側の Goal mode を開始できます。目標を永続化するだけでなく、
その場でエージェントへ送信して着手させます（ターン実行中なら次ターンへ予約されます）。
以後の `codex exec` ターンにもその永続目標が注入されます。
登録だけして送信したくない場合は `/goal set <目標>` を使います。
引数なしの `/goal` と `/goal show` は現在の目標を表示、`/goal pause` / `/goal resume` は
一時停止/再開、`/goal clear` は解除です。
`/status` と `/help` で現在状態と slash 一覧を確認できます。
`/bypass`（または `F8`）で承認・サンドボックスを完全スキップする危険モードを ON/OFF できます
（codex は `--dangerously-bypass-approvals-and-sandbox`、Claude Code は
`--dangerously-skip-permissions` 相当。両バックエンド共通の入口で、`/bypass status` で現在値を確認できます）。
実行中ターンは `Ctrl-C` で中断できます。`exec` モードでは承認待ちを同一ターン内で
Addness 側に差し戻す経路がないため、追加承認が必要な操作は Codex の失敗/エラーイベントとして表示されます。

### エージェント実行状況の可視化

エージェントの実行中は、履歴とステータス行に「今なにをしているか」がライブ表示されます:

- 実行中の直近ツール（コマンド実行・ファイル変更など）を 1 行で常時表示します。
  ファイル変更（FileChange）イベントも「今」表示に即時反映されます。
- 実行中はスピナーで動作中であることを示し、承認待ちになると強調表示に切り替わり、
  応答がないまま放置されると端末へ BEL/OSC で再通知します。
- 恒常的なステータス表示（status_note）と直近の作業アクション（work_action）は分離して
  管理されるため、「直前に何をしたか」と「今何をしているか」が混ざりません。
- 現在の作業対象はゴール階層のパンくずとして表示されます。
- エージェントがサブエージェントを起動した場合は、稼働状況パネルに各サブエージェントの
  状態が一覧表示されます。実行中は黄、完了は緑、失敗は赤で色分けされ、パネルが低いときでも
  最低 1 件は表示されます。
- サブエージェントとバックグラウンドタスクの起動・完了は `sub |` 行として履歴本文にも
  残ります。この行は表示フィルタ（`Ctrl-T`）が「会話」でも「実行」でも消えません。
- 実行中サブエージェントがある間は、ヘッダの「今」欄に件数と最新の 1 件が添えられます。

codex 終了後は還流バーのキーで成果を Addness に反映できます:

- `c` … 作業差分をプリフィルした進捗コメントを投稿
- `s` … ゴールのステータスを変更
- `d` … 成果物を登録
- `v` … `codex exec`（read-only）で各 DoD 項目の達成可否を自動判定し、契約ペインにチェック
- `Ctrl-?` … codex 起動中の操作方法一覧を表示 / 閉じる
- codex 画面上でのトラックパッド/ホイール … ポインタ下の codex 履歴 / Addness 枠をスクロール
- `Ctrl-T` … codex 履歴の表示を `All` / `Talk` / `Tools` / `Errors` で切り替え
- `Ctrl-F` … codex 履歴検索を開始、`Enter` / `Esc` で検索入力を終了
- `Ctrl-L` … codex 履歴検索を解除
- `Alt-e` … 最新または表示中の turn を開閉
- `Ctrl-O` … 入力可能な状態でも最新の turn を開閉
- `Enter` / `Space` … 履歴を見ている時、codex 終了後、または入力欄が空の時に表示中の turn を開閉
- `1`〜`9` / `Ctrl-1`〜`Ctrl-9` … 履歴を見ている時は数字、いつでも `Ctrl-数字` で指定番号の turn を直接開閉
- `e` … 履歴を見ている時または codex 終了後、表示中の turn を開閉
- `E` / `Ctrl-E` … 古い turn の一括開閉
- `/goal <目標>` … Goal mode を開始してそのまま着手し、以後の Codex ターンへ永続目標を注入
- `/goal set <目標>` … Goal mode の目標を登録するだけで送信しない
- `/goal show` / `/goal pause` / `/goal resume` / `/goal clear` … 表示 / 一時停止 / 再開 / 解除
- `/status` / `/help` … Addness側Codexセッション状態 / slash コマンド一覧
- `F12` … 実行中の codex を終了して戻る / `Esc`・`q` … ペインを閉じる

codex 枠の履歴は Addness 側でも `~/.addness/codex-sessions/` に JSONL 保存されます。
表示用ログに加えて raw stdout/stderr イベントも残すため、Codex TUI のスクロールバック量には依存しません。
保存量は既定で最大 20,000 レコードまたは約 20MB です。
画面上では古い行を薄く表示し、取得データやツール出力は行数・文字数・短いプレビューに省略します。
`cargo test` / `cargo clippy` / `cargo build`、`git diff`、Addness の JSON 取得結果は、
生出力より先に結果サマリを表示します。

前提:

- 各ユーザーの環境に [codex](https://github.com/openai/codex) がインストールされ、ログイン済みであること
  （未インストールの場合はその旨を案内し、TUI はクラッシュしません）。
- 別パスの codex を使う場合は環境変数 `ADDNESS_CODEX_BIN` で実行ファイルを指定できます。
- macOS・Linux で動作します（Windows は未検証です）。

## 開発

Addness CLI は Rust で書かれています。

```bash
cargo build
cargo run -- --help
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

## コントリビューション

コントリビューションは GitHub のプルリクエストで歓迎しています。PR を作成する前に、開発環境のセットアップ・レビューの方針・マージのルールについて [CONTRIBUTING.md](CONTRIBUTING.md) を読んでください。

Issue やプルリクエストに、シークレット・ローカル設定・顧客データ・非公開のスクリーンショットを含めないでください。

## セキュリティ

脆弱性は公開の GitHub Issue で報告しないでください。非公開での報告手順については [SECURITY.md](SECURITY.md) を参照してください。

## サポート

再現可能なバグ・機能要望・ドキュメントの問題には GitHub Issues を利用してください。記載すべき内容は [SUPPORT.md](SUPPORT.md) を参照してください。

## ライセンス

Addness CLI は [MIT License](LICENSE) の下で公開されています。

Copyright (c) 2026 Addness.
