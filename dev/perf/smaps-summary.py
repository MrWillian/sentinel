#!/usr/bin/env python3
"""Which group of mappings grew, and by how much (MB/h) (LEVE-12).

  smaps-summary.py <smaps-groups.csv> [--window 60] [--top 8] [--min-kib 16]

For every group of the CSV of smaps-groups.py: first and last Anonymous + Swap, the least-squares
slope over the whole run and over the last --window minutes, in MB/h (1 MB = 1024 KiB), and the
change in Rss. Groups are ranked by the slope of the last window; each kind (heap, anon, stack,
file, special) is also summed, and the process total from smaps_rollup comes first.
Anonymous + Swap is what the process allocates wherever the kernel keeps it; Rss falls when
pages go to swap, so it is shown but not used to rank.
"""
import argparse, csv, collections

ap = argparse.ArgumentParser()
ap.add_argument("csv"); ap.add_argument("--window", type=float, default=60)
ap.add_argument("--top", type=int, default=8); ap.add_argument("--min-kib", type=int, default=16)
a = ap.parse_args()

series = collections.defaultdict(dict)  # (kind, group) -> {epoch: (rss, anon+swap)}
epochs = set(); kinds = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0]))
for r in csv.DictReader(open(a.csv)):
    e = int(r["epoch"]); epochs.add(e)
    v = (int(r["rss_kib"]), int(r["anonymous_kib"]) + int(r["swap_kib"]))
    series[(r["kind"], r["group"])][e] = v
    if r["kind"] != "total":
        k = kinds[r["kind"]][e]; k[0] += v[0]; k[1] += v[1]
for kind, d in kinds.items():
    series[("soma", kind)] = {e: tuple(v) for e, v in d.items()}
ts = sorted(epochs)
if len(ts) < 2:
    raise SystemExit("menos de 2 amostras: nada a comparar")
t0, t1 = ts[0], ts[-1]
cut = t1 - a.window * 60


def slope(points):  # points: [(epoch, kib)] -> MB/h
    n = len(points)
    if n < 2:
        return 0.0
    xs = [(e - t0) / 3600 for e, _ in points]; ys = [y for _, y in points]
    sx, sy = sum(xs), sum(ys); sxx = sum(x * x for x in xs); sxy = sum(x * y for x, y in zip(xs, ys))
    den = n * sxx - sx * sx
    return 0.0 if den == 0 else (n * sxy - sx * sy) / den / 1024


rows = []
for key, d in series.items():
    pts = sorted((e, v[1]) for e, v in d.items())
    win = [p for p in pts if p[0] >= cut]
    first, last = pts[0][1], pts[-1][1]
    rss0, rss1 = d[min(d)][0], d[max(d)][0]
    if max(first, last) < a.min_kib and key[0] != "total":
        continue
    rows.append((key, first, last, slope(pts), slope(win), rss1 - rss0, len(win)))
print(f"amostras: {len(ts)}, de {t0} a {t1} ({(t1 - t0) / 60:.0f} min); janela final: {a.window:.0f} min")
print(f"{'tipo':8} {'grupo':52} {'início':>9} {'fim':>9} {'MB/h tudo':>10} {'MB/h janela':>12} {'ΔRss':>8}   (Anonymous+Swap, KiB)")
total = [r for r in rows if r[0][0] == "total"]
sums = sorted((r for r in rows if r[0][0] == "soma"), key=lambda r: -r[4])
rest = sorted((r for r in rows if r[0][0] not in ("total", "soma")), key=lambda r: -r[4])[:a.top]
for r in total + sums + rest:
    (kind, group), first, last, s_all, s_win, drss, _ = r
    print(f"{kind:8} {group[-52:]:52} {first:9d} {last:9d} {s_all:+10.2f} {s_win:+12.2f} {drss:+8d}")
if rest and rest[0][4] > 0:
    print(f"\nO grupo que mais cresce na janela: {rest[0][0][0]} {rest[0][0][1]} ({rest[0][4]:+.2f} MB/h).")
