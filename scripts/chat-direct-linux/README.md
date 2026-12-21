# Linux での受信と停止

専用の Linux ユーザーで Chromium と Addness CLI を動かします。サーバーでログインした本人の dot と Claude Duet のメイン会話に、本人の Addness メンション本文が残ります。回答は元の部屋の参加者全員に見えます。既存のブラウザプロファイルや鍵はコピーしません。

## 専用環境を作る

Linux 版 Chromium（拡張の読み込みに対応するビルド）、Python 3、ビルドした Linux 版 CLI が必要です。常時稼働用の例では systemd のユーザーサービス、Xvfb、xauth、Openbox、dbus-run-session と、設定画面を一時的に共有する TigerVNC の x0vncserver と vncpasswd を使います。Debian のパッケージ名は `chromium xvfb xauth openbox dbus-daemon tigervnc-scraping-server tigervnc-tools fonts-noto-cjk` です。

リポジトリのルートで一般ユーザーとして実行します。URL は本人の dot のメイン会話を指定します。組織と URL の異なるインストールによる上書きは拒否されます。

```sh
cargo build --release --locked
python3 scripts/install-chat-direct-linux.py target/release/addness '<組織UUID>' '<dotのURL>'
cd "$HOME/.local/share/addness-direct"
systemctl --user link "$PWD/addness-direct.service"
systemctl --user daemon-reload
systemctl --user start addness-direct.service
systemctl --user is-active addness-direct.service
loginctl show-user "$USER" -p Linger
```

サーバーをログアウトした後もユーザーサービスが維持されることを確認します。`Linger=no` であればサーバーの管理者にユーザーサービスの常駐設定を相談してください。既に常時稼働するデスクトップがあれば systemd を使わずにその画面で `./browser` を起動することもできます。

## 初回ログイン

1. 仮想画面を使う場合、サーバーの導入先で `./setup view` を実行します。一時的な画面共有用パスワードを設定します。表示されたソケットパスを次のコマンドに指定し、手元の端末で SSH 転送を開始します。サーバー側の VNC は専用の Unix ソケットのみを使います。

   ```sh
   ssh -N -o ExitOnForwardFailure=yes -L '127.0.0.1:15901:<表示されたソケットの絶対パス>' '<接続先>'
   ```

2. 手元の端末の VNC クライアントで `127.0.0.1` のポート `15901` を開きます。サーバーで別の SSH セッションを開き、導入先の `./setup login` を実行し、専用画面で Addness にログインします。既存デスクトップを使う場合はその端末で `./cli login` を実行します。`./cli status --json` で対象組織を確認します。ログイン画面の URL や認証情報は共有しないでください。
3. Chromium の対象の2つの会話で本人のアカウントにログインします。ログイン後に対象の URL を開き直し、会話内容とアカウントを確認して「Addness Direct」→「接続テストを送る」を選びます。計算問題が各会話に1件送られます。
4. 移行元の同じ AI で「Addness Direct を停止」を押します。前の接続が残る場合は約90秒待ちます。移行先で「待ち受けを開始」を押し、スマホからテスト用の部屋でメンションして回答を確認します。
5. ブラウザは開いたまま、VNC クライアントを閉じ、SSH 転送と `./setup view` をそれぞれ Ctrl+C で終了します。ブラウザの画面共有は不要になります。

## 復旧と停止

ブラウザの終了、サーバーの再起動、ログイン切れ、会話の移動、通信エラーで受信が止まった場合は、サービスと会話のログイン状態を確認し、必要に応じてサービスを起動して各タブで再度「待ち受けを開始」を押します。移行を戻す場合は新しい受信を止めてから元の環境で再開します。二重送信を避けるため、再送前には元の部屋と会話を確認してください。

停止は `systemctl --user stop addness-direct.service` です。登録を外す場合は `systemctl --user disable addness-direct.service` を実行します。専用のブラウザプロファイルと CLI の設定は `~/.local/share/addness-direct/` に残ります。廃止時はサービスを止める前に各アカウントからログアウトし、導入先のファイルと認証情報を適切に削除してください。
