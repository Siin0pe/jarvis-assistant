"""Tests of the wake word data scripts: `python -m unittest` from `scripts/wakeword/`.

They need numpy and scipy (requirements.txt), not the models nor the network.
"""

from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

import numpy as np

from augment import Backgrounds, augment, place
from common import SAMPLE_RATE, DataError, check_room, download, read_wav, write_wav
from features import held_out
from generate import outliers, plan, shift_pitch, trim
from sources import WAKE_IN_TRANSCRIPT, chunks
from voices import NEAR, POSITIVES, Voice, roster


class RoomTests(unittest.TestCase):
    def test_refuses_a_write_that_leaves_under_3_gb_free(self):
        with self.assertRaisesRegex(DataError, "free on the disk"):
            check_room(600_000_000, free=3_500_000_000, used=0)

    def test_refuses_a_write_past_the_2_gb_budget(self):
        with self.assertRaisesRegex(DataError, "budget"):
            check_room(200_000_000, free=50_000_000_000, used=1_900_000_000)

    def test_accepts_a_write_within_both_limits(self):
        check_room(200_000_000, free=50_000_000_000, used=1_700_000_000)


class DownloadTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.src = self.dir / "src.bin"
        self.src.write_bytes(b"jarvis" * 1000)
        self.sha = hashlib.sha256(self.src.read_bytes()).hexdigest()
        self.size = self.src.stat().st_size

    def tearDown(self):
        self.tmp.cleanup()

    def test_keeps_a_file_whose_hash_matches(self):
        dest = download(self.src.as_uri(), self.dir / "data" / "out.bin", self.size, self.sha)
        self.assertEqual(dest.read_bytes(), self.src.read_bytes())

    def test_refuses_a_wrong_hash_and_leaves_no_file(self):
        dest = self.dir / "data" / "out.bin"
        with self.assertRaisesRegex(DataError, "SHA-256"):
            download(self.src.as_uri(), dest, self.size, "0" * 64)
        self.assertFalse(dest.exists())
        self.assertEqual(list(dest.parent.glob("*.part")), [])

    def test_refuses_more_bytes_than_announced(self):
        with self.assertRaisesRegex(DataError, "more than"):
            download(self.src.as_uri(), self.dir / "data" / "out.bin", self.size - 1, self.sha)


