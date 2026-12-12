#!/usr/bin/env python3
"""Event driver of growth.sh (LEVE-12): imitates a day of real use against the real daemon.

Everything goes through the real paths: `sentinel hook` (stdin JSON, as Claude Code's hook does)
posts to /v1/event and /v1/permission; a request is answered by POST /v1/requests/<id>/decision
(approve or deny, as the widget's buttons do); collapse and expand are real clicks (xdotool,
XTest) on the widget window, so the widget handles them like the owner's mouse.

  growth_driver.py --mode idle|real --sentinel BIN --base URL --token-file F --widget-pid PID
                   [--round 30] [--collapse-every 180] [--stats-file F] [--text varied|corpus] [--speed 1]
                   [--pause-every 0 --pause-secs 240]

idle: the 4 sessions are created (UserPromptSubmit then Stop) and nothing else happens.
real: every --round seconds one session (in turn) runs a cycle: UserPromptSubmit, a
PermissionRequest answered after 1-4 s (2 approved for 1 denied), a permission_prompt
Notification, and a Stop with a long last_assistant_message; every ~10 rounds an idle_prompt.
--text varied: the session names, tool inputs, prompts and Stop messages are new at every cycle
(random words in Latin with accents, Cyrillic, Greek, Arabic, Hebrew, CJK, Thai, Devanagari and
emoji, seeded, so the two runs get the same text) instead of the fixed ones.
--text corpus: the same alphabets, but a closed set of 300 texts (60 session names, 30 commands, 30
paths, 60 prompts, 60 notification bodies, 60 Stop messages) repeated in a loop: after 60 cycles every
text has been sent once and the run sends exactly the same ones again. The minute that happens is
written to the stats (first_cycle_min).
--speed F: the waits inside a cycle are divided by F (use with --round 30/F for F times the events).
--pause-every N: every N seconds the widget gets SIGSTOP for --pause-secs, then SIGCONT. It is not
killed: it only stops answering `seen`, so after 3 s the daemon shows the permission request as a
notification (the path of no widget on screen) while the stream stays open.
Every --collapse-every seconds the widget is collapsed, and expanded 20 s later.
The stats (events, approved, denied, toggles) are rewritten to --stats-file after every step.
"""
import argparse, json, os, random, re, subprocess, sys, threading, time, urllib.request

NAMES = [
    "sentinel-widget-leve-investigacao-de-crescimento-de-memoria-do-renderer-cairo",
    "monorepo-plataforma-de-pagamentos-servico-de-conciliacao-bancaria-versao-2",
    "orca-ide-integracao-com-terminais-remotos-e-sessoes-persistentes-multiagente",
    "dashboard-analitico-relatorios-mensais-exportacao-para-planilhas-e-graficos",
]
TOOLS = [
    ("Bash", lambda n: {"command": f"rm -rf /home/user/projetos/build-cache-{n} && cargo build --release --target-dir /tmp/target-{n}", "description": f"Limpa o cache {n} e recompila em release"}),
    ("Edit", lambda n: {"file_path": f"/home/user/projetos/src/modulo_{n}/handlers/pedido_de_permissao_{n}.rs", "old_string": "fn antigo()", "new_string": "fn novo()"}),
    ("Write", lambda n: {"file_path": f"/home/user/projetos/docs/relatorio-{n}.md", "content": "texto " * 40}),
    ("Bash", lambda n: {"command": f"git -C /home/user/projetos/repo-{n} commit -am 'refactor: separa o modulo {n} em partes menores' && git push origin HEAD", "description": "Commit e push"}),
]
LOREM = ("Terminei a refatoração do módulo e atualizei os testes. Os pontos principais: a separação dos "
         "handlers em arquivos menores, a troca do mutex global por um canal, e a remoção das cópias "
         "desnecessárias do buffer. Rodei a suíte completa e tudo passou, exceto um teste de tempo que "
         "depende da máquina; deixei anotado no relatório. Próximos passos: revisar a documentação e abrir o PR. ")

stats = {"events": 0, "permissions": 0, "approved": 0, "denied": 0, "toggles": 0, "missed_clicks": 0, "hook_errors": 0}
lock = threading.Lock()
current_names = list(NAMES)
paused = threading.Event()


ALPHABETS = [  # (weight, first code point, last code point)
    (30, 0x61, 0x7A), (10, 0xE0, 0xFF), (8, 0x410, 0x44F), (5, 0x3B1, 0x3C9), (8, 0x627, 0x64A),
    (4, 0x5D0, 0x5EA), (14, 0x4E00, 0x9FFF), (4, 0x3042, 0x3093), (3, 0x0E01, 0x0E2E),
    (3, 0x0915, 0x0939), (6, 0x1F300, 0x1F64F), (3, 0x1F680, 0x1F6C5),
]
rng = random.Random(12)


