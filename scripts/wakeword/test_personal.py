"""Tests of the personal recordings' pipeline (JAR-90): `python -m unittest` in this folder.

Silero VAD and Parakeet are replaced by fakes: these tests check the cutting, the checks, the
split and the bookkeeping, not the models.
"""

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
import zipfile
from pathlib import Path

import numpy as np

import personal
import verifier
from common import SAMPLE_RATE, DataError, read_jsonl, read_wav, write_wav

SR = SAMPLE_RATE


def tone(seconds: float, level: float = 0.3) -> np.ndarray:
    t = np.arange(int(seconds * SR)) / SR
    return (level * np.sin(2 * np.pi * 220 * t)).astype(np.float32)


def silence(seconds: float) -> np.ndarray:
    return np.zeros(int(seconds * SR), np.float32)


class FakeVad:
    """Speech wherever the audio is louder than -40 dBFS, by 10 ms frames."""

    def __call__(self, audio: np.ndarray) -> list[tuple[float, float]]:
        frame = SR // 100
        loud = [np.abs(audio[i : i + frame]).max() > 0.01 for i in range(0, len(audio) - frame + 1, frame)]
        segments, start = [], None
        for k, on in enumerate([*loud, False]):
            if on and start is None:
                start = k
            if not on and start is not None:
                segments.append((start / 100, k / 100))
                start = None
        return segments


class FakeAsr:
    """« Jarvis » for any loud take, and a fixed text for a take listed in `texts` by its length."""

    def __init__(self, texts: dict[int, str] | None = None, default: str = "Jarvis."):
        self.texts = texts or {}
        self.default = default

    def __call__(self, audio: np.ndarray) -> personal.Heard:
        segments = FakeVad()(audio)
        if not segments:
            return personal.Heard("", [], [], [])
        text = self.texts.get(len(audio), self.default)
        start, end = segments[0][0], segments[-1][1]
        words = text.split()
        step = (end - start) / max(len(words), 1)
        tokens = [" " + w for w in words]
        return personal.Heard(text, tokens, [start + k * step for k in range(len(words))], [step] * len(words))


def kit(root: Path, *, blocks: int = 2, per_block: int = 4, ambient_s: float = 30.0) -> Path:
    """A folder laid out as the recording kit's `out/`, with tones for speech."""
    labels = []
    interval = 2.5
    for b in range(1, blocks + 1):
        audio, cues = [silence(1.5)], []
        for k in range(per_block):
            cues.append(1.5 + k * interval)
            audio += [silence(0.4), tone(0.5), silence(interval - 0.9)]
        name = f"bloc{b:02d}__120000.wav"
        write_wav(root / "moi" / "serie" / name, np.concatenate(audio))
        labels.append(
            {
                "audio": f"moi/serie/{name}",
                "section": "serie",
                "speaker": "moi",
                "text": "Jarvis",
                "note": f"condition {b}",
                "count": per_block,
                "cues_s": cues,
                "interval_s": interval,
            }
        )
    for section, n, label_text in (("wake", 4, "Jarvis"), ("call", 4, "Jarvis, quelle heure est-il ?")):
        for k in range(n):
            rel = f"moi/{section}/{section}-{k:02d}.wav"
            write_wav(root / rel, np.concatenate([silence(0.5), tone(0.6 + 0.1 * k), silence(0.5)]))
            labels.append(
                {
                    "audio": rel,
                    "id": f"{section}-{k:02d}",
                    "section": section,
                    "speaker": "moi",
                    "text": label_text,
                    "note": "",
                }
            )
    for section, n in (("near", 4), ("mention", 4)):
        for k in range(n):
            rel = f"moi/{section}/{section}-{k:02d}.wav"
            write_wav(root / rel, np.concatenate([silence(0.5), tone(2.0 + 0.1 * k), silence(0.5)]))
            labels.append(
                {
                    "audio": rel,
                    "id": f"{section}-{k:02d}",
                    "section": section,
                    "speaker": "moi",
                    "text": "Le service client a rappelé." if section == "near" else "Jarvis !",
                    "note": "",
                }
            )
    write_wav(root / "ambient" / "ambient-1.wav", (np.random.default_rng(0).normal(size=int(ambient_s * SR)) * 0.003))
    labels.append({"audio": "ambient/ambient-1.wav", "section": "ambient", "duration_s": ambient_s})
    (root / "labels.jsonl").write_text("".join(json.dumps(x) + "\n" for x in labels), encoding="utf-8")
    return root


