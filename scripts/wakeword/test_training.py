"""Tests of the feature models and the training (JAR-90): `python -m unittest` in this folder."""

from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

import numpy as np

HAS_TORCH = all(importlib.util.find_spec(m) for m in ("torch", "torchaudio"))
"""torch comes from the CPU index, not requirements.txt: without it these tests are skipped."""

if HAS_TORCH:
    import torch
    import torchaudio

    import feature_models
    import train
    from feature_models import PREFIX, embedding_module, mel_module


def random_google_weights(seed: int = 0) -> dict[str, np.ndarray]:
    """Weights with the names and shapes of Google's `speech_embedding` checkpoint."""
    rng = np.random.default_rng(seed)
    w = {PREFIX + "ZeroMeanConv2d/weights": rng.normal(size=(3, 3, 1, 24))}
    channels = [24, 24, 24, 48, 48, 48, 48, 72, 72, 72, 72, 96, 96, 96, 96, 96, 96, 96, 96, 96]
    for n in range(1, 20):
        kernel = (1, 3) if n % 2 == 1 and n != 19 else (3, 1)
        name = "Conv" if n == 1 else f"Conv_{n - 1}"
        w[PREFIX + f"{name}/weights"] = rng.normal(scale=0.2, size=(*kernel, channels[n - 1], channels[n]))
    for n in range(19):
        bn = "BatchNorm" if n == 0 else f"BatchNorm_{n}"
        c = channels[n]
        w[PREFIX + f"{bn}/gamma"] = rng.uniform(0.5, 1.5, c)
        w[PREFIX + f"{bn}/beta"] = rng.normal(size=c)
        w[PREFIX + f"{bn}/moving_mean"] = rng.normal(size=c)
        w[PREFIX + f"{bn}/moving_variance"] = rng.uniform(0.5, 2.0, c)
    return {k: v.astype(np.float32) for k, v in w.items()}


