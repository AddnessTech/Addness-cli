use anyhow::Result;

const SKILLS_PROMPT: &str = r#"# Addness CLI Skills

## Addnessとは

Addness（アドネス）は、Claude Code・CodexなどのAIエージェントとつないで使う、チーム向けの目標・タスク管理ツールです。
個人やチームのゴール（目標）をツリー構造で管理し、進捗の可視化・振り返り・コメントによるコミュニケーションを通じて目標達成を支援するプラットフォームです。

Addness CLIはターミナルからAddnessのゴール管理機能を操作するためのコマンドラインツールです。
すべてのデータ取得コマンドは `--json` フラグでJSON出力に対応しており、スクリプトやAIエージェントとの連携に適しています。

## Addnessの構造原理（理想 − 現在 = アクション）

ゴールは「理想の状態」と「現在の状態」のギャップを構造的に埋める仕組みです。

- **完了基準(DoD / `--description`)** = 理想の状態を記述する
- **説明(body)** = 現在の状態を記述する
- **子ゴール** = 理想と現在の差分を埋めるアクションとして分解したもの

この構造を再帰的に適用し、各階層で差分をアクションへ落として実行することで理想を達成します。
AIエージェントとして作業する際は、まずDoD（理想）を確認し、曖昧なら具体化してから差分を子ゴールへ分解してください。

補足:
- ゴールはタイトル名で呼び、IDは補助情報として扱ってください。
- ステータス `CANCELLED` は「中止」ではなく「一時停止」を意味します。親がCANCELLEDでも配下を勝手に動かさないでください。
- タスク・進捗・決定の真実源はAddnessです。ローカルメモではなくゴール／コメントに記録してください。

## 認証

```bash
# ブラウザ経由でログイン（推奨）
addness login

# 設定状態を確認
addness status
addness status --json

# 手動設定（API Key直接入力）
addness configure

# ログアウト
addness logout
```

## 組織管理

```bash
# 所属組織の一覧
addness org list
addness org list --json

# 現在の組織を表示
addness org current
addness org current --json

# 組織を切り替え
addness org switch <ORGANIZATION_ID>
```

## ゴール管理

```bash
# ゴールツリーを一覧表示（デフォルト深さ3）
addness goal list
addness goal list --depth 5
addness goal list --org <ORGANIZATION_ID>
addness goal list --json

# ゴールを作成
addness goal create --title "新しいゴール"
addness goal create --title "サブゴール" --parent <PARENT_GOAL_ID>
addness goal create --title "説明付き" --description "完了条件の説明"
addness goal create --title "新しいゴール" --json

# ゴールの詳細を取得
addness goal get <GOAL_ID>
addness goal get <GOAL_ID> --with-deliverable --with-comment
addness goal get <GOAL_ID> --json

# 子ゴールを取得
addness goal children <GOAL_ID>
addness goal children <GOAL_ID> --limit 50 --offset 0
addness goal children <GOAL_ID> --json

# サブツリーのプレビューを表示（標準では深さ2まで）
addness goal tree <GOAL_ID>
addness goal tree <GOAL_ID> --json

# 兄弟ゴールとその成果物を取得
addness goal siblings <GOAL_ID>
addness goal siblings <GOAL_ID> --limit 50
addness goal siblings <GOAL_ID> --json

# ゴールを検索
addness goal search <KEYWORD>
addness goal search <KEYWORD> --json

# ゴールのステータスやタイトルを更新
addness goal update <GOAL_ID> --status IN_PROGRESS
addness goal update <GOAL_ID> --status COMPLETED
addness goal update <GOAL_ID> --title "新しいタイトル"
addness goal update <GOAL_ID> --description "完了基準"
addness goal update <GOAL_ID> --body "現在の状態"
addness goal update <GOAL_ID> --body-file ./status.md
addness goal update <GOAL_ID> --due-date 2026-07-01
addness goal update <GOAL_ID> --clear-due-date
addness goal update <GOAL_ID> --status NOT_STARTED --title "タイトル変更" --json

# 完了が確認できた範囲だけ、子から親へまとめて完了（全階層・全ページ）
addness goal complete <GOAL_ID> --recursive --dry-run --json
addness goal complete <GOAL_ID> --recursive --json
addness goal complete <GOAL_ID> --recursive --exclude <FEEDBACK_GOAL_ID> --json
# 指定した1件だけを完了（未完了の子があると停止）
addness goal complete <GOAL_ID> --json
```

