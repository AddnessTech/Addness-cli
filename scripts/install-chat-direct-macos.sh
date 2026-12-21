#!/bin/bash
# Usage: install-chat-direct-macos.sh <built-addness> <organization-uuid> <dot-url> [chrome-extension-id]
set -euo pipefail
umask 077
[[ $(uname -s) == Darwin && $# -ge 3 && $# -le 4 && -x "$1" ]] || exit 2
[[ $2 =~ ^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$ ]] || exit 2
[[ $3 =~ ^https://chatgpt\.com/dots/[0-9a-f-]{36}~[0-9a-f]{32}$ ]] || exit 2
if [[ $# == 4 ]]; then [[ $4 =~ ^[a-p]{32}$ ]] || exit 2; fi
base="$HOME/Library/Application Support/Addness Direct"
hosts="$HOME/Library/Application Support/Google/Chrome/NativeMessagingHosts"
source_dir="$(cd "$(dirname "$0")"/../extensions/chat-direct && pwd)"
mkdir -p "$base/extension"
install -m 700 "$1" "$base/addness.new"
mv -f "$base/addness.new" "$base/addness"
for file in manifest.json conversation.js worker.js; do
  install -m 600 "$source_dir/$file" "$base/extension/$file"
done
echo "$base/extension"
sed -i '' "s|https://chatgpt.com/dots/SET-YOUR-DOT-URL|$3|" "$base/extension/manifest.json"
[[ $# == 4 ]] || exit 0
mkdir -p "$hosts"
for agent in dots duet; do
  name="com.addness.direct.$agent"
  path="$base/$name"
  printf '%s\n' '#!/bin/sh' 'cd "$HOME/Library/Application Support/Addness Direct" || exit 1' "exec ./addness chat direct --native --org $2 --agent $agent" > "$path.new"
  chmod 700 "$path.new"
  mv -f "$path.new" "$path"
  /usr/bin/plutil -create xml1 "$hosts/$name.json.new"
  /usr/bin/plutil -insert name -string "$name" "$hosts/$name.json.new"
  /usr/bin/plutil -insert description -string "Addness Direct $agent" "$hosts/$name.json.new"
  /usr/bin/plutil -insert path -string "$path" "$hosts/$name.json.new"
  /usr/bin/plutil -insert type -string stdio "$hosts/$name.json.new"
  /usr/bin/plutil -insert allowed_origins -json "[\"chrome-extension://$4/\"]" "$hosts/$name.json.new"
  /usr/bin/plutil -convert json "$hosts/$name.json.new"
  mv -f "$hosts/$name.json.new" "$hosts/$name.json"
done