def web_kit_zip(path: Path, speaker: str, *, per_block: int = 4) -> Path:
    """A zip laid out as `jarvis-kit.html` writes it: `<speaker>/serie/blocNN/bloc.wav`, per-cue clips,
    `pieges/`, `mesure/`, `ambiance/`, a `session` row, and a redone block (the last row wins)."""
    files: dict[str, np.ndarray] = {}
    labels: list[dict] = [{"type": "session", "session": "2026-12-06T20:00:00Z", "speaker": speaker}]
    for b in (1, 2):
        audio, cues = [silence(1.5)], []
        for k in range(per_block):
            cues.append(1.5 + k * 2.5)
            audio += [silence(0.4), tone(0.5), silence(1.6)]
        tag = f"bloc{b:02d}"
        base = f"{speaker}/serie/{tag}"
        files[f"{base}/bloc.wav"] = np.concatenate(audio)
        if b == 1:  # first try, redone: same audio path, wrong cues
            labels.append(
                {
                    "audio": f"{base}/bloc.wav",
                    "speaker": speaker,
                    "section": "serie",
                    "text": "Jarvis",
                    "note": "première prise",
                    "cues_s": [99.0],
                }
            )
        labels.append(
            {
                "audio": f"{base}/bloc.wav",
                "speaker": speaker,
                "section": "serie",
                "text": "Jarvis",
                "note": f"condition {b}",
                "cues_s": cues,
                "problems": [],
            }
        )
        for k, cue in enumerate(cues):
            clip = f"{base}/{tag}-{k + 1:02d}.wav"
            files[clip] = files[f"{base}/bloc.wav"][int((cue - 0.4) * SR) : int((cue + 2.0) * SR)]
            labels.append(
                {
                    "audio": clip,
                    "speaker": speaker,
                    "section": "serie-clip",
                    "text": "Jarvis",
                    "note": f"condition {b}",
                    "block": tag,
                    "cue": k + 1,
                }
            )
    traps = [
        "Le service client a rappelé.",
        "Jarvisse est un nom de famille rare.",
        "J'ai demandé à Jarvis de me rappeler la réunion.",
        "Jarvis !",
    ]
    for i, text in enumerate(traps, 1):
        rel = f"{speaker}/pieges/piege-{i:03d}.wav"
        files[rel] = np.concatenate([silence(0.5), tone(2.0 + 0.1 * i), silence(0.5)])
        labels.append({"audio": rel, "speaker": speaker, "section": "piege", "text": text, "note": ""})
    files[f"{speaker}/mesure/mesure-001.wav"] = tone(1.0)
    labels.append(
        {
            "audio": f"{speaker}/mesure/mesure-001.wav",
            "speaker": speaker,
            "section": "mesure",
            "text": "Quelle heure est-il ?",
            "note": "",
        }
    )
    files["ambiance/ambiance-01.wav"] = np.random.default_rng(1).normal(size=20 * SR).astype(np.float32) * 0.003
    labels.append({"audio": "ambiance/ambiance-01.wav", "speaker": speaker, "section": "ambient", "duration_s": 20.0})
    with tempfile.TemporaryDirectory() as tmp:
        for rel, audio in files.items():
            write_wav(Path(tmp) / rel, audio)
        path.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(path, "w") as z:
            for rel in files:
                z.write(Path(tmp) / rel, rel)
            z.writestr("labels.jsonl", "\n".join(json.dumps(x, ensure_ascii=False) for x in labels) + "\n")
    return path


