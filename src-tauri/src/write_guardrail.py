#!/usr/bin/env python3
"""The write guardrail (WP-17): a pre-tool-use hook that refuses a tool call
which would write outside this pane's own allowlist of roots.

Installed into every pane's configuration directory at spawn by
`src-tauri/src/guardrail.rs` and the harness's own `install_guardrail`, which
writes the settings entry that invokes it. The roots, the tool names and the
event name all arrive on argv, so this file is byte-identical in every pane of
every harness and the *policy* is the command line — one artifact to review, one
place per pane the policy is written down.

Three rules, and they are the whole of it:

  1. **Writes only.** The write tools arrive on `--tool`, from the one place the
     fleet spells them (`GuardrailInstall::write_tools`); anything else is
     allowed untouched, and for a harness whose matcher can name them, a read
     never reaches this file at all. Reads stay open
     deliberately (WP-17 §Scope): a shell command a hook allows can read anything
     internally, so read-blocking is friction wearing enforcement's clothes, and
     its allowlist has to cover every toolchain path — which wedges a pane in the
     way that looks exactly like a healthy one.
  2. **A denial names the path and the rule.** The reason string is written for
     the model that has to recover from it, the same principle as
     `prompts/delivery-contract.md`: a pane that cannot tell a guardrail from a
     broken path retries forever or reports confident nonsense.
  3. **Failing is loud, never silent.** An internal error denies the call and
     says so. A guardrail that quietly does nothing is worse than no guardrail,
     because the operator believes in it.

**What this enforces and what it merely deters.** For a structured edit the
destination is a field in the tool call, so the check is exact and the refusal is
enforcement. For a shell command there is no such field: this scans the command
for paths in *write positions* — a redirection target, an argument to one of the
mutating commands in `MUTATORS` — and can only see what the command actually
names. `cargo build` writing into `~/.cargo`, or `python3 -c "open(x,'w')"` with
the path assembled at runtime, are invisible here and always will be. That is
deliberate: the realistic failure is an accident with the path written out in
full, and `docs/notes/write-guardrail-notes.md` measures what the alternatives
cost.

**Two vendors, one decision, and the same words.** Claude Code and codex were
expected to disagree about what a hook payload is called and how a denial is
spelled. Measured, they do not: both name `cwd`, `tool_name` and `tool_input` on
the way in and both read `hookSpecificOutput` on the way out. What they disagree
about is the *settings document* the hook is registered in, which never reaches
this file. So there is no per-vendor branch here at all — the tool names arrive
on `--tool` and the event name on `--event`, and everything else is the same
program.
"""

import argparse
import fcntl
import json
import os
import re
import shlex
import sys
import time

# --- what counts as a write ---------------------------------------------------

#: Commands whose every path-shaped argument is a thing they write.
WRITES_ALL_ARGS = {
    "touch", "mkdir", "rmdir", "rm", "unlink", "shred", "mkfifo", "truncate",
    "chmod", "chown", "chgrp", "tee",
}

#: Commands whose *last* path-shaped argument is the destination. Their earlier
#: arguments are sources — reads — and denying those would be read-blocking by
#: the back door.
WRITES_LAST_ARG = {"cp", "mv", "ln", "rsync", "install", "unzip"}

#: `sed -i` / `perl -i` edit in place; the first non-flag argument is the script.
EDITS_IN_PLACE = {"sed", "perl"}

#: `git` subcommands that only read. Anything else, run with `-C <dir>`, is
#: treated as writing into that directory — an improve run's most likely
#: accident is a `git -C <the operator's own checkout> commit`.
GIT_READ_ONLY = {
    "log", "show", "diff", "status", "blame", "describe", "grep", "shortlog",
    "whatchanged", "ls-files", "ls-tree", "ls-remote", "cat-file", "rev-parse",
    "rev-list", "merge-base", "name-rev", "for-each-ref", "symbolic-ref",
    "check-ignore", "var", "help", "version",
}

#: Redirection operators that create or extend a file. `<` is a read and is not
#: here; `>&1`-style descriptor dups are filtered out by the target check.
REDIRECTS = (">", ">>", "&>", "&>>", ">|")

