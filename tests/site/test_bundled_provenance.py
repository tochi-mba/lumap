"""Static provenance and licence consistency checks for bundled installer tools."""

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]


class BundledProvenanceTests(unittest.TestCase):
    def test_ffmpeg_pin_matches_source_commit_and_verifies_licence_hash(self) -> None:
        script = (ROOT / "installer" / "fetch-ffmpeg.ps1").read_text(encoding="utf-8")
        build_m = re.search(r'\$Build\s*=\s*"([^"]+)"', script)
        commit_m = re.search(r'\$SourceCommit\s*=\s*"([0-9a-f]+)"', script)
        sha_m = re.search(r'\$Sha256\s*=\s*"([0-9a-f]{64})"', script)
        tag_m = re.search(r'\$Tag\s*=\s*"([^"]+)"', script)
        self.assertIsNotNone(build_m)
        self.assertIsNotNone(commit_m)
        self.assertIsNotNone(sha_m)
        self.assertIsNotNone(tag_m)
        assert build_m and commit_m and sha_m and tag_m
        self.assertIn(f"-g{commit_m.group(1)}", build_m.group(1))
        for marker in (
            "SHA-256 of the archive:",
            "SHA-256 of LICENSE.txt:",
            "Source commit:",
            "Build release:",
            "Downloaded from ",
        ):
            self.assertIn(marker, script)
        self.assertIn("(Get-Hash $copiedLicense) -ne $archiveLicenseHash", script)

    def test_python_script_preserves_archive_licence_and_fails_if_missing(self) -> None:
        script = (ROOT / "installer" / "fetch-python.ps1").read_text(encoding="utf-8")
        self.assertIn('throw "The Python embeddable archive has no LICENSE.txt.', script)
        self.assertIn("VERSION.txt", script)
        self.assertIn("PSF-2.0", script)
        self.assertNotIn('Set-Content -Path (Join-Path $Destination "LICENSE.txt")', script)

    def test_model_pins_match_models_notice(self) -> None:
        script = (ROOT / "installer" / "fetch-models.ps1").read_text(encoding="utf-8")
        notice = (ROOT / "models" / "NOTICE.txt").read_text(encoding="utf-8")
        hashes = re.findall(r'Sha256\s*=\s*"([0-9a-f]{64})"', script)
        self.assertGreaterEqual(len(hashes), 2)
        for digest in hashes[:2]:
            self.assertIn(digest, notice)

    def test_smoke_test_and_notice_check_ffmpeg_provenance_and_zip(self) -> None:
        smoke = (ROOT / "installer" / "smoke-test.ps1").read_text(encoding="utf-8")
        for needle in (
            "Source commit:",
            "Build release:",
            "actualFfmpegLicHash -ne $expectedFfmpegLicHash",
            "zipGotLicHash -ne $zipWantLicHash",
            "ffmpeg\\LICENSE.txt",
            "ffmpeg\\VERSION.txt",
            "models\\LICENSE-APACHE.txt",
            "models\\NOTICE.txt",
            "python\\LICENSE.txt",
            "python\\VERSION.txt",
        ):
            self.assertIn(needle, smoke)

        notice = (ROOT / "NOTICE.md").read_text(encoding="utf-8")
        for needle in (
            "ffmpeg-n8.1.3-27-g8dca1586f4-win64-lgpl-shared-8.1",
            "autobuild-2026-10-31-12-59",
            "https://github.com/FFmpeg/FFmpeg/commit/8dca1586f4",
            "ffmpeg\\LICENSE.txt",
            "ffmpeg\\VERSION.txt",
            "models/NOTICE.txt",
        ):
            self.assertIn(needle, notice)
        self.assertNotIn("\u2014", notice)


if __name__ == "__main__":
    unittest.main()