class WebKitTests(unittest.TestCase):
    def test_two_web_kit_zips_become_one_set_of_takes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            zips = [
                web_kit_zip(tmp / "jarvis-enregistrements-moi-a.zip", "moi"),
                web_kit_zip(tmp / "jarvis-enregistrements-moi-b.zip", "moi"),
            ]  # two people left « moi »
            out = tmp / "personal"
            roots = [personal.unpack(z, out / "raw") for z in zips]
            self.assertEqual(len({r.resolve() for r in roots}), 2)
            rows = personal.prepare(roots, out, FakeVad(), FakeAsr())
            self.assertEqual(len({r["id"] for r in rows}), len(rows))  # unique ids across zips
            serie = [r for r in rows if r["section"] == "serie"]
            self.assertEqual(len(serie), 2 * 2 * 4)  # 2 zips × 2 blocks × 4 cues: the redo replaced the first try
            self.assertTrue(all(r["kept"] for r in serie))
            self.assertNotIn("première prise", {r["condition"] for r in serie})
            sections = {r["section"] for r in rows}
            self.assertEqual(sections, {"serie", "near", "mention", "ambient"})  # no serie-clip, mesure or session
            by_text = {r["text"]: r["section"] for r in rows if r["section"] in ("near", "mention")}
            self.assertEqual(by_text["Jarvisse est un nom de famille rare."], "near")
            self.assertEqual(by_text["J'ai demandé à Jarvis de me rappeler la réunion."], "mention")
            self.assertEqual(len([r for r in rows if r["section"] == "ambient"]), 2)
            for r in rows:
                if r["kept"] and r.get("split") == "eval":
                    self.assertTrue((out / r["eval_file"]).is_file())
            groups = {r["group"] for r in serie}
            self.assertEqual(len(groups), 4)  # each block of each zip splits on its own
            for g in groups:
                self.assertEqual(
                    sorted(r["split"] for r in serie if r["group"] == g), ["eval", "eval", "train", "train"]
                )


class CuttingTests(unittest.TestCase):
    def take(self, segments, cue=1.5, interval=2.5, level=0.3):
        return personal.serie_take(segments, cue, interval, np.full(10 * SR, level, np.float32))

    def test_a_lone_word_just_after_the_cue_is_kept(self):
        segments = [(0.1, 0.3), (1.9, 2.4), (4.4, 4.9)]
        self.assertEqual(self.take(segments), ((1.9, 2.4), ""))

    def test_speech_dated_just_before_the_cue_is_kept(self):
        self.assertEqual(self.take([(1.45, 2.2)]), ((1.45, 2.2), ""))

    def test_a_cue_without_speech_is_dropped(self):
        self.assertEqual(self.take([(0.1, 0.3)]), (None, "no speech after the cue"))
        self.assertEqual(self.take([(3.0, 3.5)]), (None, "no speech after the cue"))  # started too late

    def test_two_words_after_the_cue_are_dropped(self):
        self.assertEqual(self.take([(1.9, 2.2), (2.5, 2.9)])[0], None)

    def test_the_previous_calls_tail_next_to_it_drops_the_take(self):
        self.assertEqual(self.take([(0.8, 1.7), (1.8, 2.3)]), (None, "other speech next to it"))

    def test_speech_too_short_or_too_long_is_dropped(self):
        self.assertIsNone(self.take([(1.9, 2.1)])[0])
        self.assertIsNone(self.take([(1.6, 4.0)])[0])  # television through the interval

    def test_a_clipped_or_faint_take_is_dropped(self):
        self.assertEqual(self.take([(1.9, 2.4)], level=1.0), (None, "clipped"))
        self.assertIsNone(self.take([(1.9, 2.4)], level=0.005)[0])
        self.assertIsNotNone(self.take([(1.9, 2.4)], level=0.02)[0])  # a whisper

    def test_the_first_tower_runs_takes_are_kept_whatever_parakeet_hears(self):
        # 84 takes, 73 dropped because Parakeet heard « Ciao » or « Charlie »: the VAD alone decides now.
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "out", blocks=2)
            rows = personal.prepare([root], Path(tmp) / "personal", FakeVad(), FakeAsr(default="Ciao."))
            serie = [r for r in rows if r["section"] == "serie"]
            self.assertTrue(all(r["kept"] for r in serie), [r["reason"] for r in serie])
            self.assertTrue(all(r["heard"] == "Ciao." and not r["parakeet_jarvis"] for r in serie))

    def test_jarvis_end_follows_parakeets_tokens(self):
        heard = personal.Heard(
            "Jarvis, quelle heure",
            [" J", "ar", "vis", ",", " quelle"],
            [0.5, 0.6, 0.7, 0.9, 1.0],
            [0.1, 0.1, 0.15, 0.05, 0.2],
        )
        self.assertAlmostEqual(personal.jarvis_end(heard), 0.85)

    def test_no_jarvis_heard_has_no_end(self):
        self.assertIsNone(personal.jarvis_end(personal.Heard("Gervais", [" G", "ervais"], [0.1, 0.2], [0.1, 0.3])))

    def test_half_heard_spellings_count_and_close_words_do_not(self):
        for text in ("Jarvis", "Javis", "Charvis", "Djarvis", "Jervis"):
            self.assertIsNotNone(personal.JARVIS_LIKE.search(text), text)
        for text in ("Gervais", "service", "jardin", "J'arrive", "Harvest", "J'avais vu ça"):
            self.assertIsNone(personal.JARVIS_LIKE.search(text), text)

    def test_negative_crops_skip_the_end_of_a_mentioned_jarvis(self):
        crops = personal.negative_crops(6 * SR, jarvis_end=3.0)
        ends = [end / SR for _, end in crops]
        self.assertTrue(all(not (2.9 <= e <= 3.5) for e in ends))
        self.assertTrue(all(end - start == 2 * SR for start, end in crops))
        self.assertEqual(len(personal.negative_crops(SR, None)), 1)  # a short take is one crop
        # a short mention ending 0.2 s after « Jarvis » has no crop: it would sound like a call
        self.assertEqual(personal.negative_crops(SR, jarvis_end=0.8), [])
        self.assertEqual(personal.negative_crops(SR, jarvis_end=0.1), [(0, SR)])