#: Where one simple command ends and the next begins.
SEPARATORS = {";", "&&", "||", "|", "|&", "&", "\n"}

#: Tool inputs that name a destination directly. Everything here is exact.
PATH_FIELDS = ("file_path", "notebook_path", "path")

# The tools this hook is registered for used to be a `WRITE_TOOLS` set right
# here — a second, independent spelling of the same answer the harness spec
# holds, which could drift from it by an edit to either side. They now arrive on
# `--tool`, one per name, from `GuardrailInstall::write_tools`. There is one
# spelling in the fleet and this file is handed it.
#
# A tool *not* on that list is allowed rather than guessed at: the hook must not
# become a deny-by-default layer nobody asked for. That matters more than it used
# to, because codex registers the hook for **every** tool rather than for a named
# set — so for that harness "reads stay open" is this rule rather than a property
# of the wiring, and a read now reaches this file and is let through by name.


# --- paths ---------------------------------------------------------------------


def resolve(path, cwd):
    """`path` as an absolute, symlink-resolved string, without requiring it to
    exist. macOS makes this load-bearing: `/tmp` is a symlink to `/private/tmp`,
    so a root and a candidate that name the same directory two ways must still
    compare equal."""
    if path.startswith("~"):
        path = os.path.expanduser(path)
    if not os.path.isabs(path):
        path = os.path.join(cwd, path)
    path = os.path.normpath(path)
    # Resolve the longest existing prefix, keep the rest verbatim: a file about
    # to be created has no realpath of its own, but its parent does.
    head, tail = path, []
    while head and head != os.sep and not os.path.exists(head):
        head, part = os.path.split(head)
        tail.append(part)
    resolved = os.path.realpath(head) if head else os.sep
    for part in reversed(tail):
        resolved = os.path.join(resolved, part)
    return os.path.normpath(resolved)


def within(path, root):
    """Is `path` inside `root` (or is it `root`)? Compared componentwise, so
    `/a/bc` is not inside `/a/b`."""
    if path == root:
        return True
    return path.startswith(root.rstrip(os.sep) + os.sep)


def looks_like_a_path(token):
    """A conservative filter for arguments that could name a file. Keeps `chmod
    755` from being read as a path and keeps `git commit -m message` quiet."""
    if not token or token.startswith("-"):
        return False
    if "=" in token.split("/")[0] and not token.startswith(("/", ".", "~")):
        return False  # an env assignment or a `key=value` flag
    return True


#: Standard stream devices. Sending output to one is not a write (D-112).
STREAM_DEVICE = re.compile(r"/dev/(null|stdout|stderr|tty|fd/[0-9]+)")


def is_stream_device(raw, cwd):
    """Matched on the spelling, not the realpath: `/dev/stdout` is a symlink."""
    return bool(STREAM_DEVICE.fullmatch(os.path.normpath(os.path.join(cwd, raw))))


# --- the Bash scanner ----------------------------------------------------------


def split_commands(tokens):
    """Split a token stream into simple commands at shell separators."""
    out, current = [], []
    for token in tokens:
        if token in SEPARATORS:
            if current:
                out.append(current)
            current = []
        else:
            current.append(token)
    if current:
        out.append(current)
    return out


def redirection_targets(tokens):
    """Every file a simple command redirects into, plus the tokens consumed."""
    targets, consumed = [], set()
    for i, token in enumerate(tokens):
        stripped = token.lstrip("0123456789")
        glued = None
        if stripped in REDIRECTS:
            if i + 1 < len(tokens):
                targets.append(tokens[i + 1])
                consumed.add(i)
                consumed.add(i + 1)
            continue
        for op in (">>", ">"):
            if stripped.startswith(op) and len(stripped) > len(op):
                glued = stripped[len(op):]
                break
        if glued:
            targets.append(glued)
            consumed.add(i)
    # `2>&1` and friends name a descriptor, not a file.
    return [t for t in targets if not t.startswith("&")], consumed