def word(lo=2, hi=9):
    w, a, b = rng.choices(ALPHABETS, weights=[x[0] for x in ALPHABETS])[0]
    return "".join(chr(rng.randint(a, b)) for _ in range(rng.randint(lo, hi) if a < 0x300 or a > 0x1F000 else rng.randint(1, 5)))


def words(n):
    return " ".join(word() for _ in range(n))


def varied_name():
    # A directory name of 60 to 90 characters; no "/" in it.
    parts, size = [], 0
    target = rng.randint(60, 90)
    while size < target:
        w = word().replace("/", "-"); parts.append(w); size += len(w) + 1
    return "-".join(parts)


CORPUS = None


def make_corpus():
    return {"name": [varied_name() for _ in range(60)],
            "command": [words(rng.randint(6, 18)) for _ in range(30)],
            "path": ["/home/user/" + "/".join(word().replace("/", "-") for _ in range(rng.randint(3, 6))) for _ in range(30)],
            "prompt": [words(rng.randint(5, 14)) for _ in range(60)],
            "note": [words(rng.randint(3, 10)) for _ in range(60)],
            "stop": [words(rng.randint(40, 140)) for _ in range(60)]}


def nap(seconds):
    time.sleep(seconds / args.speed)


def bump(key, n=1):
    with lock:
        stats[key] += n
        if args.stats_file:
            tmp = args.stats_file + ".tmp"
            with open(tmp, "w") as f:
                json.dump(stats, f)
            os.replace(tmp, args.stats_file)


def api(path, body=None):
    req = urllib.request.Request(args.base + path, method="POST" if body is not None else "GET",
                                 headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
                                 data=json.dumps(body).encode() if body is not None else None)
    with urllib.request.urlopen(req, timeout=10) as r:
        data = r.read()
        return json.loads(data) if data else {}


def hook_proc(payload):
    return subprocess.Popen([args.sentinel, "hook"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL, text=True, env=os.environ)


def send(payload):
    p = hook_proc(payload)
    try:
        p.communicate(json.dumps(payload), timeout=20)
    except subprocess.TimeoutExpired:
        p.kill()
        bump("hook_errors")
    bump("events")


def base(idx, event):
    name = current_names[idx]
    return {"session_id": f"real-{idx}", "cwd": f"/home/user/projetos/{name}",
            "transcript_path": f"/home/user/.claude/projects/{name}/t.jsonl", "permission_mode": "default",
            "hook_event_name": event}


def pending_ids(sid):
    try:
        for s in api("/v1/sessions")["sessions"]:
            if s["id"] == sid:
                return {p["id"] for p in s["pending"]}
    except Exception:
        pass
    return set()


def permission(idx, n, approve):
    tool, mk = TOOLS[n % len(TOOLS)]
    payload = base(idx, "PermissionRequest")
    tool_input = mk(n)
    if args.text == "corpus":  # even cycles a command, odd cycles a path
        k = (n % 60) // 2
        if n % 2 == 0:
            tool, tool_input = "Bash", {"command": CORPUS["command"][k]}
        else:
            tool, tool_input = "Edit", {"file_path": CORPUS["path"][k], "old_string": "a", "new_string": "b"}
    elif args.text == "varied":
        tool_input = {k: (words(rng.randint(6, 18)) if isinstance(v, str) else v) for k, v in tool_input.items()}
    payload.update(tool_name=tool, tool_input=tool_input)
    before = pending_ids(payload["session_id"])
    p = hook_proc(payload)
    p.stdin.write(json.dumps(payload)); p.stdin.close()
    bump("permissions")
    deadline = time.time() + 8
    rid = None
    while time.time() < deadline and rid is None:
        new = pending_ids(payload["session_id"]) - before
        rid = next(iter(new), None)
        if rid is None:
            time.sleep(0.2)
    if rid is not None:
        time.sleep(random.uniform(4, 8) if paused.is_set() else random.uniform(1, 4) / args.speed)  # the owner reads it first; paused: let the 3 s window of `seen` pass
        try:
            api(f"/v1/requests/{rid}/decision", {"action": "approve" if approve else "deny"})
            bump("approved" if approve else "denied")
        except Exception:
            bump("hook_errors")
    try:
        p.wait(timeout=20)
    except subprocess.TimeoutExpired:
        p.kill(); bump("hook_errors")
    bump("events")


def cycle(idx, n):
    k = n % 60
    if args.text == "varied":
        current_names[idx] = varied_name()  # the cwd of the session changes: the daemon renames it
        prompt, note, stop = words(rng.randint(5, 14)), words(rng.randint(3, 10)), None
    elif args.text == "corpus":
        current_names[idx] = CORPUS["name"][k]
        prompt, note, stop = CORPUS["prompt"][k], CORPUS["note"][k], CORPUS["stop"][k]
    else:
        prompt, note, stop = f"tarefa {n}: ajuste o módulo e rode os testes", "", f"[{n}] " + LOREM * (1 + n % 3)
    ev = base(idx, "UserPromptSubmit"); ev["prompt"] = prompt
    send(ev); nap(5)
    permission(idx, n, approve=(n % 3 != 1)); nap(3)
    tool = TOOLS[n % len(TOOLS)][0]
    if args.text == "corpus":
        message = note  # no counter: the same 60 bodies again
    else:
        message = f"Claude needs your permission to use {tool} ({n})" + (" " + note if note else "")
    ev = base(idx, "Notification"); ev.update(notification_type="permission_prompt", title="Permission needed", message=message)
    send(ev); nap(4)
    if stop is None:
        stop = words(rng.randint(40, 140))
    ev = base(idx, "Stop"); ev.update(stop_hook_active=False, last_assistant_message=stop)
    send(ev)
    if n % 10 == 9:
        nap(3)
        ev = base(idx, "Notification"); ev.update(notification_type="idle_prompt", message="Claude is waiting for your input")
        send(ev)


def window():
    out = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(args.widget_pid)],
                         capture_output=True, text=True).stdout.split()
    return out[0] if out else None


