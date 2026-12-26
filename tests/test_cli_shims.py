#!/usr/bin/env python3
"""Unit tests for docker/cli/grep-shim and docker/cli/find-shim."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
GREP_SHIM = REPO_ROOT / "docker" / "cli" / "grep-shim"
FIND_SHIM = REPO_ROOT / "docker" / "cli" / "find-shim"


class TestCliShims(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "src").mkdir()
        (self.root / "node_modules").mkdir()
        (self.root / "src" / "app.py").write_text("alpha = 1\ntarget_token = 42\n", encoding="utf-8")
        (self.root / "node_modules" / "junk.js").write_text("target_token = 999\n", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def test_grep_shim_pipe_uses_raw_grep(self):
        proc = subprocess.run(
            ["python3", str(GREP_SHIM), "-i", "hello"],
            input="Hello World\nOther line\n",
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertEqual(proc.stdout.strip(), "Hello World")

    def test_grep_shim_single_file(self):
        proc = subprocess.run(
            ["python3", str(GREP_SHIM), "-n", "target_token", str(self.root / "src" / "app.py")],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("2:target_token = 42", proc.stdout)

    def test_grep_shim_recursive_routes_to_rg_and_respects_ignore(self):
        if not shutil.which("rg"):
            self.skipTest("rg not installed in test environment")
        rc_path = self.root / "ripgreprc"
        ignore_path = REPO_ROOT / "docker" / "cli" / "aina.ignore"
        rc_path.write_text(
            f"--ignore-file={ignore_path}\n--max-filesize=2M\n--max-columns=400\n--no-messages\n",
            encoding="utf-8",
        )
        env = os.environ.copy()
        env["RIPGREP_CONFIG_PATH"] = str(rc_path)
        proc = subprocess.run(
            ["python3", str(GREP_SHIM), "-rn", "--exclude-dir=ignored", "target_token", str(self.root)],
            capture_output=True,
            text=True,
            env=env,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("src/app.py:2:target_token = 42", proc.stdout)
        self.assertNotIn("node_modules/junk.js", proc.stdout)

    def test_grep_shim_allow_raw_bypass(self):
        env = os.environ.copy()
        env["ALLOW_RAW_GREP"] = "1"
        proc = subprocess.run(
            ["python3", str(GREP_SHIM), "-rn", "target_token", str(self.root)],
            capture_output=True,
            text=True,
            env=env,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("node_modules/junk.js", proc.stdout)

    def test_find_shim_blocks_unbounded_root_scan(self):
        proc = subprocess.run(
            ["bash", str(FIND_SHIM), "/", "-name", "something"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 2)
        self.assertIn("Refused unbounded 'find /'", proc.stderr)

    def test_find_shim_allows_bounded_dir_and_maxdepth(self):
        proc = subprocess.run(
            ["bash", str(FIND_SHIM), str(self.root / "src"), "-type", "f", "-name", "*.py"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0)
        self.assertIn("app.py", proc.stdout)

        proc2 = subprocess.run(
            ["bash", str(FIND_SHIM), "/", "-name", "etc", "-maxdepth", "1"],
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(proc2.returncode, 2)


if __name__ == "__main__":
    unittest.main()
