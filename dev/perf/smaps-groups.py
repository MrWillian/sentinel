#!/usr/bin/env python3
"""Reads /proc/<pid>/smaps of a process and, every --interval minutes, appends to a CSV the
memory of each group of mappings (LEVE-12). Read only: it opens /proc files of the same user
and one HTTP GET to the daemon; no ptrace, no signal, nothing is written to the process.

  smaps-groups.py [--pid PID] [--interval 30] [--out FILE] [--once] [--port 7777]
                  [--token-file ~/.config/sentinel/token] [--duration-min N]

Without --pid it finds the `sentinel-widget` process (the one running ~/.local/bin/sentinel-widget
if there are several). --once writes one sample and exits. Without --once it samples until the
process ends, Ctrl-C, or --duration-min.

CSV (long format, one row per group per sample):
  time,epoch,kind,group,rss_kib,anonymous_kib,swap_kib,size_kib,mappings,sessions
kind is one of:
  total       smaps_rollup of the process (group "rollup"; size_kib is 0)
  heap        the main malloc heap `[heap]`, and the malloc arenas (group "malloc-arenas")
  anon        anonymous mappings with no name and not one of the others (group "anon-sem-nome")
  stack       `[stack]` and thread stacks (group "pilhas")
  special     [vvar], [vdso], [vsyscall] (one group each), [anon:...] named by the program
  file        file-backed mappings, one group per file (group is the path); the Anonymous of a
              file group is its private writable pages (.data, relocations, .bss inside the file)
sessions is the number of sessions in GET /v1/sessions of the daemon (-1 when it does not answer).

How the groups are told apart (no ptrace, only smaps):
  * glibc 2.35+ names the malloc arenas `[anon: glibc: malloc arena]` and the thread stacks
    `[anon: glibc: pthread user stack]`; those names are used when present.
  * Otherwise an arena is an unnamed rw mapping that starts on a 64 MiB boundary, and a thread
    stack is an unnamed rw mapping of 1 to 16 MiB right after a `---p` guard page (heuristic).
"""
import argparse, csv, glob, json, os, re, sys, time, urllib.request

HDR = re.compile(r"^([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ \S+\s*(.*)$")
FIELDS = ("Size", "Rss", "Anonymous", "Swap")
COLS = ["time", "epoch", "kind", "group", "rss_kib", "anonymous_kib", "swap_kib", "size_kib", "mappings", "sessions"]
ARENA_ALIGN = 64 << 20


def find_pid():
    best = None
    for exe in glob.glob("/proc/[0-9]*/exe"):
        try:
            target = os.readlink(exe)
        except OSError:
            continue
        target = target.replace(" (deleted)", "")
        if os.path.basename(target) != "sentinel-widget":
            continue
        pid = int(exe.split("/")[2])
        if target == os.path.expanduser("~/.local/bin/sentinel-widget"):
            return pid
        best = best or pid
    return best


def parse(pid):
    with open(f"/proc/{pid}/smaps") as f:
        return parse_lines(f)


def parse_lines(lines):
    """Mappings of a smaps text: dicts with start, end, perms, name and the FIELDS in KiB."""
    maps = []
    cur = None
    if True:
        for line in lines:
            m = HDR.match(line)
            if m:
                cur = {"start": int(m.group(1), 16), "end": int(m.group(2), 16), "perms": m.group(3),
                       "name": m.group(4).strip().replace(" (deleted)", ""), **{k: 0 for k in FIELDS}}
                maps.append(cur)
                continue
            key, _, rest = line.partition(":")
            if cur is not None and key in FIELDS:
                cur[key] = int(rest.split()[0])
    return maps


