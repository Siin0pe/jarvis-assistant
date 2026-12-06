"""Tests of the real negatives (JAR-90): `python -m unittest` in this folder.

The corpora are not downloaded: a local HTTP server and small files stand in for them.
"""

from __future__ import annotations

import hashlib
import importlib.util
import io
import tempfile
import threading
import unittest
from collections import Counter
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import numpy as np

import negatives
from common import DataError, resumable_download

FMA = """Selections by Advent Chamber Orchestra is licensed under a Attribution-Share Alike 3.0 United States License.
music-fma-0001
music-fma-0002
==============================================================================
Classical Sampler by Kevin MacLeod is licensed under a Creative Commons Attribution License.
music-fma-0003
==============================================================================
Live At Blues Alley by U.S. Army Blues is licensed under a Public Domain Mark 1.0 License.
music-fma-0004
==============================================================================
Something by Someone is licensed under a Attribution-NoDerivs 3.0 Unported (CC BY-ND 3.0)
music-fma-0005
==============================================================================
music-fma-0006
"No license line"
"""
RFM = """CC BY 3.0
http://incompetech.com/music/royalty-free/index.html?genre=Blues
==============================================================================
music-rfm-0058
"Hustle" (by Kevin MacLeod)
music-rfm-0144
"""
FREE_SOUND = """All selected recordings were marked as in the Public Domain
on Free Sound (url: https://www.freesound.org/).
"""


class LicenseTests(unittest.TestCase):
    def test_only_public_domain_and_attribution_are_kept(self):
        allowed = negatives.musan_allowed({"fma": FMA, "rfm": RFM, "free-sound": FREE_SOUND})
        self.assertEqual(allowed & {f"music-fma-000{k}" for k in range(1, 7)}, {"music-fma-0003", "music-fma-0004"})
        self.assertTrue({"music-rfm-0058", "music-rfm-0144"} <= allowed)  # the header's license
        self.assertTrue(negatives.musan_kept("musan/noise/free-sound/noise-free-sound-0001.wav", allowed))
        self.assertFalse(negatives.musan_kept("musan/music/fma/music-fma-0005.wav", allowed))  # ND
        self.assertFalse(negatives.musan_kept("musan/music/fma/music-fma-0006.wav", allowed))  # no license
        self.assertFalse(negatives.musan_kept("musan/music/fma/music-fma-0099.wav", allowed))  # named nowhere
        self.assertFalse(negatives.musan_kept("musan/speech/librivox/speech-librivox-0000.wav", allowed))

    def test_the_most_restrictive_term_wins(self):
        self.assertEqual(negatives.license_class("Attribution-NonCommercial-ShareAlike"), "NC")
        self.assertEqual(negatives.license_class("CC BY-SA 4.0"), "BY-SA")
        self.assertEqual(negatives.license_class("Public Domain"), "PD")
        self.assertEqual(negatives.license_class("Royalty free"), "??")


class SplitTests(unittest.TestCase):
    def test_about_5_and_10_percent_of_speakers_are_held_out(self):
        counts = Counter(negatives.held_out_split(f"mls-fr/{k}") for k in range(5000))
        self.assertAlmostEqual(counts["select"] / 5000, 13 / 256, delta=0.01)
        self.assertAlmostEqual(counts["test"] / 5000, 26 / 256, delta=0.015)
        self.assertEqual(negatives.held_out_split("mls-fr/7"), negatives.held_out_split("mls-fr/7"))

    def test_training_windows_do_not_overlap(self):
        vectors = np.arange(50 * 96, dtype=np.float32).reshape(50, 96)
        w = negatives.windows(vectors)
        self.assertEqual(w.shape, (3, 16, 96))  # vectors 0-15, 16-31, 32-47
        self.assertEqual(w.dtype, np.float16)
        self.assertEqual(float(w[1, 0, 0]), float(np.float16(16 * 96)))
        self.assertEqual(len(negatives.windows(vectors[:10])), 0)


@unittest.skipUnless(importlib.util.find_spec("pyarrow"), "pyarrow is not installed")
class ParquetTests(unittest.TestCase):
    def test_an_utterance_saying_jarvis_is_left_out(self):
        import pyarrow as pa
        import pyarrow.parquet as pq

        corpus = negatives.CORPORA[0]
        rows = [("Bonjour à tous", "1"), ("Jarvis, allume la lumière", "2"), ("JARVISSE est un nom", "3")]
        table = pa.table(
            {
                "audio": [{"bytes": f"a{k}".encode(), "path": f"{k}.opus"} for k in range(3)],
                corpus.text: [t for t, _ in rows],
                corpus.speaker: [s for _, s in rows],
            }
        )
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "shard.parquet"
            pq.write_table(table, path)
            counts = {"left_out": 0}
            items = list(negatives.parquet_items(path, corpus, counts))
        self.assertEqual([data for _, data in items], [b"a0"])
        self.assertEqual(counts["left_out"], 2)


