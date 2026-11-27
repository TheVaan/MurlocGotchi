import os

import numpy as np
from scipy import signal
from scipy.io import wavfile

root = "/mnt/c/Users/Janva/Development/MurlocGotchi/input/audio/wav"


def load(name):
    rate, data = wavfile.read(os.path.join(root, name + ".wav"))
    x = data.astype(np.float64) / 32768.0
    return rate, x - x.mean()


def db(v):
    return 20 * np.log10(max(v, 1e-9))


for name in ["3-hauptansicht", "4-start"]:
    rate, x = load(name)
    # clicks: sudden broadband energy: the >4 kHz band with very short smoothing, local maxima
    sos = signal.butter(4, 4000, "highpass", fs=rate, output="sos")
    hp = signal.sosfilt(sos, x)
    env = np.convolve(np.abs(hp), np.ones(int(rate * 0.0003)) / int(rate * 0.0003), mode="same")
    floor = np.median(env)
    # tone band envelope to find the sounds
    sos2 = signal.butter(4, [400, 2500], "bandpass", fs=rate, output="sos")
    tone = np.convolve(np.abs(signal.hilbert(signal.sosfilt(sos2, x))), np.ones(int(rate * 0.004)) / int(rate * 0.004), mode="same")
    tone_on = tone > max(tone.max() * 0.08, 5 * np.median(tone))
    peaks, props = signal.find_peaks(env, height=floor * 40, distance=int(rate * 0.004))  # 32 dB above the floor
    print(f"\n=== {name}: floor {db(floor):.1f} dBFS, {len(peaks)} clicks (>32 dB over the floor)")
    print("   time s | level dBFS | inside a sound? | ms since the sound began | ms until it ends")
    # sound segments
    idx = np.flatnonzero(tone_on)
    segs = []
    if len(idx):
        s = p = idx[0]
        for i in idx[1:]:
            if i - p > rate * 0.02:
                segs.append((s, p))
                s = i
            p = i
        segs.append((s, p))
    segs = [(a, b) for a, b in segs if b - a > rate * 0.015]
    for pk, h in zip(peaks, props["peak_heights"]):
        t = pk / rate
        where = "-"
        for a, b in segs:
            if a - rate * 0.02 <= pk <= b + rate * 0.06:
                where = f"{(pk - a) * 1000 / rate:7.1f}           | {(b - pk) * 1000 / rate:7.1f}"
                break
        print(f"   {t:6.2f} | {db(h):7.1f}    | {'yes' if where != '-' else 'no '}            | {where}")
    print("   sounds:", ", ".join(f"{a/rate:.2f}-{b/rate:.2f}" for a, b in segs))
    # spacing of the clicks that are not inside a sound