def classify(maps):
    """(kind, group) of each mapping, in the order of maps."""
    out = []
    for i, m in enumerate(maps):
        name, perms = m["name"], m["perms"]
        size = m["end"] - m["start"]
        prev = maps[i - 1] if i else None
        if name == "[heap]":
            out.append(("heap", "[heap]"))
        elif name.startswith("[anon: glibc: malloc"):
            out.append(("heap", "malloc-arenas"))
        elif name.startswith("[anon: glibc: pthread"):
            out.append(("stack", "pilhas"))
        elif name.startswith("[stack"):
            out.append(("stack", "pilhas"))
        elif name in ("[vvar]", "[vdso]", "[vsyscall]", "[vvar_vclock]"):
            out.append(("special", name))
        elif name.startswith("[anon:"):
            out.append(("special", name))
        elif name.startswith("["):
            out.append(("special", name))
        elif name == "":
            if perms.startswith("rw") and m["start"] % ARENA_ALIGN == 0 and size <= ARENA_ALIGN:
                out.append(("heap", "malloc-arenas"))
            elif (perms.startswith("rw") and prev is not None and prev["end"] == m["start"] and
                  prev["perms"] == "---p" and prev["name"] == "" and (1 << 20) <= size <= (16 << 20)):
                out.append(("stack", "pilhas"))
            elif perms == "---p" and size <= (1 << 20) and i + 1 < len(maps) and maps[i + 1]["start"] == m["end"] and maps[i + 1]["name"] == "":
                out.append(("stack", "pilhas"))  # the guard page of the next stack (no resident memory)
            elif perms == "---p" and size % ARENA_ALIGN != 0 and m["start"] % ARENA_ALIGN != 0 and prev is not None and prev["end"] == m["start"] and prev["perms"].startswith("rw") and prev["start"] % ARENA_ALIGN == 0:
                out.append(("heap", "malloc-arenas"))  # the PROT_NONE rest of an arena
            else:
                out.append(("anon", "anon-sem-nome"))
        else:
            out.append(("file", name))
    return out


def sessions(port, token_file):
    try:
        token = open(os.path.expanduser(token_file)).read().strip()
        req = urllib.request.Request(f"http://127.0.0.1:{port}/v1/sessions", headers={"Authorization": f"Bearer {token}"})
        with urllib.request.urlopen(req, timeout=5) as r:
            return len(json.load(r)["sessions"])
    except Exception:
        return -1


def rollup(pid):
    r = {"Rss": 0, "Anonymous": 0, "Swap": 0}
    with open(f"/proc/{pid}/smaps_rollup") as f:
        for line in f:
            key, _, rest = line.partition(":")
            if key in r:
                r[key] = int(rest.split()[0])
    return r


def sample(pid, port, token_file):
    maps = parse(pid)
    groups = {}
    for m, (kind, group) in zip(maps, classify(maps)):
        g = groups.setdefault((kind, group), {"rss": 0, "anon": 0, "swap": 0, "size": 0, "n": 0})
        g["rss"] += m["Rss"]; g["anon"] += m["Anonymous"]; g["swap"] += m["Swap"]; g["size"] += m["Size"]; g["n"] += 1
    now = time.time()
    stamp = time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(now))
    n = sessions(port, token_file)
    r = rollup(pid)
    rows = [[stamp, int(now), "total", "rollup", r["Rss"], r["Anonymous"], r["Swap"], 0, len(maps), n]]
    for (kind, group), g in sorted(groups.items(), key=lambda kv: (kv[0][0], -kv[1]["anon"] - kv[1]["swap"])):
        rows.append([stamp, int(now), kind, group, g["rss"], g["anon"], g["swap"], g["size"], g["n"], n])
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--pid", type=int); ap.add_argument("--interval", type=float, default=30, help="minutes")
    ap.add_argument("--out"); ap.add_argument("--once", action="store_true")
    ap.add_argument("--port", type=int, default=7777); ap.add_argument("--token-file", default="~/.config/sentinel/token")
    ap.add_argument("--duration-min", type=float)
    a = ap.parse_args()
    pid = a.pid or find_pid()
    if not pid:
        sys.exit("sentinel-widget não encontrado: passe --pid")
    out = a.out or f"smaps-groups-{pid}-{time.strftime('%Y%m%d-%H%M%S')}.csv"
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    new = not os.path.exists(out) or os.path.getsize(out) == 0
    start = time.time()
    with open(out, "a", newline="") as f:
        w = csv.writer(f)
        if new:
            w.writerow(COLS)
        while True:
            try:
                rows = sample(pid, a.port, a.token_file)
            except PermissionError:
                sys.exit(f"sem permissão para ler /proc/{pid}/smaps: o processo é de outro usuário")
            except (FileNotFoundError, ProcessLookupError):
                print(f"o processo {pid} terminou", file=sys.stderr); break
            w.writerows(rows); f.flush()
            tot = rows[0]
            print(f"{tot[0]} pid {pid}: Anonymous {tot[5]} KiB, Swap {tot[6]} KiB, Rss {tot[4]} KiB, sessões {tot[9]} -> {out}", flush=True)
            if a.once or (a.duration_min and time.time() - start >= a.duration_min * 60):
                break
            time.sleep(a.interval * 60)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
