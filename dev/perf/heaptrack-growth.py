#!/usr/bin/env python3
"""Top leaked-and-not-freed call sites that grew between two heaptrack runs (LEVE-12).

  heaptrack-growth.py <late.folded> <early.folded> [--top 5] [--depth 7]

The inputs are `heaptrack_print --flamegraph-cost-type leaked -F out.folded` of the two runs
(dev/perf/heaptrack-print.sh). Raw addresses change between runs (ASLR), so frames that
heaptrack could not name are dropped, and a call site is the `depth` innermost named frames
(allocator side first). Prints the sites with the largest growth in bytes, with their stack
(outermost caller last) and the number of unnamed frames dropped.
"""
import argparse, collections, re

ap = argparse.ArgumentParser()
ap.add_argument("late"); ap.add_argument("early")
ap.add_argument("--top", type=int, default=5); ap.add_argument("--depth", type=int, default=7)
a = ap.parse_args()
HEX = re.compile(r"^0x[0-9a-f]+$")
ALLOC = {"malloc", "calloc", "realloc", "g_malloc", "g_malloc0", "g_realloc", "g_malloc_n", "g_malloc0_n",
         "g_realloc_n", "g_try_malloc", "g_try_malloc0", "g_try_realloc", "g_slice_alloc", "g_slice_alloc0",
         "posix_memalign", "aligned_alloc", "operator new", "g_memdup", "g_memdup2", "g_strdup", "g_strndup",
         "g_strdup_printf", "g_strdup_vprintf", "__rust_alloc", "__rdl_alloc", "__rust_realloc", "__rdl_realloc"}


def load(path):
    d = collections.Counter(); stacks = {}
    for line in open(path):
        s, _, n = line.rstrip().rpartition(" ")
        frames = [f for f in s.split(";") if f]  # outermost first
        named = [f for f in frames if not HEX.match(f)]
        key = tuple(reversed(named))[:a.depth]  # innermost first
        d[key] += int(n); stacks[key] = (len(frames) - len(named))
    return d, stacks


late, ls = load(a.late); early, _ = load(a.early)
delta = {k: late.get(k, 0) - early.get(k, 0) for k in set(late) | set(early)}
print(f"leaked, late {sum(late.values())} B, early {sum(early.values())} B, delta {sum(delta.values()):+d} B")
for k, v in sorted(delta.items(), key=lambda x: -x[1])[:a.top]:
    print(f"\n{v:+d} B (late {late.get(k,0)}, early {early.get(k,0)}); {ls.get(k,0)} unnamed frames dropped")
    for f in k:
        print("   ", f)
