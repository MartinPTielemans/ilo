import io
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import core_syntax


def write(path, text=""):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


class MacPack(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = os.path.realpath(scratch.name)
        self.home = os.path.join(self.scratch, "Users", "alice")
        self.checkout = os.path.join(self.home, "Projects", "woven")
        self.src = os.path.join(self.checkout, "engine", ".deps", "src")
        env = {"HOME": self.home, "USER": "alice", "LOGNAME": "alice"}
        patcher = mock.patch.dict(os.environ, env)
        patcher.start()
        self.addCleanup(patcher.stop)

        src = self.src
        write(os.path.join(self.checkout, "core", "browser_core.cc"), "int core;\n")
        write(os.path.join(src, "base", "base.h"), "#pragma once\n")
        os.symlink(os.path.join(self.checkout, "core"), os.path.join(src, "browser_core"))
        os.symlink(os.path.join(src, "base", "base.h"), os.path.join(src, "base", "linked.h"))
        climb = "../" * len(os.path.join(src, "base").strip("/").split("/"))
        os.symlink(climb + os.path.join(src, "base", "base.h").lstrip("/"), os.path.join(src, "base", "back.h"))
        write(os.path.join(self.home, "secret.h"), "secret\n")
        os.symlink(os.path.join(self.home, "secret.h"), os.path.join(src, "base", "escape.h"))
        write(os.path.join(src, core_syntax.FLAG_FILES[0]))
        write(os.path.join(src, core_syntax.CLANG, "bin", "clang"))

    def build(self, out):
        src, at = self.src, os.path.join(self.src, out)
        write(
            os.path.join(at, "obj", "browser_core", "browser_core.ninja"),
            f"cflags = -isysroot ../../../sdk -fdebug-prefix-map={src}=. -I{src}/out\n"
            "build obj/browser_core/browser_core.o: cxx ../../browser_core/browser_core.cc\n",
        )
        write(os.path.join(at, "args.gn"), f'pgo_data_path = "{src}/chrome/build/pgo.profdata"\n')
        write(os.path.join(at, "gen", "made.h"), f"// from {src}/browser_core/x.mojom\n")
        write(os.path.join(at, "gen", "plain.h"), "#pragma once\n")

    def pack(self, *out):
        archive = os.path.join(self.scratch, "core-syntax.tar.zst")
        with mock.patch("sys.stdout", io.StringIO()):
            core_syntax.pack(self.src, archive, *out)
        tar = subprocess.run(["zstd", "-dc", archive], capture_output=True, check=True).stdout
        with tarfile.open(fileobj=io.BytesIO(tar)) as t:
            for m in t.getmembers():
                self.assertEqual((m.uid, m.gid, m.uname, m.gname), (0, 0, "", ""), m.name)
            return {
                m.name: (m.linkname, t.extractfile(m).read() if m.isfile() else b"")
                for m in t.getmembers()
            }

    def assert_anonymous(self, packed):
        for name, (link, data) in packed.items():
            for machine in [self.home, "/Users/alice", "/alice/", self.checkout]:
                self.assertNotIn(machine, name + link)
                self.assertNotIn(machine.encode(), data, name)

    def test_names_no_mac_home_account_or_checkout(self):
        self.build("out/Release")
        packed = self.pack()
        self.assert_anonymous(packed)
        ninja = packed["src/out/Release/obj/browser_core/browser_core.ninja"][1]
        self.assertIn(b"-fdebug-prefix-map=../..=. -I../../out", ninja)
        self.assertEqual(packed["src/base/linked.h"], ("", b"#pragma once\n"))
        self.assertEqual(packed["src/base/back.h"], ("", b"#pragma once\n"))
        self.assertNotIn("src/base/escape.h", packed)
        self.assertIn("src/out/Release/core-files.txt", packed)

    def test_packs_the_build_out_dir_as_release(self):
        self.build("out/Other")
        packed = self.pack("out/Other")
        self.assert_anonymous(packed)
        self.assertIn("src/out/Release/obj/browser_core/browser_core.ninja", packed)
        self.assertIn("src/out/Release/gen/made.h", packed)
        self.assertFalse([n for n in packed if n.startswith("src/out/Other")])

    def test_stops_on_a_home_path_it_cannot_rewrite(self):
        self.build("out/Release")
        write(
            os.path.join(self.src, "out", "Release", "gen", "leak.h"),
            f"// {os.path.join(self.home, 'elsewhere')}\n",
        )
        with self.assertRaises(SystemExit) as stopped:
            self.pack()
        self.assertIn("name the build machine's home", str(stopped.exception))
        self.assertFalse(os.path.exists(os.path.join(self.scratch, "core-syntax.tar.zst")))


class SelectJobs(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.core = os.path.join(scratch.name, "core")
        write(os.path.join(self.core, "browser_core.cc"), '#include "tab.h"\n')
        write(os.path.join(self.core, "tab.h"), '#include "base.h"\n')
        write(os.path.join(self.core, "base.h"), "#pragma once\n")
        write(os.path.join(self.core, "tab.cc"), '#include "browser_core/tab.h"\n')
        write(os.path.join(self.core, "other.cc"), "int other;\n")
        self.jobs = [
            ("browser_core.cc", "cxx", {}, "browser_core"),
            ("tab.cc", "cxx", {}, "browser_core"),
            ("other.cc", "cxx", {}, "browser_core"),
        ]

    def test_single_cc_checks_only_that_file(self):
        selected, _ = core_syntax.select_jobs(self.jobs, self.core, ["core/other.cc"])
        self.assertEqual([j[0] for j in selected], ["other.cc"])

    def test_header_change_follows_transitive_includes(self):
        selected, _ = core_syntax.select_jobs(self.jobs, self.core, ["core/base.h"])
        self.assertEqual([j[0] for j in selected], ["browser_core.cc", "tab.cc"])

    def test_engine_or_public_header_checks_all(self):
        selected, _ = core_syntax.select_jobs(self.jobs, self.core, ["engine/series"])
        self.assertEqual(len(selected), len(self.jobs))
        selected, _ = core_syntax.select_jobs(self.jobs, self.core, ["core/public/browser_core.h"])
        self.assertEqual(len(selected), len(self.jobs))

    def test_non_core_change_runs_smoke_file(self):
        selected, _ = core_syntax.select_jobs(self.jobs, self.core, [".github/workflows/pr.yml"])
        self.assertEqual([j[0] for j in selected], ["browser_core.cc"])


if __name__ == "__main__":
    unittest.main()