def command_word(tokens):
    """The program a simple command runs, skipping leading `VAR=value` prefixes
    and `env`/`sudo`-style wrappers, with its remaining arguments."""
    i = 0
    while i < len(tokens) and "=" in tokens[i] and not tokens[i].startswith(("/", ".", "~", "-")):
        i += 1
    while i < len(tokens) and os.path.basename(tokens[i]) in ("env", "sudo", "nohup", "time", "command", "nice"):
        i += 1
        while i < len(tokens) and tokens[i].startswith("-"):
            i += 1
    if i >= len(tokens):
        return None, []
    return os.path.basename(tokens[i]), tokens[i + 1:]


def git_targets(args):
    """Where a `git` invocation writes, when it says so on the command line."""
    targets, sub, directory = [], None, None
    i = 0
    while i < len(args):
        if args[i] == "-C" and i + 1 < len(args):
            directory = args[i + 1]
            i += 2
            continue
        if args[i].startswith("-"):
            i += 1
            continue
        sub = args[i]
        rest = [a for a in args[i + 1:] if looks_like_a_path(a)]
        break
    else:
        rest = []
    if sub in ("clone", "init") and rest:
        targets.append(rest[-1] if sub == "clone" else rest[0])
    if sub == "worktree" and rest[:1] == ["add"]:
        targets.extend(rest[1:2])
    if directory and (sub is None or sub not in GIT_READ_ONLY):
        targets.append(directory)
    return targets


def bash_write_targets(command):
    """Every path a Bash command *says* it will write to."""
    try:
        lexer = shlex.shlex(command, posix=True, punctuation_chars=True)
        lexer.whitespace_split = True
        tokens = list(lexer)
    except ValueError:
        # An unbalanced quote is not something to guess about. The command would
        # fail in the shell anyway; let it, rather than denying it here.
        return []

    targets = []
    for simple in split_commands(tokens):
        redirects, consumed = redirection_targets(simple)
        targets.extend(redirects)
        rest = [t for i, t in enumerate(simple) if i not in consumed]
        name, args = command_word(rest)
        if name is None:
            continue
        paths = [a for a in args if looks_like_a_path(a)]
        if name in WRITES_ALL_ARGS:
            targets.extend(paths)
        elif name in WRITES_LAST_ARG:
            flagged = [args[i + 1] for i, a in enumerate(args) if a == "-t" and i + 1 < len(args)]
            targets.extend(flagged or paths[-1:])
        elif name in EDITS_IN_PLACE:
            if any(a == "-i" or a.startswith("-i") for a in args):
                targets.extend(paths[1:])
        elif name == "dd":
            targets.extend(a[3:] for a in args if a.startswith("of="))
        elif name == "git":
            targets.extend(git_targets(args))
    return targets


# --- the decision --------------------------------------------------------------


def command_of(tool_input):
    """The shell command this tool call carries, if it carries one.

    **Read off the input's shape, not off the tool's name.** This used to be
    `if tool == "Bash"`, which was a third, unmarked spelling of one vendor's tool
    names inside a file that had already had two removed — and it is the spelling
    that fails silently, because a harness whose shell tool is called something
    else got its commands scanned as though they were structured edits and
    nothing was ever refused.

    Both shapes are accepted: a string, and the argv list a vendor may send
    instead.
    """
    command = tool_input.get("command")
    if isinstance(command, str):
        return command
    if isinstance(command, list) and all(isinstance(part, str) for part in command):
        return " ".join(command)
    return ""


def offenders(tool, tool_input, cwd, roots, denied):
    """The paths this tool call would write outside the allowlist, in order.

    Both readings are applied to every call rather than one being chosen: a tool
    that names a destination *and* carries a command is checked for both, and a
    tool that carries neither yields nothing. Applying both can only ever refuse
    more, never less, which is the direction Tier 1.7 permits without asking.
    """
    candidates = bash_write_targets(command_of(tool_input))
    candidates += [tool_input[f] for f in PATH_FIELDS if isinstance(tool_input.get(f), str)]
    for edit in tool_input.get("edits", []) or []:
        if isinstance(edit, dict) and isinstance(edit.get("file_path"), str):
            candidates.append(edit["file_path"])

    out = []
    for raw in candidates:
        if is_stream_device(raw, cwd):
            continue
        path = resolve(raw, cwd)
        if any(within(path, d) for d in denied):
            out.append((raw, path, "policy"))
        elif not any(within(path, r) for r in roots):
            out.append((raw, path, "outside"))
    return out