ステータスの選択肢: `NOT_STARTED`, `IN_PROGRESS`, `COMPLETED`, `CANCELLED`

`goal complete --recursive` は指定ゴールを含み、子一覧の全ページを全階層から取得して子から完了します。
`--exclude` は複数回指定でき、対象の未完了の枝と、それを含む親を未完了のまま残します。
失敗時は非ゼロで終了し、JSONに `completed_ids`・`failed_goal_id`・`error` を返します。
完了済みは再更新しないため、同じコマンドで残りを処理できます。
`--dry-run` は更新せず `planned` に子から親の順で対象を表示します。
`goal tree` / `goal get` の深さ2のプレビューを、配下すべての一覧とみなさないでください。

## コメント

```bash
# ゴールへのコメント一覧
addness comment list --goal <GOAL_ID>
addness comment list --goal <GOAL_ID> --json
addness comment list --goal <GOAL_ID> --resolved false --include-replies

# コメント詳細
addness comment get <COMMENT_ID>
addness comment get <COMMENT_ID> --json

# コメントを投稿
addness comment create --goal <GOAL_ID> --body "進捗報告です"
addness comment create --goal <GOAL_ID> --body "完了しました" --json
addness comment create --goal <GOAL_ID> --body-file ./comment.md
printf "確認お願いします" | addness comment create --goal <GOAL_ID> --body -
addness comment create --goal <GOAL_ID> --parent <COMMENT_ID> --body "返信です"

# 作業完了・確認依頼・ブロック通知を送る（対象ゴールへの通知用コメント + 端末通知）
addness notification send --goal <GOAL_ID> --kind done --body "作業が完了しました"
addness notification send --goal <GOAL_ID> --kind review --body "確認お願いします" --json
printf "完了しました" | addness notification send --goal <GOAL_ID> --kind done --body -
addness notification send --goal <GOAL_ID> --kind review --body "確認お願いします" --mention <ORG_MEMBER_ID>

# コメント編集・削除・解決
addness comment update <COMMENT_ID> --body "更新後の本文"
addness comment delete <COMMENT_ID> --force
addness comment resolve <COMMENT_ID>
```

## 組織

```bash
# 組織作成
addness org create --name "新しい組織" --type PERSONAL
addness org create --name "新しい会社" --type BUSINESS --team-scale 2_5 --switch
```

## PRリンク・進捗記録

```bash
# PRをゴールにリンク（成果物として登録）
addness link pr --goal <GOAL_ID> --url https://github.com/org/repo/pull/42
addness link pr --goal <GOAL_ID> --url <PR_URL> --name "PR #42: 機能追加"
addness link pr --goal <GOAL_ID> --url <PR_URL> --comment "実装完了"
addness link pr --goal <GOAL_ID> --url <PR_URL> --json

# 成果物を追加
addness deliverable add --goal <GOAL_ID> --link-url https://example.com --name "参考リンク"

# 進捗を記録（コメント + オプションでステータス更新）
addness link progress --goal <GOAL_ID> --message "設計レビュー完了"
addness link progress --goal <GOAL_ID> --message "実装完了" --status COMPLETED
addness link progress --goal <GOAL_ID> --message "着手開始" --status IN_PROGRESS --json
```

## チャレンジ

```bash
addness challenge list --json
addness challenge summary --json
addness challenge start <KEY> --json
addness challenge verify <KEY> <RUN_ID> --json
addness challenge complete <KEY> <RUN_ID> --manual-step <STEP_KEY> --json
addness challenge skip <KEY> --json
addness challenge unskip <KEY> --json
```

各操作は本人と対象組織に束縛された組織APIキーを使います。対応バックエンドが必要です。
開始は既存の開いた券を破棄するため、まず一覧の `openRun` を確認してください。
完了はサーバーの実績検証に従い、実際に終えたmanual手順だけを `--manual-step` で指定します。未達の手順を自動で完了扱いにはしません。
`--org` と `--platform pc|mobile` で対象を選べます。 `challenge count-roads` は到達済みの節目に加点する場合があります。

## 今日のtodo（今日のゴール）

その日に取り組むゴールを「今日のtodo」として読み書きします。

```bash
# 今日のtodoを一覧（サブコマンド省略時のデフォルト）
addness today
addness today list --json
addness today list --date 2026-06-29 --json

# 今日のtodoとしてゴールを追加（--parent 省略でルートゴール）
addness today add --title "設計レビューを終える"
addness today add --title "サブタスク" --parent <PARENT_GOAL_ID> --description "完了基準"

# 完了 / 再オープン / ステータス変更
addness today done <GOAL_ID>
addness today reopen <GOAL_ID>
addness today status <GOAL_ID> IN_PROGRESS
```

