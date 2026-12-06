"""Synthetic voices that say « Jarvis » and the words close to it (JAR-89).

Every engine runs through sherpa-onnx 2.0.3, which has no GPL phonemizer:

- Coqui VITS CSS10 (French, one reader), weights BSD-3-Clause, corpus Apache-2.0;
- VITS LJSpeech (English, one reader), LJSpeech public domain; the weights'
  source repository states no license (ADR-0032): flagged in the manifest;
- Supertonic 3 (10 built-in voices, French and English), weights OpenRAIL-M;
- Pocket TTS (English only), weights CC-BY-4.0, cloning the voice of a
  reference recording: three CC0 / CC BY 4.0 references of the TTS bench (its
  fourth, `fr-cml-10087`, is left out: its enhancement's license is not stated),
  plus speakers of the downloaded speech (CC BY 4.0), whose French speakers
  give an English « Jarvis » with a French accent.

`espeak-ng` (GPL-3.0) is an optional external generator: called as a program
when it is installed and asked for (`--engines espeak`), never a dependency.

French engines read « Jarvisse »: written « Jarvis », the French voices say
« J'arrive » or « Jarvi » (Parakeet transcripts, 2026-12-06).
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from common import MODELS, SAMPLE_RATE, DataError, decode, read_wav, to_mono_16k

POSITIVES = {
    "en": ["Jarvis.", "Jarvis?", "Jarvis!", "Hey Jarvis.", "Hey, Jarvis!", "Okay Jarvis.", "OK, Jarvis?"],
    "fr": [
        "Jarvisse.",
        "Jarvisse ?",
        "Jarvisse !",
        "Dis Jarvisse.",
        "Dis, Jarvisse ?",
        "Hé Jarvisse !",
        "OK Jarvisse.",
        "Hey Jarvisse ?",
    ],
}
"""Every positive ends with the wake word, as openWakeWord places it at the end of its window."""

NEAR = {
    "en": [
        "Travis.",
        "Harvest.",
        "Davis.",
        "Mavis.",
        "Elvis.",
        "Marvin.",
        "Harvey.",
        "Garvey.",
        "Jarrett.",
        "Service.",
        "Nervous.",
        "Jars.",
        "Java.",
        "Jasper.",
        "Jealous.",
        "Carvings.",
        "Starving.",
        "Hey Travis.",
        "Okay Harvey.",
        "Hey Davis!",
        "Hey Marvin?",
        "Okay, service.",
        "Hey, nervous?",
        "Charvis.",
        "Jar Visa.",
        "Jarvik.",
    ],
    "fr": [
        "Gervais.",
        "Service.",
        "Jardin.",
        "J'arrive.",
        "Jarnac.",
        "Javel.",
        "Jasmine.",
        "Clovis.",
        "Narcisse.",
        "Elvis.",
        "Garance.",
        "Jacques.",
        "Jarret.",
        "Larvaire.",
        "Gravis.",
        "Avis.",
        "J'avais dit.",
        "Dis Gervais.",
        "Hé Clovis !",
        "OK Narcisse.",
        "Dis, service ?",
        "Hé, jardin !",
        "Jars vides.",
        "Charvisse.",
        "Arvisse.",
    ],
}
"""Words and phrases that sound like the wake word: adversarial negatives (openWakeWord's
`custom_negative_phrases`; its own generator, `generate_adversarial_texts`, reads English only)."""


@dataclass(frozen=True)
class Voice:
    """One speaker of one engine."""

    engine: str
    name: str
    langs: tuple[str, ...]
    sid: int = 0
    reference: Path | None = None  # Pocket TTS: the recording it clones
    license: str = ""
    test: bool = False  # held out: never heard in training
    test_fraction: float = 0.0  # a single-speaker voice sends this share of its clips to test instead
    min_words: int = 1  # Pocket TTS says a lone « Jarvis » in 0.4 s, heard « Narvis »: 2 words at least


class Engines:
    """Loads each engine once, on first use, with `threads` inference threads on `provider` (cpu or cuda)."""

    def __init__(self, threads: int, models: Path = MODELS, provider: str = "cpu"):
        self.threads = threads
        self.models = models
        self.provider = provider
        self.loaded: dict[str, object] = {}
        self.references: dict[Path, list[float]] = {}  # Pocket TTS references, read once

    def _model(self, engine: str):
        import sherpa_onnx as so

        if engine in self.loaded:
            return self.loaded[engine]
        m = so.OfflineTtsModelConfig(num_threads=self.threads, provider=self.provider)
        if engine == "coqui":
            d = self._dir("vits-coqui-fr-css10")
            m.vits = so.OfflineTtsVitsModelConfig(model=str(d / "model.onnx"), tokens=str(d / "tokens.txt"))
        elif engine == "ljs":
            d = self._dir("vits-ljs")
            m.vits = so.OfflineTtsVitsModelConfig(
                model=str(d / "vits-ljs.onnx"), tokens=str(d / "tokens.txt"), lexicon=str(d / "lexicon.txt")
            )
        elif engine == "supertonic":
            d = self._dir("sherpa-onnx-supertonic-3-tts-int8-2026-05-11")
            m.supertonic = so.OfflineTtsSupertonicModelConfig(
                duration_predictor=str(d / "duration_predictor.int8.onnx"),
                text_encoder=str(d / "text_encoder.int8.onnx"),
                vector_estimator=str(d / "vector_estimator.int8.onnx"),
                vocoder=str(d / "vocoder.int8.onnx"),
                tts_json=str(d / "tts.json"),
                unicode_indexer=str(d / "unicode_indexer.bin"),
                voice_style=str(d / "voice.bin"),
            )
        elif engine == "pocket":
            d = self._dir("pocket-tts-int8")
            m.pocket = so.OfflineTtsPocketModelConfig(
                lm_flow=str(d / "lm_flow.int8.onnx"),
                lm_main=str(d / "lm_main.int8.onnx"),
                encoder=str(d / "encoder.onnx"),
                decoder=str(d / "decoder.int8.onnx"),
                text_conditioner=str(d / "text_conditioner.onnx"),
                vocab_json=str(d / "vocab.json"),
                token_scores_json=str(d / "token_scores.json"),
                voice_embedding_cache_capacity=64,
            )
        else:
            raise DataError(f"unknown engine {engine}")
        tts = so.OfflineTts(so.OfflineTtsConfig(model=m))
        self.loaded[engine] = tts
        return tts

    def _dir(self, name: str) -> Path:
        d = self.models / name
        if not d.is_dir():
            raise DataError(
                f"voice model {d} is missing: install it with `jarvis-models` (models.lock) or drop its engine"
            )
        return d

    def say(self, voice: Voice, text: str, lang: str, speed: float) -> np.ndarray:
        """Speech at 16 kHz mono float32; `speed` > 1 speaks faster."""
        if voice.engine == "espeak":
            return espeak(voice, text, speed)
        import sherpa_onnx as so

        tts = self._model(voice.engine)
        g = so.GenerationConfig()
        g.speed = speed
        if voice.engine == "supertonic":
            g.sid, g.num_steps, g.extra = voice.sid, 5, {"lang": lang}
        elif voice.engine == "pocket":
            if voice.reference is None:
                raise DataError(f"{voice.name}: no reference recording")
            if voice.reference not in self.references:
                self.references[voice.reference] = read_wav(voice.reference).tolist()
            g.reference_audio = self.references[voice.reference]
            g.reference_sample_rate = SAMPLE_RATE
            g.num_steps = 5
            g.extra = {"max_reference_audio_len": "10"}
        else:
            g.sid = voice.sid
        audio = tts.generate(text, g)
        if len(audio.samples) == 0:
            raise DataError(f"{voice.name} gave no audio for {text!r}")
        return to_mono_16k(np.asarray(audio.samples, dtype=np.float32), audio.sample_rate)


ESPEAK_VARIANTS = ("", "+m1", "+m3", "+m5", "+f1", "+f3", "+f5", "+klatt", "+croak", "+whisper")


def espeak(voice: Voice, text: str, speed: float) -> np.ndarray:
    """Runs the `espeak-ng` program (GPL-3.0, external) and reads its WAV output."""
    program = shutil.which("espeak-ng")
    if program is None:
        raise DataError("espeak-ng is not installed: it is optional, drop the espeak engine")
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "out.wav"
        words_per_minute = str(int(165 * speed))
        subprocess.run(
            [program, "-v", voice.name.split(":", 1)[1], "-s", words_per_minute, "-w", str(out), text],
            check=True,
            capture_output=True,
            timeout=30,
        )
        return decode(out.read_bytes())


def roster(engines: list[str], references: list[tuple[str, Path, str, bool]]) -> list[Voice]:
    """The voices of the engines asked for. `references`: (name, wav, license, held out) for Pocket TTS."""
    voices: list[Voice] = []
    for engine in engines:
        if engine == "coqui":
            voices.append(
                Voice(
                    "coqui",
                    "coqui-css10-fr",
                    ("fr",),
                    license="BSD-3-Clause weights, Apache-2.0 corpus",
                    test_fraction=0.1,
                )
            )
        elif engine == "ljs":
            voices.append(
                Voice(
                    "ljs",
                    "vits-ljs",
                    ("en",),
                    license="LJSpeech public domain; weights: no stated license",
                    test_fraction=0.1,
                )
            )
        elif engine == "supertonic":
            # Built-in voices M1-M5 (0-4) and F1-F5 (5-9); M5 and F5 held out.
            voices += [
                Voice(
                    "supertonic", f"supertonic-{sid}", ("en", "fr"), sid=sid, license="OpenRAIL-M", test=sid in (4, 9)
                )
                for sid in range(10)
            ]
        elif engine == "pocket":
            voices += [
                Voice(
                    "pocket",
                    f"pocket-{name}",
                    ("en",),
                    reference=path,
                    license=f"CC-BY-4.0 weights; reference {lic}",
                    test=held,
                    min_words=2,
                )
                for name, path, lic, held in references
            ]
        elif engine == "espeak":
            for lang, base in (("en", "en-us"), ("en", "en-gb"), ("fr", "fr")):
                voices += [
                    Voice(
                        "espeak",
                        f"espeak:{base}{v}",
                        (lang,),
                        license="GPL-3.0 program (external, optional)",
                        test=v in ("+m5", "+f5"),
                    )
                    for v in ESPEAK_VARIANTS
                ]
        else:
            raise DataError(f"unknown engine {engine}")
    return voices


ENGINE_WEIGHT = {"coqui": 2.0, "ljs": 1.0, "supertonic": 3.0, "pocket": 4.0, "espeak": 1.0}
"""Share of the clips per engine: more for the engines with more speakers."""