def size(wid):
    g = subprocess.run(["xdotool", "getwindowgeometry", wid], capture_output=True, text=True).stdout
    m = re.search(r"Geometry: (\d+)x(\d+)", g)
    return (int(m.group(1)), int(m.group(2))) if m else None


def toggle():
    wid = window()
    if not wid:
        bump("missed_clicks"); return
    before = size(wid)
    # Expanded 340x620: the collapse button; collapsed: the pill itself.
    x, y = (271, 33) if before and before[1] > 200 else ((before[0] // 2, before[1] // 2) if before else (10, 10))
    subprocess.run(["xdotool", "mousemove", "--window", wid, str(x), str(y), "click", "1"], capture_output=True)
    time.sleep(1.5)
    bump("toggles" if size(wid) != before else "missed_clicks")


ap = argparse.ArgumentParser()
ap.add_argument("--mode", choices=["idle", "real"], required=True)
ap.add_argument("--sentinel", required=True)
ap.add_argument("--base", required=True)
ap.add_argument("--token-file", required=True)
ap.add_argument("--widget-pid", type=int, required=True)
ap.add_argument("--round", type=float, default=30)
ap.add_argument("--collapse-every", type=float, default=180)
ap.add_argument("--stats-file")
ap.add_argument("--text", choices=["fixed", "varied", "corpus"], default="fixed")
ap.add_argument("--speed", type=float, default=1)
ap.add_argument("--pause-every", type=float, default=0)
ap.add_argument("--pause-secs", type=float, default=240)
args = ap.parse_args()
token = open(args.token_file).read().strip()
random.seed(12)
stats["pauses"] = 0
if args.text == "corpus":
    CORPUS = make_corpus()

for i in range(4):  # the live sessions, the same in both modes
    ev = base(i, "UserPromptSubmit"); ev["prompt"] = "começar"; send(ev)
    time.sleep(1)
    ev = base(i, "Stop"); ev.update(stop_hook_active=False, last_assistant_message="Pronto, sessão aberta. " + LOREM)
    send(ev)
    time.sleep(1)
if args.mode == "idle":
    sys.exit(0)

start = time.monotonic()
n = 0
next_pause = start + args.pause_every if args.pause_every else None
resume_at = None
next_collapse = start + args.collapse_every
expand_at = None
while True:
    now = time.monotonic()
    if resume_at and now >= resume_at:
        os.kill(args.widget_pid, 18); resume_at = None; paused.clear()  # SIGCONT
    elif next_pause and now >= next_pause and not resume_at and not expand_at:
        paused.set(); os.kill(args.widget_pid, 19); resume_at = now + args.pause_secs  # SIGSTOP
        next_pause += args.pause_every; bump("pauses")
    if resume_at:
        pass
    elif expand_at and now >= expand_at:
        toggle(); expand_at = None
    elif not expand_at and now >= next_collapse:
        toggle(); expand_at = time.monotonic() + 20; next_collapse += args.collapse_every
    if now - start >= n * args.round:
        t0 = time.monotonic()
        if args.text == "corpus" and n == 60:
            stats["first_cycle_min"] = round((time.monotonic() - start) / 60, 1); bump("events", 0)
        cycle(n % 4, n); n += 1
        continue
    time.sleep(1)
