#!/usr/bin/env python3
"""Tests of smaps-groups.py on a synthetic smaps (run: python3 -I dev/perf/test_smaps.py)."""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("sg", os.path.join(os.path.dirname(os.path.abspath(__file__)), "smaps-groups.py"))
sg = importlib.util.module_from_spec(spec); spec.loader.exec_module(sg)


def m(start, end, perms, name="", rss=0, anon=0, swap=0):
    kib = (end - start) // 1024
    return (f"{start:x}-{end:x} {perms} 00000000 00:00 0 {name}\n"
            f"Size: {kib} kB\nRss: {rss} kB\nAnonymous: {anon} kB\nSwap: {swap} kB\n")


MiB = 1 << 20
TEXT = "".join([
    m(0x5555_0000_0000, 0x5555_0000_4000, "r-xp", "/home/u/.local/bin/sentinel-widget", rss=16),
    m(0x5555_0100_0000, 0x5555_0200_0000, "rw-p", "[heap]", rss=900, anon=900),
    m(0x7f00_0000_0000, 0x7f00_0400_0000, "rw-p", "", rss=300, anon=300, swap=50),       # 64 MiB aligned: arena
    m(0x7f00_0400_0000, 0x7f00_0800_0000, "---p"),                                        # rest of the arena
    m(0x7f10_0000_0000, 0x7f10_0000_1000, "---p"),                                        # guard page
    m(0x7f10_0000_1000, 0x7f10_0080_1000, "rw-p", "", rss=40, anon=40),                   # 8 MiB: thread stack
    m(0x7f20_0010_0000, 0x7f20_0020_0000, "rw-p", "", rss=80, anon=80),                   # plain anonymous
    m(0x7f30_0000_0000, 0x7f30_0010_0000, "rw-p", "/usr/lib/libgtk-4.so.1 (deleted)", rss=70, anon=60),
    m(0x7f30_0020_0000, 0x7f30_0030_0000, "r--p", "/usr/lib/libgtk-4.so.1", rss=500),
    m(0x7f40_0000_0000, 0x7f40_0000_4000, "r--p", "[vvar]"),
    m(0x7f40_0000_4000, 0x7f40_0000_6000, "r-xp", "[vdso]", rss=8),
    m(0x7ffc_0000_0000, 0x7ffc_0002_1000, "rw-p", "[stack]", rss=20, anon=20),
])


class Groups(unittest.TestCase):
    def test_kinds_and_sums(self):
        maps = sg.parse_lines(TEXT.splitlines(True))
        got = {}
        for mp, key in zip(maps, sg.classify(maps)):
            g = got.setdefault(key, [0, 0, 0]); g[0] += mp["Rss"]; g[1] += mp["Anonymous"]; g[2] += mp["Swap"]
        self.assertEqual(got[("heap", "[heap]")], [900, 900, 0])
        self.assertEqual(got[("heap", "malloc-arenas")], [300, 300, 50])
        self.assertEqual(got[("stack", "pilhas")], [60, 60, 0])  # the thread stack and [stack]
        self.assertEqual(got[("anon", "anon-sem-nome")], [80, 80, 0])
        self.assertEqual(got[("file", "/usr/lib/libgtk-4.so.1")], [570, 60, 0])  # two mappings, "(deleted)" stripped
        self.assertEqual(got[("special", "[vvar]")][0], 0)
        self.assertEqual(got[("special", "[vdso]")][0], 8)
        self.assertEqual(sum(v[1] for v in got.values()), 900 + 300 + 60 + 80 + 60)

    def test_own_process_is_read(self):
        rows = sg.sample(os.getpid(), 1, "/nonexistent")
        self.assertEqual(rows[0][2], "total")
        self.assertEqual(rows[0][9], -1)  # no daemon: -1
        self.assertTrue(any(r[2] == "heap" for r in rows))


if __name__ == "__main__":
    unittest.main()