class SplitTests(unittest.TestCase):
    def test_one_take_in_two_per_group(self):
        rows = [{"group": g, "order": k} for g in ("a", "b") for k in range(5)]
        personal.split(rows)
        for g in ("a", "b"):
            splits = [r["split"] for r in rows if r["group"] == g]
            self.assertEqual(splits, ["train", "eval", "train", "eval", "train"])


class PrepareTests(unittest.TestCase):
    def test_a_kit_folder_becomes_checked_split_takes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "out")
            out = Path(tmp) / "personal"
            rows = personal.prepare([root], out, FakeVad(), FakeAsr())
            serie = [r for r in rows if r["section"] == "serie"]
            self.assertEqual(len(serie), 8)
            self.assertTrue(all(r["kept"] for r in serie))
            self.assertEqual(sorted({r["split"] for r in serie}), ["eval", "train"])
            for r in rows:
                if r["kept"]:
                    self.assertTrue(r["split"] == "train" or (out / r["eval_file"]).is_file())
            near = [r for r in rows if r["section"] == "near"]
            self.assertTrue(
                all(not r["kept"] and "does not match" in r["reason"] for r in near)
            )  # the fake hears Jarvis
            self.assertTrue(all(r["kept"] for r in rows if r["section"] == "mention"))
            ambient = [r for r in rows if r["section"] == "ambient"]
            self.assertEqual([r["split"] for r in ambient], ["eval"])
            self.assertEqual(read_jsonl(out / "takes.jsonl"), rows)

    def test_a_take_parakeet_does_not_hear_as_jarvis_is_dropped(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "out", blocks=1)
            wake0 = len(np.concatenate([silence(0.5), tone(0.6), silence(0.5)]))
            rows = personal.prepare([root], Path(tmp) / "personal", FakeVad(), FakeAsr({wake0: "Charles."}))
            row = next(r for r in rows if r["id"] == "moi-wake-00")
            self.assertFalse(row["kept"])
            self.assertIn("no Jarvis", row["reason"])

    def test_a_close_word_said_as_prompted_is_kept(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "out", blocks=1)
            near0 = len(np.concatenate([silence(0.5), tone(2.0), silence(0.5)]))
            asr = FakeAsr({near0: "Le service client a rappelé."})
            rows = personal.prepare([root], Path(tmp) / "personal", FakeVad(), asr)
            self.assertTrue(next(r for r in rows if r["id"] == "moi-near-00")["kept"])

    def test_positive_training_clips_end_just_after_jarvis(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "out", blocks=1)
            out = Path(tmp) / "personal"
            rows = personal.prepare([root], out, FakeVad(), FakeAsr())
            for r in rows:
                if r["kept"] and r["label"] == "positive" and r["split"] == "train":
                    for f in r["train_files"]:
                        clip = read_wav(out / f)
                        self.assertLessEqual(len(clip), (personal.LEAD_SECONDS + personal.TAIL_SECONDS) * SR + 1)

    def test_a_zip_is_unpacked_and_found(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = kit(Path(tmp) / "src" / "out", blocks=1)
            z = Path(tmp) / "out.zip"
            with zipfile.ZipFile(z, "w") as f:
                for p in root.rglob("*"):
                    f.write(p, p.relative_to(root.parent))
            found = personal.unpack(z, Path(tmp) / "raw")
            self.assertTrue((found / "labels.jsonl").is_file())

    def test_two_zips_of_the_same_name_do_not_overwrite_each_other(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            a = web_kit_zip(tmp / "a" / "out.zip", "anna")
            b = web_kit_zip(tmp / "b" / "out.zip", "bruno")
            roots = [personal.unpack(z, tmp / "raw") for z in (a, b)]
            self.assertNotEqual(roots[0], roots[1])
            self.assertTrue((roots[0] / "anna").is_dir())
            self.assertTrue((roots[1] / "bruno").is_dir())

    def test_a_zip_entry_outside_its_folder_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            z = Path(tmp) / "bad.zip"
            with zipfile.ZipFile(z, "w") as f:
                f.writestr("../evil.txt", "x")
                f.writestr("out/labels.jsonl", "")
            with self.assertRaises(DataError):
                personal.unpack(z, Path(tmp) / "raw")


class ScoringTests(unittest.TestCase):
    def test_a_take_is_accepted_when_one_window_passes_both_stages(self):
        # As openWakeWord: where the main model passes 0.1, the verifier's score replaces it.
        main = np.array([0.05, 0.7, 0.05])
        self.assertTrue(verifier.accepted(main, None))
        self.assertFalse(verifier.accepted(main, np.array([0.9, 0.05, 0.9])))
        self.assertTrue(verifier.accepted(main, np.array([0.0, 0.5, 0.0])))

    def test_the_verifier_gates_false_wakes(self):
        main = np.zeros(100)
        main[[10, 50]] = 0.9
        second = np.zeros(100)
        second[50] = 0.9
        self.assertEqual(verifier.wakes(main, None), [10, 50])
        self.assertEqual(verifier.wakes(main, second), [50])

    @unittest.skipUnless(importlib.util.find_spec("torch"), "torch is not installed")
    def test_the_takes_sweep_counts_each_rooms_file_apart(self):
        a, b = np.zeros(50), np.zeros(50)
        a[-1] = b[0] = 0.8  # the end of one file and the start of the next: two wakes
        peaks = {"positive": [0.6, 0.97], "negative": [0.75]}
        rows = {r["threshold"]: r for r in verifier.take_sweep(peaks, [a, b], 0.5)}
        self.assertEqual(rows[0.5]["recall"], 1.0)
        self.assertEqual(rows[0.7]["recall"], 0.5)
        self.assertEqual(rows[0.7]["close_words_accepted"], 1.0)
        self.assertEqual(rows[0.7]["false_wakes_per_hour_room"], 4.0)
        self.assertEqual(rows[0.9]["false_wakes_per_hour_room"], 0.0)


if __name__ == "__main__":
    unittest.main()
