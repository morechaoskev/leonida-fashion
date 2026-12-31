#!/usr/bin/env python3
"""Makes the sounds of the menu: three sets of short, dry taps. All of them are recordings of real things being
struck once: wood blocks, a marimba, a glockenspiel, a vibraphone, blocks of granite. They come from the Musical
Instrument Samples of the University of Iowa's Electronic Music Studios (Lawrence Fritts), which "may be downloaded
and used for any projects, without restrictions": https://theremin.music.uiowa.edu/MIS.html

    python3 make_sounds.py RECORDINGS [folder]     (needs ffmpeg, numpy and scipy)

RECORDINGS is a folder for the recordings; the ones that aren't there are downloaded. Writes ../src/sounds.pcm: for
each set and each sound where it starts and how long it is, both in bytes, then all of them one after another, 16
bits, stereo, 48000 samples a second. With a folder also `<set>/<name>.wav` to listen to.

What makes them quiet to live with: a step is always the same tap, never a note of a tune, a hair different each time
as it is when a finger does it; almost all of it is over after a few hundredths of a second; nothing echoes; only
putting something on rings, for a moment.
"""
import os
import struct
import subprocess
import sys
import urllib.parse
import urllib.request
import wave

import numpy as np
from scipy.signal import butter, sosfilt, sosfiltfilt

RATE = 48000
SITE = "https://theremin.music.uiowa.edu/sound files/MIS Pitches - 2014/Percussion/"
FILES = {
    "block small": "Hand Percussion/Woodblocks/5.5wb.ff.stereo.aif",
    "block": "Hand Percussion/Woodblocks/6.5wb.ff.stereo.aif",
    "block big": "Hand Percussion/Woodblocks/8.5wb.ff.stereo.aif",
    "granite": "Hand Percussion/Granite Blocks/graniteblock2.ff.stereo.aif",
    **{f"wood {n}": f"Marimba/Marimba.deadstroke.ff.{n}.stereo.aif" for n in ("C5", "D5", "E5", "G5", "A5", "C6")},
    **{f"marimba {n}": f"Marimba/Marimba.yarn.ff.{n}.stereo.aif" for n in ("C5", "G5", "D6")},
    **{f"bell {n}": f"Bells/bells.plastic.ff.{n}.stereo.aif" for n in ("G5", "D6", "A6", "C7")},
    **{f"vibes {n}": f"Vibraphone/Vibraphone.dampen.ff.{n}.stereo.aif" for n in ("G5", "D6")},
}
RECORDINGS = ""
KEPT = {}


def recording(name):
    """A recording from the moment of the stroke on."""
    if name not in KEPT:
        path = os.path.join(RECORDINGS, os.path.basename(FILES[name]))
        if not os.path.exists(path):
            urllib.request.urlretrieve(SITE.replace(" ", "%20") + urllib.parse.quote(FILES[name]), path)
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ar", str(RATE), "-ac", "2", "-f", "f32le", "-"],
                             capture_output=True, check=True).stdout
        x = np.frombuffer(raw, "<f4").astype(float).reshape(-1, 2)
        loud = np.abs(x).max(axis=1)
        start = int(np.argmax(loud > loud.max() * 0.04))
        KEPT[name] = x[max(0, start - 24):start + RATE]
    return KEPT[name]


