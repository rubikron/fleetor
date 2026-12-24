"""C39 sufficiency probe (WP-29): zero tokens. Seeds a CODEX_HOME whose config.toml
points sqlite_home and log_dir elsewhere, opens the codex TUI on a pty for 8 s,
kills it before anything is typed, and lists where each store landed.

Usage: python3 -I c39_probe.py <codex binary, resolved absolutely> <empty scratch dir>
"""
import os, pty, re, select, signal, subprocess, sys, time

codex, root = sys.argv[1], os.path.abspath(sys.argv[2])
for d in ("home", "sqlite", "logs", "cwd"):
    os.makedirs(os.path.join(root, d), exist_ok=True)
with open(os.path.join(root, "home/config.toml"), "w") as f:
    f.write(f'sqlite_home = "{root}/sqlite"\nlog_dir = "{root}/logs"\n')
subprocess.run(["git", "init", "-q"], cwd=os.path.join(root, "cwd"), check=True)

env = {k: v for k, v in os.environ.items() if not k.startswith(("OPENAI", "CODEX"))}
env.update(CODEX_HOME=os.path.join(root, "home"), TERM="xterm-256color")
pid, fd = pty.fork()
if pid == 0:
    os.chdir(os.path.join(root, "cwd"))
    os.execve(codex, ["codex"], env)
end = time.time() + 8
while time.time() < end:
    if select.select([fd], [], [], 0.2)[0]:
        try:
            os.read(fd, 65536)
        except OSError:
            break
os.kill(pid, signal.SIGKILL)

for top in ("home", "sqlite", "logs"):
    names = sorted(
        os.path.relpath(os.path.join(d, n), root)
        for d, _, files in os.walk(os.path.join(root, top))
        for n in files
        if re.search(r"\.sqlite|\.log$", n)
    )
    print(f"{top}: {names}")