class SourceTests(unittest.TestCase):
    def test_a_transcript_saying_jarvis_is_not_a_negative(self):
        self.assertTrue(WAKE_IN_TRANSCRIPT.search("AND JARVIS SAID"))
        self.assertTrue(WAKE_IN_TRANSCRIPT.search("Jarvisse, viens"))
        self.assertFalse(WAKE_IN_TRANSCRIPT.search("le jardin de Gervais"))

    def test_chunks_cut_30_s_pieces_and_drop_a_tail_under_1_s(self):
        pieces = chunks(np.zeros(65 * SAMPLE_RATE + SAMPLE_RATE // 2, np.float32))
        self.assertEqual([len(p) // SAMPLE_RATE for p in pieces], [30, 30, 5])


def voices() -> list[Voice]:
    refs = [(f"r{i}", Path(f"r{i}.wav"), "CC0", i == 4) for i in range(5)]
    return roster(["coqui", "ljs", "supertonic", "pocket"], refs)


class PlanTests(unittest.TestCase):
    def test_more_clips_keep_the_first_ones(self):
        small = plan(voices(), "positive", 50, 2, "seed")
        large = plan(voices(), "positive", 80, 2, "seed")
        self.assertEqual(small, large[: len(small)])

    def test_every_positive_ends_with_the_wake_word(self):
        for lang, texts in POSITIVES.items():
            for text in texts:
                word = "Jarvis" if lang == "en" else "Jarvisse"
                self.assertTrue(text.rstrip(".?! ").endswith(word), text)

    def test_close_words_never_hold_the_wake_word(self):
        for texts in NEAR.values():
            for text in texts:
                self.assertNotIn("jarvis", text.lower().replace("charvis", "").replace("arvisse", ""), text)

    def test_a_voice_speaks_only_its_languages(self):
        langs = {v.name: v.langs for v in voices()}
        for clip in plan(voices(), "negative", 300, 1, "seed"):
            self.assertIn(clip.lang, langs[clip.voice])
            self.assertIn(clip.text, NEAR[clip.lang])

    def test_held_out_voices_go_to_test_only(self):
        held = {v.name for v in voices() if v.test}
        for clip in plan(voices(), "positive", 400, 1, "seed"):
            if clip.voice in held:
                self.assertEqual(clip.split, "test")
            elif clip.engine in ("supertonic", "pocket"):
                self.assertEqual(clip.split, "train")

    def test_pocket_says_the_wake_word_with_another_word(self):
        for clip in plan(voices(), "positive", 300, 1, "seed"):
            if clip.engine == "pocket":
                self.assertGreaterEqual(len(clip.text.split()), 2, clip.text)

    def test_clips_of_one_synthesis_differ_in_pitch(self):
        clips = plan(voices(), "positive", 20, 3, "seed")
        for n in range(20):
            group = [c for c in clips if c.synthesis == f"positive-{n:06d}"]
            self.assertEqual(len({c.pitch for c in group}), 3)


class OutlierTests(unittest.TestCase):
    def row(self, i: int, seconds: float, text: str = "Hey Jarvis.", speed: float = 1.0) -> dict:
        return {
            "id": f"c{i}",
            "engine": "pocket",
            "lang": "en",
            "text": text,
            "seconds": seconds,
            "speed": speed,
            "pitch": 1.0,
        }

    def test_a_clip_cut_short_is_dropped(self):
        rows = [self.row(i, 0.8) for i in range(9)] + [self.row(9, 0.45)]
        self.assertEqual(outliers(rows), {"c9"})

    def test_a_trailing_clip_is_dropped(self):
        rows = [self.row(i, 0.8) for i in range(9)] + [self.row(9, 2.2)]
        self.assertEqual(outliers(rows), {"c9"})

    def test_a_fast_clip_is_kept(self):
        rows = [self.row(i, 0.8) for i in range(9)] + [self.row(9, 0.64, speed=1.25)]
        self.assertEqual(outliers(rows), set())


class AudioTests(unittest.TestCase):
    def test_trim_keeps_50_ms_around_the_speech(self):
        x = np.zeros(SAMPLE_RATE * 2, np.float32)
        x[SAMPLE_RATE : SAMPLE_RATE + SAMPLE_RATE // 2] = 0.5
        self.assertAlmostEqual(len(trim(x)) / SAMPLE_RATE, 0.6, places=2)

    def test_a_higher_pitch_shortens_the_clip(self):
        x = np.random.default_rng(0).standard_normal(SAMPLE_RATE).astype(np.float32)
        self.assertAlmostEqual(len(shift_pitch(x, 1.25)) / SAMPLE_RATE, 0.8, places=2)
        self.assertEqual(len(shift_pitch(x, 1.0)), SAMPLE_RATE)

    def test_the_clip_ends_at_most_200_ms_before_the_window_end(self):
        rng = np.random.default_rng(1)
        for _ in range(50):
            w = place(np.ones(8000, np.float32), 32000, rng)
            last = np.nonzero(w)[0][-1]
            self.assertGreaterEqual(last, 32000 - 1 - int(0.2 * SAMPLE_RATE))
            self.assertEqual(int(w.sum()), 8000)

    def test_a_clip_longer_than_the_window_keeps_its_end(self):
        x = np.arange(40000, dtype=np.float32)
        w = place(x, 32000, np.random.default_rng(2))
        self.assertEqual(w[np.nonzero(w)[0][-1]], 39999)

    def test_augment_gives_a_window_in_range(self):
        rng = np.random.default_rng(3)
        clip = (0.5 * np.sin(np.arange(12000) / 10)).astype(np.float32)
        for _ in range(20):
            w = augment(clip, 32000, rng, Backgrounds([]))
            self.assertEqual(w.shape, (32000,))
            self.assertLessEqual(float(np.abs(w).max()), 1.0)

    def test_background_mixes_downloaded_audio(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "noise.wav"
            write_wav(path, (0.1 * np.random.default_rng(4).standard_normal(SAMPLE_RATE)).astype(np.float32))
            piece = Backgrounds([path]).piece(32000, np.random.default_rng(5))
            self.assertIsNotNone(piece)
            self.assertEqual(len(piece), 32000)
            self.assertAlmostEqual(float(np.std(read_wav(path))), 0.1, places=2)

    def test_one_background_file_in_ten_is_held_out(self):
        share = sum(held_out(Path(f"f{i}.wav")) for i in range(5000)) / 5000
        self.assertGreater(share, 0.07)
        self.assertLess(share, 0.13)


if __name__ == "__main__":
    unittest.main()