def stroke(name, up=0.0, dark=4000.0, fall=20.0, at=0.0, level=0.0):
    """One stroke: `up` half tones higher than it was recorded, without what is above `dark` Hz, 20 dB quieter after
    `fall` thousandths of a second (or sooner, if it was so by itself), `at` thousandths later, `level` dB louder."""
    x = recording(name)
    step = 2 ** (up / 12)
    at_x = np.arange(0, len(x) - 2, step)
    # What would fold back is taken out before it goes up.
    if up > 0:
        x = sosfiltfilt(butter(6, 0.45 / step, fs=1.0, output="sos"), x, axis=0)
    x = np.stack([np.interp(at_x, np.arange(len(x)), x[:, i]) for i in (0, 1)], axis=1)
    x = sosfilt(butter(2, dark, fs=RATE, output="sos"), x, axis=0)
    x = sosfilt(butter(1, 140, "highpass", fs=RATE, output="sos"), x, axis=0)
    t = np.arange(len(x)) * 1000 / RATE
    long = min(len(x), int(fall * 2.6 * RATE / 1000))
    x, t = x[:long], t[:long]
    x = x / np.abs(x).max()
    shape = 10 ** (-t / fall)
    shape *= 0.5 - 0.5 * np.cos(np.pi * np.minimum(t / 0.7, 1))
    left = (t[-1] - t) / (fall * 0.6)
    shape *= 0.5 - 0.5 * np.cos(np.pi * np.minimum(left, 1))
    # In the middle, with only a little of the room between the two microphones left.
    middle = x.mean(axis=1, keepdims=True)
    x = (middle + 0.35 * (x - middle)) * shape[:, None] * 10 ** (level / 20)
    return np.vstack([np.zeros((int(at * RATE / 1000), 2)), x])


def together(*parts):
    out = np.zeros((max(len(p) for p in parts), 2))
    for p in parts:
        out[:len(p)] += p
    return out


# No two taps of a finger are the same: half tones up, dB louder.
TAPS = [(0.0, 0.0), (0.22, -0.9), (-0.18, -0.4), (0.10, -1.3), (-0.28, 0.2), (0.30, -0.6)]
# How loud each one is beside a step, in dB as the ear takes it.
LOUD = dict(tick=0, turn=-2, tab=0.5, enter=1.5, back=0, open=2, close=0.5, on=4, off=1.5, no=1.5)


def tap():
    """Like the keys and wheels of a phone: small, dry and wooden."""
    s = {f"tick{i}": stroke("block small", -5 + up, 3600, 15, level=level) for i, (up, level) in enumerate(TAPS)}
    s["turn"] = stroke("block small", -1.5, 4200, 11)
    s["tab"] = together(stroke("block", -3, 3200, 16), stroke("block small", -3, 3200, 11, at=36, level=-7))
    s["enter"] = together(stroke("block big", -1, 2800, 18), stroke("block small", -4, 3600, 16, at=40, level=-1))
    s["back"] = together(stroke("block small", -4, 3200, 14), stroke("block big", -2, 2400, 20, at=40, level=-2))
    s["open"] = together(stroke("wood C5", 0, 2400, 60), stroke("wood G5", 0, 2800, 85, at=62, level=-1))
    s["close"] = together(stroke("wood G5", 0, 2400, 45, level=-1), stroke("wood C5", 0, 2000, 65, at=58))
    s["on"] = together(stroke("block small", -5, 3200, 13, level=-5), stroke("bell G5", 0, 3300, 150, level=-2),
                       stroke("bell D6", 0, 3500, 210, at=74))
    s["off"] = together(stroke("vibes D6", 0, 3200, 75, level=-2), stroke("vibes G5", 0, 2600, 105, at=70))
    s["no"] = together(stroke("granite", -5, 1500, 30), stroke("granite", -5.4, 1400, 34, at=92))
    return s


def glass():
    """A fingernail on glass."""
    s = {f"tick{i}": together(stroke("bell C7", -3 + up, 5200, 18, level=level), stroke("granite", 2 + up, 1800, 12, level=level - 9))
         for i, (up, level) in enumerate(TAPS)}
    s["turn"] = stroke("bell C7", 0, 5600, 14)
    s["tab"] = together(stroke("bell C7", -5, 4800, 20), stroke("bell C7", -3, 4800, 16, at=44, level=-6))
    s["enter"] = together(stroke("bell A6", -7, 4200, 26, level=-1), stroke("bell C7", -5, 4800, 32, at=48))
    s["back"] = together(stroke("bell C7", -5, 4000, 22, level=-1), stroke("bell A6", -7, 3600, 32, at=48))
    s["open"] = together(stroke("vibes G5", 0, 3600, 130), stroke("bell D6", 0, 3600, 190, at=66, level=-3))
    s["close"] = together(stroke("bell D6", 0, 3200, 70, level=-3), stroke("vibes G5", 0, 3000, 115, at=62))
    s["on"] = together(stroke("bell D6", 0, 4600, 160, level=-2), stroke("bell A6", 0, 5000, 260, at=72))
    s["off"] = together(stroke("bell D6", 0, 3400, 80, level=-2), stroke("bell G5", 0, 3000, 120, at=70))
    s["no"] = together(stroke("granite", -3, 1800, 26), stroke("granite", -3.4, 1600, 30, at=90))
    return s