@unittest.skipUnless(HAS_TORCH, "torch is not installed")
class FeatureModelTests(unittest.TestCase):
    def test_mel_is_torchaudios_transform(self):
        # The DFT as two convolutions must equal torchaudio's own STFT-based transform.
        audio = torch.from_numpy(np.random.default_rng(1).normal(scale=3000, size=(1, 32000)).astype(np.float32))
        reference = torchaudio.transforms.AmplitudeToDB("power", top_db=80.0)(
            torchaudio.transforms.MelSpectrogram(
                16000,
                n_fft=512,
                win_length=400,
                hop_length=160,
                f_min=60.0,
                f_max=3800.0,
                n_mels=32,
                power=2.0,
                center=False,
                norm="slaney",
                mel_scale="slaney",
            )(audio)
        )
        with torch.no_grad():
            ours = mel_module()(audio)[:, 0].transpose(1, 2)
        self.assertEqual(ours.shape, reference.shape)
        self.assertLess(float((ours - reference).abs().max()), 1e-3)

    def test_mel_frames_follow_openwakewords_hop(self):
        with torch.no_grad():
            out = mel_module()(torch.zeros(1, 12400) + 1.0)
        self.assertEqual(tuple(out.shape), (1, 1, (12400 - 512) // 160 + 1, 32))

    def test_the_floor_follows_the_batchs_peak_as_v051(self):
        # v0.5.1 floors at 80 dB below the whole batch's peak, not each clip's.
        rng = np.random.default_rng(4)
        loud = rng.normal(scale=3000, size=16000)
        quiet = rng.normal(scale=3, size=16000)
        batch = torch.from_numpy(np.stack([loud, quiet]).astype(np.float32))
        with torch.no_grad():
            together = mel_module()(batch)
            alone = mel_module()(batch[1:])
        self.assertAlmostEqual(float(together.min()), float(together.max()) - 80.0, places=3)
        self.assertGreater(float((together[1] - alone[0]).abs().max()), 1.0)

    def test_embedding_gives_one_vector_per_76_frames(self):
        with torch.no_grad():
            out = embedding_module(random_google_weights())(torch.randn(3, 76, 32, 1))
        self.assertEqual(tuple(out.shape), (3, 1, 1, 96))

    def test_v051_layout_drops_googles_first_relu(self):
        w = random_google_weights(2)
        x = torch.randn(2, 76, 32, 1)
        with torch.no_grad():
            ours, google = embedding_module(w)(x), embedding_module(w, google_relu=True)(x)
        self.assertGreater(float((ours - google).abs().max()), 1e-3)

    def test_missing_weight_is_an_error(self):
        w = random_google_weights()
        del w[PREFIX + "Conv_18/weights"]
        with self.assertRaises(feature_models.DataError):
            embedding_module(w)


@unittest.skipUnless(HAS_TORCH, "torch is not installed")
class TrainingTests(unittest.TestCase):
    def test_learning_rate_warms_up_holds_and_decays(self):
        lr = [train.learning_rate(s, 100, 20, 33, 1.0) for s in range(100)]
        self.assertEqual(lr[0], 0.0)
        self.assertAlmostEqual(lr[10], 0.5)
        self.assertEqual(lr[30], 1.0)
        self.assertEqual(lr[53], 1.0)
        self.assertLess(lr[99], 0.01)

    def test_each_class_keeps_its_share_of_the_loss_whatever_the_mix(self):
        # 50 positives among 1,124 examples: with the class weights, the positives still carry 1 / (1 + w).
        for n_pos, n_neg in ((50, 1074), (5, 300), (120, 8)):
            y = torch.cat([torch.ones(n_pos), torch.zeros(n_neg)])
            w = train.class_weights(y, 30.0)
            share = float(w[y == 1].sum() / w.sum())
            self.assertAlmostEqual(share, 1 / 31, places=5)
            self.assertAlmostEqual(float(w.mean()), 1.0, places=5)

    def test_a_wake_counts_once_within_the_refractory_time(self):
        scores = np.zeros(100)
        scores[[10, 11, 12, 25, 26, 27, 60]] = 0.9
        self.assertEqual(train.activations(scores, 0.5, 16), 3)  # 10-12 and 25-27 are one wake, 60 another

    def test_best_prefers_recall_under_the_target(self):
        history = [
            {"recall": 0.99, "false_wakes_per_hour": 5.0},
            {"recall": 0.80, "false_wakes_per_hour": 0.1},
            {"recall": 0.85, "false_wakes_per_hour": 0.2},
        ]
        self.assertEqual(train.best(history)["recall"], 0.85)
        self.assertEqual(train.best(history[:1])["recall"], 0.99)
        collapsed = {"recall": 0.0, "false_wakes_per_hour": 0.0}
        self.assertEqual(train.best([collapsed, history[0]])["recall"], 0.99)

    def test_training_separates_two_classes_and_exports(self):
        import onnxruntime as ort

        rng = np.random.default_rng(3)

        def windows(n: int, centre: float) -> np.ndarray:
            return (rng.normal(size=(n, 16, 96)) * 0.3 + centre).astype(np.float32)

        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp)
            f = data / "features"
            f.mkdir()
            np.save(f / "positive_train.npy", windows(400, 1.0))
            np.save(f / "negative_train.npy", windows(400, -1.0))
            np.save(f / "background_train.npy", windows(2000, -1.0).astype(np.float16))
            np.save(f / "positive_test.npy", windows(100, 1.0))
            np.save(f / "negative_test.npy", windows(100, -1.0))
            np.save(f / "background_validation.npy", windows(1, -1.0).reshape(-1, 96).repeat(200, axis=0))
            out = data / "model" / "jarvis.onnx"
            report = train.run(data, out, steps=300, threads=1, seed=1)
            self.assertGreater(report["chosen"]["recall"], 0.9)
            self.assertEqual(report["chosen"]["false_wakes_per_hour"], 0.0)
            session = ort.InferenceSession(str(out), providers=["CPUExecutionProvider"])
            score = session.run(None, {"input": windows(5, 1.0)})[0]
            self.assertEqual(score.shape, (5, 1))
            self.assertTrue(((score >= 0) & (score <= 1)).all())

    def test_the_humans_takes_join_every_batch(self):
        rng = np.random.default_rng(5)
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp)
            for name, n in (("positive_train", 40), ("negative_train", 40), ("background_train", 200)):
                np.save(f / f"{name}.npy", rng.normal(size=(n, 16, 96)).astype(np.float32))
            np.save(f / "positive_test.npy", rng.normal(size=(4, 16, 96)).astype(np.float32))
            np.save(f / "background_validation.npy", rng.normal(size=(100, 96)).astype(np.float32))
            np.save(f / "personal_positive_train.npy", np.full((3, 16, 96), 7.0, np.float32))
            sets = train.Sets(f)
            x, y = sets.batch(rng)
            personal = (x == 7.0).all(dim=(1, 2))
            self.assertEqual(int(personal.sum()), train.PERSONAL_BATCH["personal_positive"])
            self.assertTrue(bool((y[personal] == 1).all()))
            self.assertNotIn("personal_negative", sets.batch_sizes)  # absent file: no draw

    def test_the_sweep_counts_recall_and_false_wakes_per_threshold(self):
        positive = np.array([0.4, 0.6, 0.85, 0.99])
        stream = np.zeros(1000)
        stream[[100, 300]] = 0.6  # two wakes at 0.5, none at 0.7
        stream[500] = 0.92
        rows = train.sweep(positive, np.array([0.6]), {"real": (stream, 2.0)})
        at = {r["threshold"]: r for r in rows}
        self.assertEqual(at[0.5]["recall"], 0.75)
        self.assertEqual(at[0.5]["false_wakes_per_hour_real"], 1.5)
        self.assertEqual(at[0.7]["false_wakes_per_hour_real"], 0.5)
        self.assertEqual(at[0.95]["false_wakes_per_hour_real"], 0.0)
        self.assertEqual(at[0.7]["close_words_accepted"], 0.0)
        self.assertEqual(train.threshold_for(rows, "real", 1.0)["threshold"], 0.7)
        self.assertEqual(train.threshold_for(rows, "real", 0.2)["threshold"], 0.95)
        self.assertIsNone(train.threshold_for(rows, "real", -1.0))

    def test_real_negatives_join_the_background_and_hold_out_their_streams(self):
        rng = np.random.default_rng(7)
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp)
            for name, n in (("positive_train", 40), ("negative_train", 40), ("background_train", 200)):
                np.save(f / f"{name}.npy", rng.normal(size=(n, 16, 96)).astype(np.float32))
            np.save(f / "positive_test.npy", rng.normal(size=(4, 16, 96)).astype(np.float32))
            np.save(f / "background_validation.npy", rng.normal(size=(100, 96)).astype(np.float32))
            shard = f / "negatives" / "mls-fr"
            shard.mkdir(parents=True)
            np.save(shard / "train-0000.train.npy", np.zeros((300, 16, 96), np.float16))
            np.save(shard / "train-0000.select.npy", np.zeros((450, 96), np.float32))
            np.save(shard / "train-0000.test.npy", np.zeros((900, 96), np.float32))
            sets = train.Sets(f)
            self.assertEqual(len(sets.train["background"]), 500)
            self.assertAlmostEqual(sets.validation_hours, 550 * 0.08 / 3600)
            self.assertAlmostEqual(sets.speech_test_hours, 900 * 0.08 / 3600)
            self.assertEqual(len(sets.speech_test), 900 - 15)

    def test_the_verifier_learns_the_humans_windows_and_exports(self):
        import onnxruntime as ort

        import verifier

        rng = np.random.default_rng(6)
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp)
            f = data / "features"
            f.mkdir()
            np.save(f / "personal_positive_train.npy", (rng.normal(size=(60, 16, 96)) + 1).astype(np.float32))
            np.save(f / "personal_negative_train.npy", (rng.normal(size=(60, 16, 96)) - 1).astype(np.float32))
            np.save(f / "background_train.npy", (rng.normal(size=(300, 16, 96)) - 1).astype(np.float16))
            out = data / "model" / "jarvis-verifier.onnx"
            report = verifier.train_verifier(data, out, steps=200)
            self.assertGreater(report["train_positive_accepted"], 0.95)
            self.assertLess(report["train_negative_accepted"], 0.05)
            session = ort.InferenceSession(str(out), providers=["CPUExecutionProvider"])
            score = session.run(None, {"input": (rng.normal(size=(4, 16, 96)) + 1).astype(np.float32)})[0]
            self.assertEqual(score.shape, (4, 1))
            self.assertTrue((score > 0.5).all())


if __name__ == "__main__":
    unittest.main()
