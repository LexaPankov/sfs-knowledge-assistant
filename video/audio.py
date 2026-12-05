#!/usr/bin/env python3
"""Synthesises the soundtrack with ffmpeg only (no third-party music):
an evolving pad that follows the scenes, a soft pulse, hats, risers,
whooshes on every cut, UI ticks on interactions and impacts on the logo.
Usage: python3 audio.py ../storage/video/music.wav"""
import subprocess
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "../storage/video/music.wav"
DUR = 80.0
SR = 48000
BEAT = 60 / 96  # 96 BPM

CHORDS = {
    "Am": [110.0, 164.81, 220.0, 261.63, 329.63],
    "F": [87.31, 130.81, 174.61, 220.0, 261.63],
    "C": [130.81, 196.0, 261.63, 329.63, 392.0],
    "G": [98.0, 146.83, 196.0, 246.94, 293.66],
    "Fmaj7": [87.31, 174.61, 220.0, 261.63, 329.63],
}
# (chord, start, end) following the scenes of composition.html
PROGRESSION = [("Am", 0, 8), ("F", 8, 14), ("C", 14, 20), ("G", 20, 26), ("Am", 26, 32), ("F", 32, 38),
               ("C", 38, 44), ("G", 44, 50), ("Am", 50, 57), ("Fmaj7", 57, 63.6), ("G", 63.6, 69.6), ("C", 69.6, 80)]
CUTS = [8.0, 17.0, 27.0, 35.5, 42.0, 47.0, 57.0, 63.6, 69.6]
TICKS = [19.0, 19.6, 20.2, 20.8, 22.6, 23.0, 25.4, 29.2, 31.2, 36.7, 37.6, 40.0, 43.3, 44.0, 49.4, 51.4, 54.4,
         58.5, 58.9, 59.3, 59.7, 60.1, 64.2, 64.7, 65.2]
IMPACTS = [4.7, 69.8]

inputs, labels, filters = [], [], []


def add(expr, dur, delay, chain="", label=None):
    i = len(labels)
    inputs.extend(["-f", "lavfi", "-i", f"aevalsrc='{expr}':s={SR}:d={dur:.3f}:c=stereo"])
    lab = label or f"a{i}"
    ms = int(delay * 1000)
    f = f"[{i}:a]{chain + ',' if chain else ''}adelay={ms}|{ms}[{lab}]"
    filters.append(f)
    labels.append(lab)


# Pad: detuned sines with slow tremolo, crossfaded chord by chord.
for name, a, b in PROGRESSION:
    dur = b - a + 1.2
    terms = []
    for k, f in enumerate(CHORDS[name]):
        amp = 0.09 if k else 0.12
        terms.append(f"{amp}*sin(2*PI*{f}*t)+{amp*0.6}*sin(2*PI*{f*1.004}*t+{k})+{amp*0.15}*sin(4*PI*{f}*t)")
    expr = f"({'+'.join(terms)})*(0.85+0.15*sin(2*PI*0.18*t))"
    fin = 2.0 if a == 0 else 0.9
    fout = 3.5 if b == DUR else 1.2
    add(expr, dur, a, f"lowpass=f=2400,afade=t=in:d={fin},afade=t=out:st={dur - fout}:d={fout},volume=0.55")

# Pulse (soft kick) on every beat from the platform scene to the closing.
kick = f"if(between(t\\,0\\,61)\\,sin(2*PI*(48+70*exp(-28*mod(t\\,{BEAT})))*mod(t\\,{BEAT}))*exp(-7*mod(t\\,{BEAT}))\\,0)"
add(kick, 61, 8.0, "lowpass=f=160,volume=0.36")
# Hats on the off-beats during the feature walk-through.
hat = f"(random(0)*2-1)*exp(-55*mod(t+{BEAT/2}\\,{BEAT}))"
add(hat, 40, 17.0, "highpass=f=7000,afade=t=in:d=2,afade=t=out:st=38:d=2,lowpass=f=11000,volume=0.05")
# Risers before the diagram and before the closing.
for start, length in [(54.8, 2.2), (67.2, 2.4)]:
    add(f"(random(1)*2-1)*pow(t/{length}\\,2.2)", length, start, "bandpass=f=3000:w=2500,volume=0.22")
# Whooshes centred on every cut.
for c in CUTS:
    add("(random(2)*2-1)*pow(sin(PI*t/0.7)\\,2)", 0.7, c - 0.35, "lowpass=f=1800,highpass=f=200,volume=0.32")
# UI ticks.
for t in TICKS:
    add("sin(2*PI*1900*t)*exp(-60*t)+0.4*sin(2*PI*3800*t)*exp(-90*t)", 0.12, t, "volume=0.16")
# Impacts on the logo reveals.
for t in IMPACTS:
    add("sin(2*PI*(42+60*exp(-12*t))*t)*exp(-3.2*t)+0.25*(random(3)*2-1)*exp(-14*t)", 1.8, t, "lowpass=f=900,volume=0.9")

mix = "".join(f"[{l}]" for l in labels)
filters.append(
    f"{mix}amix=inputs={len(labels)}:normalize=0:duration=longest,"
    f"aecho=0.8:0.6:70|140:0.22|0.14,atrim=0:{DUR},afade=t=out:st={DUR-2.5}:d=2.5,"
    f"loudnorm=I=-17:TP=-1.5:LRA=11[out]"
)
cmd = ["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(filters), "-map", "[out]", "-ar", str(SR), OUT]
subprocess.run(cmd, check=True)
print("wrote", OUT, "with", len(labels), "layers")