def refusal(pane, hits, roots, denied):
    """What the pane is told. Written to be recovered from, not merely obeyed."""
    lines = []
    for raw, path, why in hits:
        if why == "policy":
            lines.append(
                f"  {raw} -> {path}\n"
                f"      refused: that is fleet policy — the pane config directories hold this "
                f"guardrail's own rules, and no pane edits its own."
            )
        else:
            lines.append(f"  {raw} -> {path}\n      refused: outside every root {pane} may write to.")
    allowed = "\n".join(f"  {r}" for r in roots)
    off_limits = "".join(f"\n  {d}   (inside the roots above, and still off limits)" for d in denied)
    return (
        f"FLEETOR write guardrail: this would write outside {pane}'s own workspace.\n\n"
        + "\n".join(lines)
        + "\n\nYou may write anywhere under:\n"
        + allowed
        + off_limits
        + "\n\nThis check is about writes only. Redo the write inside one of those "
        "roots, or if the work genuinely belongs outside them, say so to the operator with "
        "`fleet send operator` and stop. Retrying the same path will be refused again."
    )


def journal(path, record):
    """Append one line for the Activity feed. Best-effort: the operator losing a
    Notice must never turn into the pane losing a decision."""
    if not path:
        return
    try:
        with open(path, "a", encoding="utf-8") as handle:
            handle.write(json.dumps(record) + "\n")
    except OSError:
        pass


# --- the vendors' one difference ------------------------------------------------
#
# There is none, in the payload or the answer, and that is a measurement rather
# than an assumption (`docs/notes/codex-hook-notes.md`). Codex's `PreToolUse`
# schemas name `cwd`, `tool_name` and `tool_input` exactly as Claude Code's do,
# and both read the same `hookSpecificOutput` object as a denial. So the vendor
# difference this file was expected to carry turned out to live entirely in the
# *settings document* — which is the harness's `install_guardrail`, not here.
#
# Two of codex's rules are stricter than Claude Code's and are worth stating,
# because breaking either produces a hook that runs, exits zero, and permits the
# write anyway:
#
#   - **only `deny` is supported.** `allow`, `ask` and `approve` are rejected by
#     name. This file never emits one: a permitted call is `{}`, an opinion
#     withheld rather than an approval granted, which is also what keeps the
#     guardrail from ever *widening* what a pane may do (Tier 1.7).
#   - **a denial without a non-empty reason is rejected.** `refusal()` cannot
#     return an empty string — it always names at least one path and one rule —
#     and `assert_reason` below says so out loud rather than trusting it.


# --- reads (D-481) ----------------------------------------------------------------

READ_PATH_FIELDS = ("file_path", "filePath", "notebook_path", "path")
GLOB_CHARS = "*?[{"


def read_targets(tool_input, cwd):
    """Every path a file-reading tool would read, and whether its glob climbs past
    a wildcard. A search with no path searches the cwd; an absolute, `~` or `..`
    glob reads from its fixed prefix."""
    targets = [tool_input[f] for f in READ_PATH_FIELDS if isinstance(tool_input.get(f), str) and tool_input[f]]
    climbs = False
    for field in ("pattern", "include"):
        pattern = tool_input.get(field)
        if not isinstance(pattern, str):
            continue
        parts = pattern.split(os.sep)
        wild = [i for i, part in enumerate(parts) if any(c in part for c in GLOB_CHARS)]
        if wild and ".." in parts[wild[0]:]:
            climbs = True
        if pattern.startswith(os.sep) or pattern.startswith("~") or pattern.startswith(".."):
            fixed = parts[: wild[0]] if wild else parts
            targets.append(os.sep.join(fixed) or os.sep)
    return targets or [cwd], climbs


