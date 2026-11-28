"""
Deterministic fixture generator for SONAR automated decoder test suite.
Generates minimal, standard-compliant WAV, FLAC, OGG/Vorbis, and MP3 test assets
containing a 440 Hz sinusoidal test tone (0.25 seconds, 44.1 kHz, 16-bit stereo).
"""

import os
import numpy as np
import soundfile as sf

def generate():
    fixtures_dir = os.path.dirname(os.path.abspath(__file__))
    sample_rate = 44100
    duration_s = 0.25
    n_samples = int(sample_rate * duration_s)
    freq = 440.0

    t = np.linspace(0, duration_s, n_samples, endpoint=False, dtype=np.float32)
    # Stereo: Left = 440 Hz sin, Right = 440 Hz cos
    left = 0.5 * np.sin(2.0 * np.pi * freq * t)
    right = 0.5 * np.cos(2.0 * np.pi * freq * t)
    audio = np.stack([left, right], axis=1)

    # 1. WAV
    wav_path = os.path.join(fixtures_dir, "sample.wav")
    sf.write(wav_path, audio, sample_rate, subtype="PCM_16", format="WAV")
    print(f"Generated {wav_path} ({os.path.getsize(wav_path)} bytes)")

    # 2. FLAC
    flac_path = os.path.join(fixtures_dir, "sample.flac")
    sf.write(flac_path, audio, sample_rate, subtype="PCM_16", format="FLAC")
    print(f"Generated {flac_path} ({os.path.getsize(flac_path)} bytes)")

    # 3. OGG Vorbis
    ogg_path = os.path.join(fixtures_dir, "sample.ogg")
    sf.write(ogg_path, audio, sample_rate, format="OGG", subtype="VORBIS")
    print(f"Generated {ogg_path} ({os.path.getsize(ogg_path)} bytes)")

    # 4. MP3
    mp3_path = os.path.join(fixtures_dir, "sample.mp3")
    sf.write(mp3_path, audio, sample_rate, format="MP3")
    print(f"Generated {mp3_path} ({os.path.getsize(mp3_path)} bytes)")

if __name__ == "__main__":
    generate()
