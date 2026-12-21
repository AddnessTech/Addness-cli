"""Run on Linux as a regular user with the built Addness CLI as the sole argument."""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import uuid

INSTALLER = Path(__file__).with_name("install-chat-direct-linux.py")
CLI = Path(sys.argv[1]).resolve()
ORG = str(uuid.uuid4())
DOT = f"https://chatgpt.com/dots/{uuid.uuid4()}~{uuid.uuid4().hex}"


def check_host(base, agent, env):
    name = "com.addness.direct." + agent
    host = base / "home/.config/chromium/NativeMessagingHosts" / (name + ".json")
    data = json.loads(host.read_text())
    digest = hashlib.sha256(os.fsencode(base / "extension")).digest()[:16]
    ext_id = "".join(chr(ord("a") + n) for b in digest for n in (b >> 4, b & 15))
    assert data["allowed_origins"] == [f"chrome-extension://{ext_id}/"]
    assert data["path"] == str(base / name)
    with subprocess.Popen([data["path"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          env=env) as proc:
        def exchange(message):
            encoded = json.dumps(message).encode()
            proc.stdin.write(struct.pack("=I", len(encoded)) + encoded)
            proc.stdin.flush()
            size, = struct.unpack("=I", proc.stdout.read(4))
            assert 0 < size <= 128 * 1024
            return json.loads(proc.stdout.read(size))

        request = exchange({"ready": agent, "test": True})
        assert request["status"] == "request" and request["agent"] == agent
        for value in (ORG, DOT, "test-only-key"):
            assert value not in request["prompt"]
        marker = request["marker"]
        result = exchange({"answer": f"{marker}\n42\nEND-{marker}"})
        assert result == {"status": "verified", "agent": agent}
        assert proc.wait(timeout=10) == 0


with tempfile.TemporaryDirectory(prefix="chat direct ") as folder:
    home = Path(folder).resolve()
    env = dict(os.environ, HOME=str(home), ADDNESS_API_TOKEN="ambient-test-only-key")

    def install(org=ORG, dot=DOT, success=True):
        result = subprocess.run([sys.executable, "-B", INSTALLER, CLI, org, dot],
                                env=env, capture_output=True, text=True, timeout=15)
        assert (result.returncode == 0) == success, result.stderr
        return Path(result.stdout.strip())

    for invalid in (DOT + "?redirect=true", DOT + "/extra", DOT + "'", "https://claude.ai/duet"):
        install(dot=invalid, success=False)
    base = install()
    assert base == home / ".local/share/addness-direct"
    for path in [base, *base.rglob("*")]:
        assert not path.stat().st_mode & 0o077, path
    manifest = json.loads((base / "extension/manifest.json").read_text())
    assert manifest["permissions"] == ["nativeMessaging"]
    assert manifest["content_scripts"][0]["matches"] == [DOT, "https://claude.ai/duet"]
    before_login = subprocess.check_output([base / "cli", "status", "--json"], env=env)
    assert not json.loads(before_login)["authenticated"]
    credentials = base / "home/.addness/credentials.json"
    credentials.write_text(json.dumps({
        "api_url": "http://127.0.0.1:1",
        "organizations": {ORG: {"api_key": "test-only-key"}},
    }))
    credentials.chmod(0o600)
    saved = credentials.read_bytes()
    install(org=str(uuid.uuid4()), success=False)
    install(dot=DOT[:-32] + uuid.uuid4().hex, success=False)
    install()
    assert credentials.read_bytes() == saved
    for target in ("dots", "duet"):
        check_host(base, target, env)
    print("OK: profile isolation, exact targets, reinstall, native probes for dots and duet")
