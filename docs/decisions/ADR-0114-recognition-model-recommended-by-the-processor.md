# ADR-0114: A first launch preselects the medium recognition model on a processor with AVX2

- Status: Accepted
- Date: 2026-12-20
- Ticket: JAR-424

## Context

[ADR-0100](ADR-0100-recognition-model-choice-and-second-pass.md) offers three recognition models, and the settings start on the light one (`RecognitionModel::Light`). The journey's microphone step offers the choice, but nothing said which to take, so a new user kept the model that makes the most errors: on FLEURS, the medium model (a second pass by Canary 180M Flash) makes about a third fewer errors than the light one in French and in English ([stt-models.md](../research/stt-models.md)), for 150 MB and about 0.3 to 0.5 s per request on two threads of a Ryzen 5 5500X3D. The second pass is not measured on the i5-3470 reference machine.

## Decision

1. **The journey recommends a model for the processor** (`onboarding::policy::recommended_recognition`, `MachineState::recommended_recognition`): the medium one on a processor that runs AVX2, the light one otherwise and when the processor was not read. The core reads AVX2 as the voice already does for its int8 kernels (`jarvis_voice::CpuFeatures`, [ADR-0042](ADR-0042-pocket-tts-voices.md)), into `Processor::avx2`. The i5-3470 has no AVX2, so it keeps the light model, whose delay is the one measured.
2. **Only a first launch preselects it**: `Onboarding::first_launch_recognition` gives it once the machine is read and `config.toml` holds no step of the journey, and `Onboarding::apply_machine` puts it in the settings through `Orchestrator::preselect_recognition`, as a `settings.update` would. It is recorded, and its download starts with the journey's other models. A journey already begun or ended keeps the model in the settings: it is the user's.
3. **The list says which one is recommended**, in the journey's microphone step and in « Écoute et mémoire » (`texts.recognition.recommended`, « Moyen (150 Mo à télécharger) · recommandé »).

## Consequences

- A new user on a recent processor hears Jarvis understand them better from the first request, for one more download of 150 MB during the journey.
- AVX2 stands for « a processor recent enough for the second pass »: it is a proxy, not a measure. The rule stays « proposed » in [numbers.md](../rules/numbers.md) until the second pass is measured on a small machine.

## Sources

- [ADR-0100](ADR-0100-recognition-model-choice-and-second-pass.md) and [stt-models.md](../research/stt-models.md): the error rates and the second pass's delay.
- [ADR-0042](ADR-0042-pocket-tts-voices.md): the processor's features the voice already reads.