## 進捗サマリー

```bash
# ゴール全体の進捗サマリーを表示
addness summary
addness summary --depth 5
addness summary --json
```

## Addness Form

フォームの定義は JSON ファイルから渡します。作成時は `title` が必須です。更新時は最新の `revision` を `--revision` に指定し、ファイル側には含めません。管理用の取得コマンドには `--json` を付けてください。

```bash
addness form list --json
addness form list --goal <GOAL_ID> --query "アンケート" --limit 20 --json
addness form list --trash --json
addness form get <FORM_ID> --json
addness form create --definition-file ./form.json --json
addness form replace <FORM_ID> --revision 1 --definition-file ./form.json --json
addness form patch <FORM_ID> --revision 1 --definition-file ./changes.json --json
addness form publish <FORM_ID> --revision 2 --json
addness form close <FORM_ID> --revision 3 --json
addness form unpublish <FORM_ID> --revision 4 --json
addness form delete <FORM_ID> --json
addness form restore <FORM_ID> --json
addness form purge <FORM_ID> --json
addness form responses <FORM_ID> --limit 50 --json
addness form response <FORM_ID> <RESPONSE_ID> --json
addness form summary <FORM_ID> --json
addness form summary <FORM_ID> --submitted-at-from 2026-09-01T00:00:00+09:00 --submitted-at-before 2026-10-01T00:00:00+09:00 --json
addness form export-csv <FORM_ID> --output ./responses.csv --view labels --json
addness form delete-response <FORM_ID> <RESPONSE_ID> --json
addness form delete-all-responses <FORM_ID> --json
```

`list` と `responses` の結果に `nextCursor` がある場合、同じ絞り込み条件で `--cursor` を渡すと次ページを取得できます。`summary` も提出時刻の範囲で回答数・設問・クイズの集計を絞り込めます。CSV は既存ファイルを上書きしません。フォーム・回答の削除操作には確認が入り、削除後は復元できません。

## ゴール検出

```bash
# 現在のブランチからゴールIDを自動検出
addness detect-goal
addness detect-goal --json
```

ブランチ命名規則: `goal/<GOAL_ID>/description`

例: `goal/19453a2d-6524-4bbb-8e4f-f8fd69f3fce4/add-email-notifications`

## 必要な範囲だけを REST で取得する

`addness mcp` は撤去しました。CLIの専用コマンドがREST APIを直接呼びます。利用できる操作は `addness --help` と各サブコマンドの `--help` で確認し、未対応の操作を別経路へ自動で切り替えないでください。

```bash
# 本文と版を1回で取得（子孫・コメント・成果物は取得しない）
addness goal detail <GOAL_ID> --json
# 担当ゴールを1ページだけ取得。子目標数は必要時だけ --include-counts
addness member objectives <MEMBER_ID> --limit 100 --offset 0 --json
addness member objectives <MEMBER_ID> --include-completed --created-after 2026-11-01T00:00:00+09:00 --json
addness crm list --query 商談 --json
addness crm get <LIST_ID> --json
addness crm rows <LIST_ID> --limit 100 --json
addness quick-memo list --limit 20 --json
# 続きは応答のcursorを --cursor に渡す
# チャットの添付を保存して、画像表示ツールで読む
addness chat attachment --room <ROOM_ID> --message <MESSAGE_ID> --attachment <ATTACHMENT_ID> --output ./image.png --json
```

- 一覧・本文を短い間隔で繰り返し取得しない。取得済みの結果を作業中に使い、変更の確認が必要な時だけ読み直す。
- REST送信には接続先・APIキー単位で直近60秒60回・直近3600秒600回の上限がある。並列プロセスやコマンド変更でも共有される。ローカル上限・429のどちらで停止した場合も、表示された待機時間を守る。キャッシュを消したり、キー・保存先を変えたりして制限を回避しない。
- 429 の後は呼び出しを止め、表示された秒数以上待つ。CLIはサーバー指定を尊重した待機期限を同じAPIキーのプロセス間で共有する。直後に別コマンドや別プロセスで再実行しても通信しない。
- `member objectives` は既定で未完了・最大100件・子目標数なし。祖先や子孫は自動取得しない。返った `total` / `has_more` を確認し、必要な場合だけ `--offset` で次ページを読む。
- `crm get` は設定、`crm rows` は顧客行。行の続きを取るたびに設定を読み直さない。全ページを自動巡回しない。
- `goal detail` の本文はRESTの保存形式で返る。`goal get` は従来どおり子のプレビューも取得するので、本文だけ必要な時は `detail` を使う。