def wood():
    """Fingertips on a marimba, warm and low."""
    s = {f"tick{i}": stroke("wood G5", up, 3000, 30, level=level) for i, (up, level) in enumerate(TAPS)}
    s["turn"] = stroke("wood C6", 0, 3400, 22)
    s["tab"] = together(stroke("wood E5", 0, 2600, 30), stroke("wood G5", 0, 2800, 22, at=48, level=-6))
    s["enter"] = together(stroke("wood D5", 0, 2600, 34), stroke("wood A5", 0, 3000, 38, at=54))
    s["back"] = together(stroke("wood A5", 0, 2600, 28, level=-1), stroke("wood D5", 0, 2200, 42, at=54))
    s["open"] = together(stroke("marimba C5", 0, 2600, 120), stroke("marimba G5", 0, 3000, 150, at=70, level=-1))
    s["close"] = together(stroke("marimba G5", 0, 2400, 60, level=-1), stroke("marimba C5", 0, 2000, 95, at=64))
    s["on"] = together(stroke("marimba G5", 0, 3400, 130, level=-1), stroke("marimba D6", 0, 4000, 200, at=80),
                       stroke("bell D6", 0, 4200, 190, at=80, level=-11))
    s["off"] = together(stroke("marimba D6", 0, 2800, 65, level=-2), stroke("marimba G5", 0, 2400, 95, at=76))
    s["no"] = together(stroke("wood C5", -6, 1300, 42), stroke("wood C5", -6.4, 1200, 48, at=98))
    return s


SETS = {"tap": tap, "glass": glass, "wood": wood}
ORDER = [f"tick{i}" for i in range(6)] + ["turn", "tab", "enter", "back", "open", "close", "on", "off", "no"]


def loudness(x):
    """How loud the loudest four hundredths of a second are for the ear, in dB (ITU-R BS.1770, but for so short a time)."""
    y = sosfilt(butter(2, 38, "highpass", fs=RATE, output="sos"), x, axis=0)
    y = y + 0.58 * sosfilt(butter(1, 1700, "highpass", fs=RATE, output="sos"), y, axis=0)
    power = np.convolve((y ** 2).sum(axis=1), np.ones(int(0.04 * RATE)) / (0.04 * RATE))
    return 10 * np.log10(power.max())


# A step is this loud: just there, well under the game's own sounds.
STEP = -31.5


def finished(name, x, steps):
    kind = name.rstrip("0123456789")
    gain = STEP + LOUD[kind] - (steps if kind == "tick" else loudness(x))
    return x * 10 ** (gain / 20)


def main():
    global RECORDINGS
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    RECORDINGS = sys.argv[1]
    os.makedirs(RECORDINGS, exist_ok=True)
    table, data = [], b""
    start = len(SETS) * len(ORDER) * 8
    for title, make in SETS.items():
        sounds = make()
        steps = loudness(sounds["tick0"])
        for name in ORDER:
            x = finished(name, sounds[name], steps)
            pcm = (np.clip(x, -1, 1) * 32767).round().astype("<i2").tobytes()
            table.append(struct.pack("<II", start + len(data), len(pcm)))
            data += pcm
            print(f"{title:6} {name:6} {len(x) * 1000 / RATE:5.0f} ms, peak {np.abs(x).max() * 32767:6.0f}, {loudness(x):6.1f} dB")
            if len(sys.argv) > 2:
                folder = os.path.join(sys.argv[2], title)
                os.makedirs(folder, exist_ok=True)
                with wave.open(os.path.join(folder, name + ".wav"), "wb") as w:
                    w.setnchannels(2)
                    w.setsampwidth(2)
                    w.setframerate(RATE)
                    w.writeframes(pcm)
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "..", "src", "sounds.pcm"), "wb") as f:
        f.write(b"".join(table) + data)
    print(start + len(data), "bytes")


if __name__ == "__main__":
    main()
