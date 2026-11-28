# SONAR Test Fixtures — Provenance & Licensing

All audio assets in this directory are synthetic, non-copyrighted, minimal test files generated deterministically for automated decoder and playback verification in the SONAR test harness.

## Asset Catalog

1. `sample.wav`
   - **Format:** Linear PCM WAV (RIFF container)
   - **Parameters:** 44,100 Hz, 16-bit signed integer, 2 channels (Stereo)
   - **Duration:** 0.25 seconds (11,025 frames)
   - **Content:** Deterministic sinusoidal test tone (Left: 440 Hz sin, Right: 440 Hz cos)
   - **Generation:** `python tests/fixtures/generate_fixtures.py` (via `soundfile`/`libsndfile`)
   - **License:** Public Domain / CC0 / MIT

2. `sample.flac`
   - **Format:** Free Lossless Audio Codec (FLAC container and codec)
   - **Parameters:** 44,100 Hz, 16-bit, 2 channels (Stereo)
   - **Duration:** 0.25 seconds (11,025 frames)
   - **Content:** Deterministic sinusoidal test tone (Left: 440 Hz sin, Right: 440 Hz cos)
   - **Generation:** `python tests/fixtures/generate_fixtures.py` (via `soundfile`/`libsndfile`)
   - **License:** Public Domain / CC0 / MIT

3. `sample.mp3`
   - **Format:** MPEG-1 Audio Layer III (MP3)
   - **Parameters:** 44,100 Hz, 128 kbps, 2 channels (Stereo)
   - **Duration:** 0.25 seconds (11,025 frames)
   - **Content:** Deterministic sinusoidal test tone (Left: 440 Hz sin, Right: 440 Hz cos)
   - **Generation:** `python tests/fixtures/generate_fixtures.py` (via `soundfile`/`libsndfile`)
   - **License:** Public Domain / CC0 / MIT

4. `sample.ogg`
   - **Format:** Ogg container with Vorbis audio codec
   - **Parameters:** 44,100 Hz, 2 channels (Stereo)
   - **Duration:** 0.25 seconds (11,025 frames nominal)
   - **Content:** Deterministic sinusoidal test tone (Left: 440 Hz sin, Right: 440 Hz cos)
   - **Generation:** `python tests/fixtures/generate_fixtures.py` (via `soundfile`/`libsndfile`)
   - **License:** Public Domain / CC0 / MIT

## Generator Script

The fixtures can be deterministically reproduced at any time by executing:
```bash
python tests/fixtures/generate_fixtures.py
```
