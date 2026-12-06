"""Tests of the tower's GPU mode and its packaging (JAR-124): `python -m unittest` from `scripts/wakeword/`.

No GPU, model nor network needed.
"""

from __future__ import annotations

import io
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

import tomllib

import tower
from common import DataError
from generate import merge_metadata
from gpu import check_session, fell_back, nvidia_libraries


class FallbackTests(unittest.TestCase):
    def test_reads_sherpa_onnx_falling_back_to_the_cpu(self):
        # session.cc:470 of sherpa-onnx 2.0.3, as a CPU wheel prints it when asked for CUDA.
        line = (
            "/project/sherpa-onnx/csrc/session.cc:GetSessionOptionsImpl:470 Please compile with "
            "-DSHERPA_ONNX_ENABLE_GPU=ON. Available providers: CPUExecutionProvider, . Fallback to cpu!"
        )
        self.assertTrue(fell_back(line))
        self.assertTrue(fell_back("Failed to enable CUDA: x. Available providers: y. Fallback to cpu"))
        self.assertTrue(fell_back("Invalid CUDA device_id. CUDA provider is disabled"))

    def test_ignores_the_other_logs(self):
        self.assertFalse(fell_back("offline-tts-pocket-impl.h: Creating a resampler"))


class Session:
    def __init__(self, providers):
        self.providers = providers

    def get_providers(self):
        return self.providers


class SessionTests(unittest.TestCase):
    def test_refuses_a_cuda_session_that_runs_on_the_cpu(self):
        with self.assertRaisesRegex(DataError, "runs on CPUExecutionProvider, cuda asked"):
            check_session(Session(["CPUExecutionProvider"]), "cuda", "mel")

    def test_accepts_a_session_on_the_provider_asked(self):
        check_session(Session(["CUDAExecutionProvider", "CPUExecutionProvider"]), "cuda", "mel")
        check_session(Session(["CPUExecutionProvider"]), "cpu", "mel")


class LibraryTests(unittest.TestCase):
    def test_finds_nvidia_libraries_of_its_system_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            for name in ("nvidia/cu13/lib/libcudart.so.13", "nvidia/cudnn/bin/cudnn64_9.dll", "nvidia/__init__.py"):
                (site / name).parent.mkdir(parents=True, exist_ok=True)
                (site / name).write_bytes(b"")
            self.assertEqual([p.name for p in nvidia_libraries(site, windows=False)], ["libcudart.so.13"])
            self.assertEqual([p.name for p in nvidia_libraries(site, windows=True)], ["cudnn64_9.dll"])

    def test_finds_nothing_without_nvidia_packages(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(nvidia_libraries(Path(tmp), windows=False), [])


class InstallTests(unittest.TestCase):
    def test_unpacks_the_single_folder_of_an_archive_under_the_expected_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "a.tar.bz2"
            with tarfile.open(archive, "w:bz2") as tar:
                info = tarfile.TarInfo("sherpa-onnx-pocket-tts-int8-2026-01-26/vocab.json")
                info.size = 2
                tar.addfile(info, io.BytesIO(b"{}"))
            dest = Path(tmp) / "models" / "pocket-tts-int8"
            dest.parent.mkdir()
            tower.unpack(archive, dest)
            self.assertEqual((dest / "vocab.json").read_text(), "{}")

    def test_every_locked_model_exists_in_models_lock(self):
        ids = {m["id"] for m in tomllib.loads((tower.REPO / "models.lock").read_text(encoding="utf-8"))["models"]}
        self.assertLessEqual(set(tower.LOCKED_MODELS), ids)

    def test_the_tower_and_build_share_one_budget(self):
        import common

        self.assertEqual(tower.BUDGET_BYTES, common.TOWER_BUDGET_BYTES)

    def test_install_only_installs_what_build_needs_and_stops(self):
        from unittest import mock

        self.assertIn("silero-vad-v6", tower.LOCKED_MODELS)  # personal.py's VAD
        self.assertIn("parakeet-tdt-0.6b-v3-int8", tower.LOCKED_MODELS)
        with tempfile.TemporaryDirectory() as tmp:
            args = tower.parser().parse_args(["--root", tmp, "--install-only"])
            args.root = Path(tmp)
            with mock.patch.object(tower, "install") as install, mock.patch.object(tower, "step") as step:
                tower.main_run(args)
        install.assert_called_once_with(Path(tmp))
        step.assert_not_called()  # no download, synthesis nor features


class PackageTests(unittest.TestCase):
    def test_zips_the_data_folder_for_training_and_the_features_alone(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / "data"
            for name in (
                "background/src/a.wav",
                "clips/positive/train/p.wav",
                "clips/metadata.jsonl",
                "clips/pending.jsonl",
                "features/positive_train.npy",
                "downloads/x.tar.gz",
            ):
                (data / name).parent.mkdir(parents=True, exist_ok=True)
                (data / name).write_bytes(b"x")
            (root / tower.REPORT).write_text("{}")
            report: dict = {}
            tower.package(root, report)
            with zipfile.ZipFile(root / tower.SYNTHETIC_ZIP) as z:
                self.assertEqual(
                    sorted(z.namelist()),
                    [
                        "background/src/a.wav",
                        "clips/metadata.jsonl",
                        "clips/positive/train/p.wav",
                        "features/positive_train.npy",
                        "tower-report.json",
                    ],
                )
            with zipfile.ZipFile(root / tower.FEATURES_ZIP) as z:
                self.assertEqual(
                    sorted(z.namelist()), ["clips/metadata.jsonl", "features/positive_train.npy", "tower-report.json"]
                )
            self.assertEqual(set(report["bytes"]), {tower.SYNTHETIC_ZIP, tower.FEATURES_ZIP})


class StepTests(unittest.TestCase):
    def run_step(self, script: str, strict: bool) -> tuple[bool, Path]:
        with tempfile.TemporaryDirectory() as tmp:
            here = Path(tmp) / "scripts"
            here.mkdir()
            (here / "wakeword.py").write_text(script)
            root = Path(tmp) / "root"
            root.mkdir()
            original = tower.HERE
            tower.HERE = here
            try:
                return tower.step(root, {"seconds": {}}, "generate", strict=strict), root
            finally:
                tower.HERE = original

    def test_reports_a_worker_that_fell_back_to_the_cpu(self):
        script = "import sys; print('session.cc: Fallback to cpu!', file=sys.stderr)"
        fell, _ = self.run_step(script, strict=False)
        self.assertTrue(fell)

    def test_stops_at_the_first_fallback_when_cuda_is_required(self):
        script = "import sys, time; print('Fallback to cpu!', file=sys.stderr, flush=True); time.sleep(20)"
        with self.assertRaisesRegex(DataError, "fell back to the CPU"):
            self.run_step(script, strict=True)

    def test_a_clean_step_did_not_fall_back(self):
        self.assertFalse(self.run_step("import sys; print('ok', file=sys.stderr)", strict=False)[0])

    def test_a_failed_step_says_how_to_resume(self):
        with self.assertRaisesRegex(DataError, "run the same command again"):
            self.run_step("raise SystemExit(3)", strict=False)


class MergeTests(unittest.TestCase):
    def test_merges_into_a_fresh_data_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "clips"
            self.assertEqual(merge_metadata(out), [])
            self.assertTrue((out / "metadata.jsonl").is_file())


if __name__ == "__main__":
    unittest.main()
