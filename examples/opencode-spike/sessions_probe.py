# Zero tokens: the real SESSIONS_PLUGIN from placement/opencode.rs, under a local stub provider.
# Two turns in one session, then a `--session` relaunch; reports what the plugin left in the seat dir (D-151).
# usage: python3 -I examples/opencode-spike/sessions_probe.py <empty dir>
import os, re, sys, json, glob, subprocess, threading
from http.server import BaseHTTPRequestHandler, HTTPServer

here = os.path.dirname(os.path.abspath(__file__)); repo_root = os.path.dirname(os.path.dirname(here))
root = os.path.realpath(sys.argv[1]); work = os.path.join(root, "repo"); cfg = os.path.join(root, "cfg"); sessions = os.path.join(cfg, "sessions")
for d in (work, os.path.join(cfg, "plugins")): os.makedirs(d, exist_ok=True)
subprocess.run(["git", "init", "-q", work])
subprocess.run(["git", "-C", work, "-c", "user.email=p@p", "-c", "user.name=p", "commit", "-q", "--allow-empty", "-m", "x"])

src = open(os.path.join(repo_root, "src-tauri/src/placement/opencode.rs")).read()
plugin = re.search(r'const SESSIONS_PLUGIN: &str = r#"(.*?)"#;', src, re.S).group(1)
open(os.path.join(cfg, "plugins", "fleetor-sessions.js"), "w").write(plugin.replace("__SESSIONS__", json.dumps(sessions))
    .replace("__CURRENT__", json.dumps(os.path.join(cfg, "current.json"))).replace("__AGENT__", json.dumps("fleetor")))

turn = {"n": 0}
class Stub(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if body.get("tools"): turn["n"] += 1
        prompt = 1000 * turn["n"]
        ch = lambda d, f: {"id": "x", "object": "chat.completion.chunk", "created": 0, "model": "m", "choices": [{"index": 0, "delta": d, "finish_reason": f}],
                           "usage": {"prompt_tokens": prompt, "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": prompt // 4}} if f else None}
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()
        for c in (ch({"role": "assistant", "content": f"reply {turn['n']}"}, None), ch({}, "stop")): self.wfile.write(f"data: {json.dumps(c)}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
    def log_message(self, *a): pass
srv = HTTPServer(("127.0.0.1", 0), Stub); threading.Thread(target=srv.serve_forever, daemon=True).start()

conf = {"provider": {"stub": {"npm": "@ai-sdk/openai-compatible", "name": "stub",
                              "options": {"baseURL": f"http://127.0.0.1:{srv.server_port}/v1", "apiKey": "x"},
                              "models": {"m": {"name": "m", "limit": {"context": 64000, "output": 4000}}}}},
        "model": "stub/m", "small_model": "stub/m", "default_agent": "fleetor",
        "agent": {"fleetor": {"description": "probe", "mode": "primary", "prompt": "probe"}}, "permission": {"*": "allow"}}
env = dict(os.environ, PWD=work, OPENCODE_CONFIG_DIR=cfg, OPENCODE_CONFIG_CONTENT=json.dumps(conf))

def run(*args):
    subprocess.run(["opencode", "run", "--standalone", *args, "hi"], cwd=work, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=60)

def report(label):
    files = sorted(glob.glob(os.path.join(sessions, "*.jsonl")))
    print(f"== {label}: {len(files)} session file(s)")
    for f in files:
        rows = [json.loads(l) for l in open(f)]
        types = sorted({r["type"] for r in rows})
        print(f"   {os.path.basename(f)}: {len(rows)} durable events, every row durable: {all('durable' in r for r in rows)}, "
              f"step.ended: {sum(r['type'] == 'session.step.ended' for r in rows)}")
    current = os.path.join(cfg, "current.json")
    if os.path.exists(current): print("   current.json:", open(current).read().strip())
    return files

run(); run("--continue")
files = report("two turns")
if files:
    first = os.path.basename(files[0])[:-len(".jsonl")]
    run("--session", first)
    report(f"after --session {first}")