廃止済みの旧個人ドキュメント・旧スキル・Codexジョブ・共有ツリー・請求書・ゴールalias/recurring/duplicate・旧議事録APIは復活させていません。APIキーを受け付けない招待承諾やキー作成などはWeb画面で行ってください。コメントはv2、成果物とPRリンクは新Driveへ移行しています。`comment list-all` には `--author <ORG_MEMBER_ID>` が必須です。

## AIエージェント向けガイドライン

### 現行APIと移行先
- `execution generate` は廃止され、バックエンドは `RECURRING_GENERATION_REMOVED` を返します。テンプレートの定期ルーティンは `addness today planned --help` で確認してください。
- `goal-chat` / `todo-chat` / `thread` / `goal decompose` は、現行バックエンドに同じルートがないためCLIから削除されています。ゴール上の会話には `issue` または `comment`、AI診断には `core-values` / `master-plan`を使ってください。旧 `codex-job` も現行バックエンドから削除済みです。現行エージェント機能の専用CLIは未対応です。いずれも旧スレッドAPIと完全に同じ機能ではありません。ゴール分解APIの後継はないため、子ゴールは `addness goal create --parent <GOAL_ID>` で作成します。
- 旧 `kpi add/update/rm` は廃止しました。現行バックエンドのKPIはAnalytics Recipeを定義し、KPIツリーに配置し、Runで実績を記録する構造です。現行Analytics/KPIの専用CLIは未対応です。
- 403でレスポンスがJSONではない場合は、画面側と同じくWAF/セキュリティルールによるブロックの可能性があります。OWNER/EDITOR権限の変更では直りません。発生時刻と `Request path` を添えて運用担当に確認してください。
- `org get-context` / `set-context` / `context-revisions` は、backendが組織コンテキスト機能を撤去したためCLIから削除されています。保存内容がAddyの挙動に反映されなかった機能で、現行APIに直接の後継はありません。

### 作業開始時（必須）
1. `addness detect-goal --json` でブランチに紐づくゴールを確認してください。
2. ゴールが検出された場合、`addness goal get <ID> --json --with-deliverable --with-comment` で詳細を確認してから作業を開始してください。
3. ゴールが検出されない場合は、依頼中のゴールIDやキーワードで対象を絞ってください。作業開始のたびに組織全体の一覧を取り直さないでください。

### DoD（完了基準）の確認と具体化
- 取り組む前に、対象ゴールのDoD（`--description` の内容）が十分かを確認してください。
- 曖昧・不十分なら、人間に質問して具体化し、`addness goal update <ID> --description "..."`（または `--description-file`）で書き戻してください。勝手に確定しないでください。
- 作業環境・現在地・未完了点・次にやることは、コメントではなく `addness goal update <ID> --body "..."`（または `--body-file`）で現状欄に集約してください。
- 理想と現在の差分を埋めるアクションは、子ゴールとして `addness goal create --title "..." --parent <ID>` で分解してください。

### 作業中
- データ取得時は必ず `--json` フラグを使用してください。構造化データとして処理できます。
- 最初に `addness status --json` で認証状態を確認してください。
- 組織が未設定の場合は `addness org list --json` で一覧を取得し、`addness org switch <ID>` で設定してください。
- 決定や進捗は `addness comment create --goal <ID> --body "..."` に記録してください。コメント末尾にはAIであることが分かる署名（例: 「Codexより」）を付け、人間のコメントと区別してください。
- ユーザーへ作業完了通知を送りたい場合は `addness notification send --goal <ID> --kind done --body "..."` を使ってください。確認依頼は `--kind review`、ブロック中は `--kind blocked` です。対象ゴールへ通知用コメントを残し、同時に端末へ BEL/OSC 通知を送ります。TUI codex セッションでは `ADDNESS_GOAL_ID` があるため `--goal` を省略できます。

### 作業完了時
- 作業完了時は `addness link progress --goal <ID> --message "内容" --status COMPLETED` で進捗を記録してください。
- PRを作成した場合は `addness link pr --goal <ID> --url <PR_URL>` でゴールに紐づけてください。
- ゴールの更新後は `addness goal get <ID> --json` で結果を確認してください。
"#;

pub fn handle_skills() -> Result<()> {
    print!("{SKILLS_PROMPT}");
    Ok(())
}