class RangeHandler(SimpleHTTPRequestHandler):
    """Serves files with HTTP ranges (`SimpleHTTPRequestHandler` ignores them), and counts requests."""

    requests: list[str | None] = []
    cut: int | None = None
    """Bytes sent before the connection closes, announcing the whole length: a server that stops early."""

    def log_message(self, *args):
        pass

    def do_GET(self):
        RangeHandler.requests.append(self.headers.get("Range"))
        data = Path(self.translate_path(self.path)).read_bytes()
        rng = self.headers.get("Range")
        start = int(rng.split("=")[1].rstrip("-")) if rng else 0
        self.send_response(206 if rng else 200)
        self.send_header("Content-Length", str(len(data) - start))
        self.end_headers()
        self.wfile.write(data[start : start + RangeHandler.cut] if RangeHandler.cut else data[start:])
        self.close_connection = True


class ResumeTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        (self.dir / "srv").mkdir()
        self.body = bytes(range(256)) * 400
        (self.dir / "srv" / "big.bin").write_bytes(self.body)
        RangeHandler.requests = []
        RangeHandler.cut = None
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), partial(RangeHandler, directory=str(self.dir / "srv")))
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_port}/big.bin"

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.tmp.cleanup()

    def test_a_cut_download_resumes_where_it_stopped(self):
        dest = self.dir / "data" / "big.bin"
        dest.parent.mkdir()
        dest.with_name("big.bin.part").write_bytes(self.body[:40_000])
        md5 = hashlib.md5(self.body).hexdigest()
        resumable_download(self.url, dest, len(self.body), md5, self.dir, "md5")
        self.assertEqual(dest.read_bytes(), self.body)
        self.assertEqual(RangeHandler.requests, ["bytes=40000-"])  # one request, for the rest only
        self.assertFalse(dest.with_name("big.bin.part").exists())

    def test_a_complete_part_is_only_checked(self):
        dest = self.dir / "data" / "big.bin"
        dest.parent.mkdir()
        dest.with_name("big.bin.part").write_bytes(self.body)  # stopped while it was hashed
        resumable_download(self.url, dest, len(self.body), hashlib.sha256(self.body).hexdigest(), self.dir)
        self.assertEqual(dest.read_bytes(), self.body)
        self.assertEqual(RangeHandler.requests, [])  # a range past the end would be a 416

    def test_a_connection_closed_early_keeps_the_part(self):
        RangeHandler.cut = 30_000
        dest = self.dir / "data" / "big.bin"
        with self.assertRaisesRegex(DataError, "run again to resume"):
            resumable_download(self.url, dest, len(self.body), hashlib.sha256(self.body).hexdigest(), self.dir)
        self.assertEqual(dest.with_name("big.bin.part").stat().st_size, 30_000)
        RangeHandler.cut = None
        resumable_download(self.url, dest, len(self.body), hashlib.sha256(self.body).hexdigest(), self.dir)
        self.assertEqual(dest.read_bytes(), self.body)
        self.assertEqual(RangeHandler.requests, [None, "bytes=30000-"])

    def test_a_wrong_digest_leaves_no_file(self):
        dest = self.dir / "data" / "big.bin"
        with self.assertRaisesRegex(DataError, "sha256"):
            resumable_download(self.url, dest, len(self.body), "0" * 64, self.dir)
        self.assertFalse(dest.exists())
        self.assertFalse(dest.with_name("big.bin.part").exists())


class FeaturesTests(unittest.TestCase):
    def test_a_long_file_is_cut_into_pieces_and_its_split_kept(self):
        import soundfile

        class Fake:
            def embeddings(self, audio):
                return np.ones((len(audio) // 1280, 96), np.float32)

        negatives._FEATS = Fake()
        buf = io.BytesIO()
        soundfile.write(buf, np.zeros(16000 * 90 + 100, np.float32), 16000, format="WAV")
        split, vectors, seconds = negatives._features(("test", buf.getvalue()))
        self.assertEqual(split, "test")
        self.assertAlmostEqual(seconds, 90.0, delta=0.01)
        self.assertEqual(len(vectors), 3 * 375)  # three pieces of 30 s; the last 100 samples are dropped


class RoundsTests(unittest.TestCase):
    def test_added_rounds_start_after_those_the_zip_holds(self):
        from features import rounds_done

        with tempfile.TemporaryDirectory() as tmp:
            features = Path(tmp)
            self.assertEqual(rounds_done(features), 1)
            (features / "timing.json").write_text('{"rounds": 3}', encoding="utf-8")
            self.assertEqual(rounds_done(features), 3)

    def test_added_rounds_never_repeat_the_first(self):
        from augment import Backgrounds
        from common import write_wav
        from features import clip_features

        class Fake:
            def embeddings(self, audio):
                return np.tile(audio[::2000][:16, None], (1, 96)).astype(np.float32)

        with tempfile.TemporaryDirectory() as tmp:
            clips = Path(tmp)
            write_wav(clips / "a.wav", np.random.default_rng(0).normal(scale=0.1, size=16000))
            rows = [{"id": "a", "file": "a.wav"}]
            first = clip_features(rows, clips, Fake(), Backgrounds([]), 1, 1)[0]
            again = clip_features(rows, clips, Fake(), Backgrounds([]), 1, 1)[0]
            added = clip_features(rows, clips, Fake(), Backgrounds([]), 2, 1, first_round=1)[0]
        np.testing.assert_array_equal(first, again)
        self.assertEqual(len(added), 2)
        self.assertFalse(any(np.array_equal(first[0], w) for w in added))


if __name__ == "__main__":
    unittest.main()