def kernel_path(path):
    """The path the kernel names for an existing file or directory: case as stored,
    firmlinks and symlinks resolved (macOS `F_GETPATH`). Elsewhere, or if it
    cannot be opened, the realpath."""
    real = os.path.realpath(path)
    if not hasattr(fcntl, "F_GETPATH"):
        return real
    try:
        fd = os.open(real, os.O_RDONLY | os.O_NONBLOCK)
    except OSError:
        return real
    try:
        named = fcntl.fcntl(fd, fcntl.F_GETPATH, b"\0" * 1024).split(b"\0")[0]
        return os.fsdecode(named) or real
    except OSError:
        return real
    finally:
        os.close(fd)


def canonical(raw, cwd):
    """`raw` as the kernel would resolve it (D-482): symlinks followed before any
    `..`, then the deepest existing part named by the kernel, the rest appended."""
    path = os.path.expanduser(raw)
    if not os.path.isabs(path):
        path = os.path.join(cwd, path)
    path = os.path.realpath(path)
    head, tail = path, []
    while head != os.sep and not os.path.exists(head):
        head, part = os.path.split(head)
        tail.append(part)
    resolved = kernel_path(head)
    for part in reversed(tail):
        resolved = os.path.join(resolved, part)
    return os.path.normpath(resolved)


def within_any_case(path, root):
    """`within`, ignoring case on macOS, where volumes default to case-insensitive.
    Used only to widen what is refused, never what is allowed."""
    if sys.platform == "darwin":
        return within(path.casefold(), root.casefold())
    return within(path, root)


def read_refusals(tool_input, cwd, fence, roots, closed):
    """The targets a worker may not read (D-481, D-482): inside its HOME fence but
    outside every root, on a credential path, or a search whose root holds the
    fence. Each target is checked as the kernel resolves it and as a tool that
    collapses `..` first would."""
    targets, climbs = read_targets(tool_input, cwd)
    fence = canonical(fence, cwd)
    roots = [canonical(r, cwd) for r in roots]
    closed = [canonical(c, cwd) for c in closed]
    hits = []
    for raw in targets:
        for path in {canonical(raw, cwd), resolve(raw, cwd)}:
            fenced = within_any_case(path, fence) and not any(within(path, r) for r in roots)
            holds = within_any_case(fence, path)
            if fenced or holds or any(within_any_case(path, c) for c in closed):
                hits.append((raw, path))
                break
    if climbs:
        hits.append(("a glob that climbs with `..` after a wildcard", cwd))
    return hits


def assert_reason(reason):
    """A denial with an empty reason is not a denial: codex rejects it outright
    and the write proceeds. Cheap to check, and the failure it catches is silent."""
    if not reason or not reason.strip():
        raise ValueError("a refusal with no reason is not a refusal")
    return reason


def deny(event_name, reason):
    """A refusal, in the shape both vendors read as one."""
    return {
        "hookSpecificOutput": {
            "hookEventName": event_name,
            "permissionDecision": "deny",
            "permissionDecisionReason": assert_reason(reason),
        }
    }


def refuse_extra_hosts(args, tool, hosts):
    """D-233: a Bash call's `allowed_domains` would widen the sandbox's allowlist
    with only the auto-mode classifier's approval. Exit 2 blocks the call."""
    journal(
        args.journal,
        {
            "ts": int(time.time() * 1000),
            "pane": args.pane,
            "tool": tool,
            "paths": [],
            "hosts": [str(h) for h in hosts] if isinstance(hosts, list) else [str(hosts)],
            "level": "warn",
        },
    )
    sys.stderr.write(
        f"FLEETOR guardrail: {args.pane} may not add hosts to its sandbox with "
        "`allowed_domains`. Run the command without it. If the work needs that host, ask "
        "the operator with `fleet send operator` to add it as `[fence] host` in launch.conf "
        "(D-233).\n"
    )
    sys.exit(2)


def halted(halt_dir, pane):
    """The reason a run limit halted this pane, or None (D-259). A file named `all` or
    the pane's name in the halt directory; its text is the reason."""
    if not halt_dir:
        return None
    for name in ("all", pane):
        path = os.path.join(halt_dir, name)
        if os.path.isfile(path):
            with open(path, encoding="utf-8") as f:
                return f.read().strip() or "a run limit was reached"
    return None


