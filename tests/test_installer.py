#!/usr/bin/env python3
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('suite_install', ROOT / 'scripts/install.py')
installer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(installer)

class InstallerTests(unittest.TestCase):
    def test_incomplete_bundle_leaves_existing_programs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); source = root / 'source'; dest = root / 'bin'
            source.mkdir(); dest.mkdir()
            for name in installer.BINS:
                (dest / name).write_text('previous ' + name)
            with self.assertRaises(ValueError):
                installer.install_binaries(source, dest)
            for name in installer.BINS:
                self.assertEqual((dest / name).read_text(), 'previous ' + name)

    def test_mid_install_error_rolls_back_previous_programs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); source = root / 'source'; dest = root / 'bin'
            source.mkdir(); dest.mkdir()
            for name in installer.BINS:
                (source / name).write_text('#!/bin/sh\nexit 0\n'); (source / name).chmod(0o755)
                (dest / name).write_text('previous ' + name)
            (dest / 'vilecolors').unlink(); (dest / 'vilecolors').mkdir()
            with self.assertRaises(ValueError):
                installer.install_binaries(source, dest)
            for name in installer.BINS:
                if name != 'vilecolors':
                    self.assertEqual((dest / name).read_text(), 'previous ' + name)
            self.assertTrue((dest / 'vilecolors').is_dir())

    def test_bundle_checksum_rejects_corruption(self):
        with tempfile.TemporaryDirectory() as d:
            source = Path(d)
            for name in (*installer.BINS, 'VERSION', 'BUILT_AT'):
                (source / name).write_text('original'); (source / name).chmod(0o755)
            (source / 'SHA256SUMS').write_text(''.join(hashlib.sha256(b'original').hexdigest() + '  ' + name + '\n'
                for name in (*installer.BINS, 'VERSION', 'BUILT_AT')))
            installer.verify_bundle(source)
            (source / 'vilebar').write_text('corrupted')
            with self.assertRaisesRegex(ValueError, 'Checksum mismatch: vilebar'):
                installer.verify_bundle(source)

    def test_real_install_preserves_configs_and_defers_browser_setup(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            (home / '.config/vile').mkdir(parents=True)
            original = '{"terminal":"keep-my-terminal","custom_setting":42}\n'
            (home / '.config/vile/config.json').write_text(original)
            env = dict(os.environ, HOME=d, XDG_CONFIG_HOME=d+'/.config', XDG_CACHE_HOME=d+'/.cache')
            env.pop('VILEDESKTOP_REPO_URL', None)
            env.pop('VILEDESKTOP_REPO_BRANCH', None)
            result = subprocess.run([str(ROOT / 'install.sh'), '--skip-dependencies', '--defer-user-setup'],
                                    env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            for name in installer.BINS:
                self.assertEqual(installer.file_sha256(home / '.local/bin' / name),
                                 installer.file_sha256(ROOT / 'dist/x86_64' / name))
            self.assertEqual((home / '.config/vile/config.json').read_text(), original)
            self.assertFalse((home / '.mozilla/native-messaging-hosts/vilefox.json').exists())
            # This is the same later registration step performed by the VileOS installer.
            subprocess.run([str(home / '.local/bin/vilefox'), 'install'], env=env, capture_output=True, check=True)
            host = json.loads((home / '.mozilla/native-messaging-hosts/vilefox.json').read_text())
            self.assertEqual(host['path'], str(home / '.local/bin/vilefox'))
            self.assertEqual((home / '.local/share/vilefox/vilefox-signed.xpi').read_bytes(),
                             (ROOT / 'viledesktop/vilefox/vilefox-signed.xpi').read_bytes())
            self.assertEqual((home / '.config/vile/config.json').read_text(), original)
            # No URL has been supplied yet: fail locally, never contact the old dots repository.
            (home / '.config/vile/update-source.json').write_text('{"repository":""}')
            result = subprocess.run([str(home / '.local/bin/vile'), '--update'], env=env, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('No desktop update repository configured', result.stderr)
            self.assertNotIn('thatsvile/viledebian', result.stdout + result.stderr)

if __name__ == '__main__':
    unittest.main()
