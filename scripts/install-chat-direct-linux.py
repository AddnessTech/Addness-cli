#!/usr/bin/env python3
"""Install an isolated Chromium profile and native hosts under a Linux user's home."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

ORG = r"[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}"
DOT = rf"https://chatgpt\.com/dots/{ORG}~[a-f0-9]{{32}}"
SOURCE = Path(__file__).resolve().parents[1] / "extensions" / "chat-direct"


def write(path, data, mode=0o600):
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        if isinstance(data, Path):
            with data.open("rb") as src:
                shutil.copyfileobj(src, f)
        else:
            f.write(data.encode())
        os.fchmod(f.fileno(), mode)
    os.replace(f.name, path)


def save(path, value):
    write(path, json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def install(base, cli, org, dot):
    if not re.fullmatch(ORG, org) or not re.fullmatch(DOT, dot):
        raise ValueError("Expected an organization UUID and a dot main conversation URL")
    if not cli.is_file() or not os.access(cli, os.X_OK):
        raise ValueError("Expected an executable Addness CLI")
    if "," in str(base) or "\n" in str(base):
        raise ValueError("Unsupported home directory")
    base.mkdir(mode=0o700, parents=True, exist_ok=True)
    if base.is_symlink() or base.stat().st_uid != os.getuid() or base.stat().st_mode & 0o077:
        raise ValueError("Expected a private directory owned by this user")
    base = base.resolve()
    ext = base / "extension"
    home = base / "home"
    config = home / ".addness" / "config.json"
    manifest = json.loads((SOURCE / "manifest.json").read_text())
    targets = manifest["content_scripts"][0]["matches"]
    targets[0] = dot
    if config.exists() and json.loads(config.read_text()).get("current_organization_id") != org:
        raise ValueError("This installation belongs to another organization")
    if (ext / "manifest.json").exists():
        old = json.loads((ext / "manifest.json").read_text())["content_scripts"][0]["matches"]
        if old != targets:
            raise ValueError("This installation belongs to another conversation")
    if not config.exists():
        save(config, {"current_organization_id": org})
    write(base / "addness", cli, 0o700)
    helpers = Path(__file__).resolve().parent / "chat-direct-linux"
    for filename in ("session", "setup", "addness-direct.service"):
        write(base / filename, helpers / filename, 0o600 if filename.endswith(".service") else 0o700)
    for filename in ("conversation.js", "worker.js"):
        write(ext / filename, SOURCE / filename)
    save(ext / "manifest.json", manifest)
    # Chromium derives the ID of an unpacked extension from its absolute path.
    digest = hashlib.sha256(os.fsencode(ext)).hexdigest()[:32]
    ext_id = digest.translate(str.maketrans("0123456789abcdef", "abcdefghijklmnop"))
    common = '''#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")"
base="$PWD"
export HOME="$base/home"
export XDG_CONFIG_HOME="$HOME/.config"
export XDG_CACHE_HOME="$HOME/.cache"
export XDG_DATA_HOME="$HOME/.local/share"
unset ADDNESS_API_TOKEN ADDNESS_API_URL ADDNESS_CACHE_DIR ADDNESS_ORG_ID
'''
    for agent in ("dots", "duet"):
        name = "com.addness.direct." + agent
        path = base / name
        write(path, common + f'exec ./addness chat direct --native --org {org} --agent {agent}\n', 0o700)
        save(home / ".config/chromium/NativeMessagingHosts" / (name + ".json"), {
            "name": name, "description": "Addness Direct " + agent,
            "path": str(path), "type": "stdio",
            "allowed_origins": ["chrome-extension://" + ext_id + "/"],
        })
    write(home / ".local/bin/xdg-open", r'''#!/bin/sh
set -eu
case "${1:-}" in
  https://www.addness.com/desktop/browser-auth\?*) ;;
  *) exit 1 ;;
esac
exec chromium --user-data-dir="$XDG_CONFIG_HOME/chromium" "$1"
''', 0o700)
    write(base / "cli", common + '''export PATH="$HOME/.local/bin:$PATH"
exec ./addness "$@"
''', 0o700)
    write(base / "browser", common + '''exec chromium --no-first-run --no-default-browser-check \\
  --user-data-dir="$XDG_CONFIG_HOME/chromium" --load-extension="$base/extension" \\
  ''' + " ".join("'" + url + "'" for url in targets) + "\n", 0o700)
    return base


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("addness", type=Path)
    parser.add_argument("organization")
    parser.add_argument("dot_url")
    args = parser.parse_args()
    if not sys.platform.startswith("linux") or os.getuid() == 0:
        parser.error("Run as an unprivileged Linux user")
    os.umask(0o077)
    try:
        print(install(Path.home() / ".local/share/addness-direct",
                      args.addness, args.organization, args.dot_url))
    except (ValueError, OSError) as error:
        parser.error(str(error))