def is_fleet_call(tool_input):
    """A shell call whose program is `fleet`: messages always go through (D-034)."""
    command = tool_input.get("command")
    if isinstance(command, list):
        command = " ".join(str(c) for c in command)
    if not isinstance(command, str):
        return False
    words = command.strip().split()
    return bool(words) and os.path.basename(words[0]) == "fleet"


def main():
    parser = argparse.ArgumentParser(description="FLEETOR write guardrail (WP-17)")
    parser.add_argument("--pane", required=True)
    parser.add_argument("--tool", action="append", default=[])
    parser.add_argument("--event", required=True)
    parser.add_argument("--root", action="append", default=[])
    parser.add_argument("--deny", action="append", default=[])
    parser.add_argument("--journal", default="")
    parser.add_argument("--no-extra-hosts", action="store_true")
    parser.add_argument("--halt-dir", default="")
    parser.add_argument("--read-tool", action="append", default=[])
    parser.add_argument("--read-fence", default="")
    parser.add_argument("--read-root", action="append", default=[])
    parser.add_argument("--read-deny", action="append", default=[])
    args = parser.parse_args()

    raw = sys.stdin.read()
    try:
        event = json.loads(raw) if raw.strip() else {}
        tool = event.get("tool_name", "")
        tool_input = event.get("tool_input", {}) or {}
        cwd = event.get("cwd") or os.getcwd()

        stop = halted(args.halt_dir, args.pane)
        if stop and not is_fleet_call(tool_input):
            journal(
                args.journal,
                {"ts": int(time.time() * 1000), "pane": args.pane, "tool": tool, "paths": [], "level": "warn", "detail": "halted"},
            )
            return deny(
                args.event,
                f"FLEETOR limit: {stop}. Every tool except `fleet` is paused until the operator "
                "decides. Stop here, and tell orch or the operator what is done and what is left "
                "with `fleet send`.",
            )

        if tool in args.read_tool and args.read_fence:
            hits = read_refusals(tool_input, cwd, args.read_fence, args.read_root, args.read_deny)
            if not hits:
                return {}
            journal(
                args.journal,
                {"ts": int(time.time() * 1000), "pane": args.pane, "tool": tool, "paths": [h[1] for h in hits], "level": "warn", "detail": "read"},
            )
            listed = "\n".join(f"  {raw}" for raw, _ in hits)
            return deny(
                args.event,
                f"FLEETOR read fence: {args.pane} reads only its own worktree, the fleet's clone, "
                f"its toolchains and the folders the operator allowed inside your home folder, so "
                f"this read is refused:\n{listed}\n\nIf you need it, ask the operator with "
                "`fleet send operator` to add the folder to `[fence] allow`.",
            )

        if tool not in args.tool:
            return {}

        hosts = tool_input.get("allowed_domains") if tool == "Bash" else None
        if args.no_extra_hosts and hosts:
            refuse_extra_hosts(args, tool, hosts)

        roots = [resolve(r, cwd) for r in args.root]
        denied = [resolve(d, cwd) for d in args.deny]
        hits = offenders(tool, tool_input, cwd, roots, denied)
        if not hits:
            return {}

        reason = refusal(args.pane, hits, roots, denied)
        journal(
            args.journal,
            {
                "ts": int(time.time() * 1000),
                "pane": args.pane,
                "tool": tool,
                "paths": [h[1] for h in hits],
                "level": "warn",
            },
        )
        return deny(args.event, reason)
    except Exception as error:  # noqa: BLE001 — see rule 3 in the module docstring
        journal(
            args.journal,
            {
                "ts": int(time.time() * 1000),
                "pane": args.pane,
                "tool": "guardrail",
                "paths": [],
                "level": "error",
                "detail": f"{type(error).__name__}: {error}",
            },
        )
        return deny(
            args.event,
            "FLEETOR write guardrail: the guardrail itself failed and refused this call rather "
            f"than letting it through unchecked ({type(error).__name__}: {error}). Tell the "
            "operator with `fleet send operator` — this is a bug in the fleet, not in your work."
        )


if __name__ == "__main__":
    json.dump(main(), sys.stdout)
    sys.stdout.write("\n")
