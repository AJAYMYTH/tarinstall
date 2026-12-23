"""Tests use a temporary-path copy of the CLI, never actual sudo or system DNF."""
import errno
import io
import os
import pathlib
import pty
import subprocess
import tarfile
import tempfile
import unittest
import zipfile

SOURCE = pathlib.Path(__file__).resolve().parents[1] / "tarinstall"


class CliTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="tarinstall-tests-")
        self.addCleanup(self.tmp.cleanup)
        self.root = pathlib.Path(self.tmp.name)
        self.home = self.root / "home"
        self.home.mkdir()
        for name in ("bin", "menu", "src/demo", "native"):
            (self.root / name).mkdir(parents=True)
        source = SOURCE.read_text()
        for original, replacement in {
            "/opt/tarinstall": self.root / "base",
            "/usr/local/bin": self.root / "bin",
            "/usr/local/share/applications": self.root / "menu",
            "/usr/bin/xdg-user-dir": self.root / "nonexistent",
            "/usr/bin/rpm": self.root / "native/rpm",
            "/usr/bin/dnf": self.root / "native/dnf",
        }.items():
            source = source.replace(f'Path("{original}")', f'Path("{replacement}")')
        source = source.replace("os.geteuid()!=0", "False")
        source = source.replace("os.geteuid()==0", "False")
        source = source.replace("p.stat().st_uid!=0", "p.stat().st_uid!=os.getuid()")
        self.cli = self.root / "bin/tarinstall"
        self.cli.write_text(source)
        self.cli.chmod(0o755)
        self.exe = self.root / "src/demo/demo"
        self.exe.write_text("#!/bin/bash\nprintf 'demo-v1\\n'\n")
        self.exe.chmod(0o755)
        self.env = dict(os.environ, HOME=str(self.home))

    def call(self, *args, approve=None, ok=True):
        cmd = [str(self.cli), *map(str, args)]
        if approve is None:
            result = subprocess.run(cmd, env=self.env, capture_output=True, text=True)
            output = result.stdout + result.stderr
            self.assertEqual(result.returncode == 0, ok, output)
            return output
        pid, fd = pty.fork()
        if pid == 0:
            os.execve(cmd[0], cmd, self.env)
        data = b""
        sent = False
        try:
            while True:
                try:
                    chunk = os.read(fd, 65536)
                except OSError as exc:
                    if exc.errno == errno.EIO:
                        break
                    raise
                if not chunk:
                    break
                data += chunk
                if b"[y/N]" in data and not sent:
                    os.write(fd, b"y\n" if approve else b"n\n")
                    sent = True
        finally:
            os.close(fd)
            _, status = os.waitpid(pid, 0)
        output = data.decode(errors="replace")
        self.assertEqual(os.waitstatus_to_exitcode(status) == 0, ok, output)
        self.assertTrue(sent, output)
        return output

    def tar(self, filename, mode="w:gz"):
        archive = self.root / filename
        with tarfile.open(archive, mode) as tf:
            tf.add(self.exe.parent, arcname="demo")
        return archive

    def test_all_tar_extensions(self):
        for ext, mode in [
            (".tar", "w"), (".tar.gz", "w:gz"), (".tgz", "w:gz"),
            (".tar.xz", "w:xz"), (".txz", "w:xz"),
            (".tar.bz2", "w:bz2"), (".tbz2", "w:bz2"), (".tbz", "w:bz2"),
        ]:
            with self.subTest(ext=ext):
                self.assertIn("demo/demo", self.call("inspect", self.tar("demo"+ext, mode)))

    def test_portable_lifecycle(self):
        archive = self.tar("demo-v1.tar.gz")
        shortcut = self.home / "Desktop/tarinstall-demo.desktop"
        self.assertIn("Cancelled", self.call("install", archive, approve=False))
        self.assertFalse(shortcut.exists())
        self.call("install", archive, "--id", "demo", "--name", "Demo", approve=True)
        self.assertTrue(shortcut.exists())
        self.assertIn("Name=Demo", shortcut.read_text())
        self.assertTrue(shortcut.stat().st_mode & 0o111)
        self.assertIn("Demo", self.call("list"))
        self.exe.write_text("#!/bin/bash\nprintf 'demo-v2\\n'\n")
        second = self.tar("demo-v2.tar.gz")
        self.call("update", "demo", second, "--no-shortcut", approve=True)
        self.assertFalse(shortcut.exists())
        self.assertEqual(subprocess.check_output([self.root / "bin/demo"], text=True), "demo-v2\n")
        self.call("rollback", "demo", approve=True)
        self.assertEqual(subprocess.check_output([self.root / "bin/demo"], text=True), "demo-v1\n")
        self.assertTrue(shortcut.exists())
        self.call("shortcut", "demo", "--remove")
        self.assertFalse(shortcut.exists())
        self.call("shortcut", "demo")
        self.assertTrue(shortcut.exists())
        self.call("reinstall", "demo", second, approve=True)
        self.call("uninstall", "demo", approve=True)
        self.assertFalse(shortcut.exists())
        self.assertFalse((self.root / "bin/demo").exists())

    def test_tar_unsafe_members(self):
        for name, typ, target in [
            ("../escape", tarfile.REGTYPE, ""),
            ("/escape", tarfile.REGTYPE, ""),
            ("link", tarfile.SYMTYPE, "../../escape"),
            ("hardlink", tarfile.LNKTYPE, "/etc/passwd"),
            ("device", tarfile.CHRTYPE, ""),
        ]:
            with self.subTest(name=name):
                path = self.root / "unsafe.tar.gz"
                with tarfile.open(path, "w:gz") as tf:
                    info = tarfile.TarInfo(name)
                    info.type = typ
                    info.linkname = target
                    tf.addfile(info, io.BytesIO(b"") if typ == tarfile.REGTYPE else None)
                self.call("inspect", path, ok=False)

    def test_canonical_symlink(self):
        archive = self.root / "demo.tar.gz"
        with tarfile.open(archive, "w:gz") as tf:
            tf.add(self.exe.parent, arcname="demo")
            info = tarfile.TarInfo("demo/alias")
            info.type = tarfile.SYMTYPE
            info.linkname = "missing-directory/../demo"
            tf.addfile(info)
        self.call("install", archive, approve=True)
        alias = self.root / "base/apps/demo/current/payload/demo/alias"
        self.assertEqual(os.readlink(alias), "demo")
        self.assertEqual(alias.read_text(), self.exe.read_text())

    def test_zip_install_and_traversal(self):
        archive = self.root / "demo.zip"
        with zipfile.ZipFile(archive, "w") as z:
            z.write(self.exe, "demo/demo")
        self.call("install", archive, approve=True)
        self.assertEqual(subprocess.check_output([self.root / "bin/demo"], text=True), "demo-v1\n")
        bad = self.root / "bad.zip"
        with zipfile.ZipFile(bad, "w") as z:
            z.writestr("../escape", "bad")
        self.call("inspect", bad, ok=False)
        with zipfile.ZipFile(bad, "w") as z:
            info = zipfile.ZipInfo("link")
            info.create_system = 3
            info.external_attr = 0o120777 << 16
            z.writestr(info, "../escape")
        self.call("inspect", bad, ok=False)

    def test_appimage_recognition_without_execution(self):
        fixture = self.root / "demo.AppImage"
        fixture.write_bytes(b"\x7fELF"+bytes(4)+b"AI\x02"+bytes(100))
        self.assertIn("application.AppImage", self.call("inspect", fixture))
        self.call("install", fixture, approve=True)
        target = self.root / "base/apps/demo/current/payload/application.AppImage"
        self.assertEqual(target.read_bytes(), fixture.read_bytes())
        self.assertTrue(target.stat().st_mode & 0o111)
        bad = self.root / "bad.AppImage"
        bad.write_bytes(b"invalid")
        self.call("inspect", bad, ok=False)

    def test_native_rpm_routing_mocked(self):
        rpm = self.root / "native/rpm"
        rpm.write_text("#!/bin/bash\nif [[ $1 == -qp ]]; then printf demo; else printf /usr/share/doc/demo; fi\n")
        rpm.chmod(0o755)
        log = self.root / "dnf.log"
        dnf = self.root / "native/dnf"
        dnf.write_text(f'#!/bin/bash\nprintf "%s\\n" "$@" >> "{log}"\n')
        dnf.chmod(0o755)
        fixture = self.root / "demo.rpm"
        fixture.write_bytes(b"mock RPM")
        self.call("install", fixture, approve=False)
        self.assertFalse(log.exists())
        self.call("install", fixture, approve=True)
        self.assertIn("install", log.read_text())
        self.call("rpm-remove", "demo", approve=True)
        self.assertIn("remove", log.read_text())


if __name__ == "__main__":
    unittest.main()
