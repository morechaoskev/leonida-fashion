#!/usr/bin/env python3
"""Makes the sounds of the menu: short, soft and made from nothing but sines and filtered noise.

    python3 make_sounds.py [folder]     (needs numpy and scipy)

Writes ../src/sounds.pcm: for each sound where it starts and how long it is, both in bytes, then all of
them one after another, 16 bits, mono. With a folder also `<name>.wav` to listen to.
"""
import os
import struct
import sys
import wave

import numpy as np
from scipy.signal import butter, sosfilt

# The one in ../src/sounds.rs.
RATE = 24000


def time(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def tone(f, seconds, fall, rise=0.0015, bend=0.0, start=0.0):
    """A sine that dies away: `fall` seconds to a third; `bend` how much higher it starts."""
    t = time(seconds)
    phase = 2 * np.pi * np.cumsum(f * (1 + bend * np.exp(-t / 0.008))) / RATE
    out = np.sin(phase) * np.exp(-t / fall) * np.minimum(1, t / rise)
    return np.r_[np.zeros(int(start * RATE)), out]


def breath(low, high, seconds, fall, rise=0.001, seed=1):
    """Noise between two pitches, dying away."""
    t = time(seconds)
    noise = np.random.default_rng(seed).standard_normal(len(t))
    noise = sosfilt(butter(2, [low, high], "band", fs=RATE, output="sos"), noise)
    return noise / np.max(np.abs(noise)) * np.exp(-t / fall) * np.minimum(1, t / rise)


def mix(*parts):
    out = np.zeros(max(len(p) for p, _ in parts))
    for p, loud in parts:
        out[: len(p)] += p * loud
    # The last bit fades out so that nothing clicks.
    end = min(len(out), int(0.006 * RATE))
    out[-end:] *= np.linspace(1, 0, end) ** 2
    return out


def chime(notes, apart, fall, loud, glass=0.18):
    """Bell-like notes one after another."""
    parts = []
    for i, f in enumerate(notes):
        s = i * apart
        parts += [(tone(f, fall * 4, fall, 0.003, 0, s), loud), (tone(2 * f, fall * 2, fall * 0.45, 0.002, 0, s), loud * glass), (tone(3.01 * f, fall, fall * 0.18, 0.001, 0, s), loud * glass * 0.6)]
    return mix(*parts)


SOUNDS = {
    # One row further: the tick of a picker wheel, low and very short.
    "tick": mix((tone(1180, 0.030, 0.0042, 0.0004, 0.55), 0.30), (tone(320, 0.030, 0.0065, 0.0006, 0.4), 0.26), (breath(2600, 7000, 0.012, 0.0014, 0.0003), 0.07)),
    # One look further: the same, a little higher.
    "turn": mix((tone(1620, 0.032, 0.0045, 0.0004, 0.5), 0.26), (tone(430, 0.032, 0.0060, 0.0006, 0.4), 0.20), (breath(3200, 8000, 0.012, 0.0014, 0.0003, 2), 0.06)),
    # Another tab: a soft pop.
    "tab": mix((tone(523.25, 0.11, 0.024, 0.002, 0.35), 0.30), (tone(1046.5, 0.08, 0.013, 0.001, 0.2), 0.10), (breath(1500, 4500, 0.02, 0.003, 0.0005, 3), 0.04)),
    # Into a page, and back out of it.
    "enter": chime([659.25, 987.77], 0.040, 0.050, 0.22),
    "back": chime([783.99, 523.25], 0.040, 0.046, 0.20),
    # The menu comes and goes.
    "open": mix((chime([523.25, 783.99, 1174.66], 0.058, 0.13, 0.17), 1.0), (breath(700, 3800, 0.26, 0.09, 0.07, 4), 0.045)),
    "close": mix((chime([783.99, 523.25], 0.060, 0.085, 0.17), 1.0), (breath(500, 2400, 0.18, 0.05, 0.02, 5), 0.035)),
    # A piece is put on, and taken off.
    "on": mix((chime([880.0, 1318.51], 0.055, 0.10, 0.18), 1.0), (breath(900, 5200, 0.10, 0.030, 0.012, 6), 0.05)),
    "off": mix((chime([659.25, 440.0], 0.050, 0.070, 0.18), 1.0), (breath(600, 3000, 0.10, 0.030, 0.010, 7), 0.045)),
    # That didn't work: two soft knocks.
    "no": mix((tone(196, 0.09, 0.022, 0.002, 0.3), 0.34), (tone(392, 0.05, 0.010, 0.001, 0.2), 0.10), (tone(174.6, 0.12, 0.028, 0.002, 0.3, 0.095), 0.34), (tone(349.2, 0.05, 0.010, 0.001, 0.2, 0.095), 0.10)),
}

if __name__ == "__main__":
    table, everything = [], b""
    at = 8 * len(SOUNDS)
    for name, s in SOUNDS.items():
        pcm = (np.clip(s, -1, 1) * 32767).astype("<i2").tobytes()
        table.append((at + len(everything), len(pcm)))
        everything += pcm
        print(f"{name:6} {len(s) / RATE * 1000:5.0f} ms, loudest {np.max(np.abs(s)):.2f}")
        if len(sys.argv) > 1:
            with wave.open(f"{sys.argv[1]}/{name}.wav", "wb") as w:
                w.setnchannels(1), w.setsampwidth(2), w.setframerate(RATE), w.writeframes(pcm)
    everything = b"".join(struct.pack("<II", *t) for t in table) + everything
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../src/sounds.pcm"), "wb").write(everything)
    print(len(everything), "bytes")
