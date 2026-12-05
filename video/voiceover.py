#!/usr/bin/env python3
"""AI voice-over and matching subtitles for showcase.mp4.

The voice is Kokoro-82M through mlx-audio, run locally. Every line is
synthesised whole (natural intonation) and split into subtitle phrases at the
pauses found in the audio, so the words on screen are the words spoken, at the
moment they are spoken.

  python voiceover.py synth                    # voice track + showcase_subs.js + showcase.srt
  python voiceover.py mix VIDEO MUSIC OUT      # voice over music (ducked) onto VIDEO

Run with storage/tools/mlx-venv/bin/python. Render the video after `synth`:
showcase.html reads its subtitles from showcase_subs.js.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VENV_PY = ROOT / "storage/tools/mlx-venv/bin/python"
MODEL = "mlx-community/Kokoro-82M-bf16"
VOICE = "am_michael"
WORK = ROOT / "storage/video/vo"
VOICE_TRACK = WORK / "voice.wav"
SUBS_JS = Path(__file__).with_name("showcase_subs.js")
SRT = Path(__file__).with_name("showcase.srt")
FILM = 120.0

# (earliest start, end of slot, phrases) in film seconds. Each phrase is one
# subtitle; the line is spoken as one piece.
LINES = [
    (0.3, 3.9, ["Every decision rests on a document.", "Can you trust it?"]),
    (4.0, 10.4, ["In research: who paid for the study?", "Do the citations back the claims?", "Can results change later?"]),
    (10.6, 17.3, ["In industry, answers hide in thousands of PDF pages.", "And chatbots simply make the numbers up."]),
    (17.5, 20.3, ["One root cause: claims nobody can verify."]),
    (20.4, 24.4, ["This is Evidence Hub.", "Science, verified by algorithms."]),
    (24.6, 32.8, ["Verify the research. Fund the science.", "Preserve the evidence.", "One platform, two modules."]),
    (33.2, 42.0, ["Give it a paper.", "It checks each claim against the works it cites,", "and flags funding the paper doesn't declare."]),
    (42.3, 46.9, ["Every report gets a fingerprint on Bitcoin,", "free to verify."]),
    (47.2, 53.8, ["Upload a full paper,", "and every quote is matched against the text.", "Invented quotes are struck out."]),
    (54.1, 58.1, ["Backers then fund the next study, step by step."]),
    (58.3, 68.8, ["Our edge is not the model.", "It's how we verify.", "Same model, same twenty questions:",
                  "eleven right with plain RAG.", "Eighteen with our pipeline."]),
    (69.2, 77.8, ["We proved it on SFS:", "eight thousand pages of technical documents.",
                  "Ask anything, and get the exact row, with the page."]),
    (78.2, 87.9, ["Every answer runs through twelve stages,", "and you can watch each one.",
                  "Ranges come from the SFS tables, computed in code."]),
    (88.2, 92.8, ["If a claim isn't supported,", "the answer goes to a specialist."]),
    (93.0, 96.9, ["And if a product doesn't exist, it says so."]),
    (97.3, 107.5, ["For a single support desk,", "that's seconds instead of minutes,", "and hundreds of hours saved, every year."]),
    (108.2, 113.9, ["AI, pipelines and blockchain.", "On open models you can run yourself."]),
    (114.4, 119.6, ["Evidence Hub.", "Every claim points to its source.", "If it can't, we say so."]),
]


def duration(path: Path) -> float:
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "json", str(path)],
                         capture_output=True, text=True, check=True)
    return float(json.loads(out.stdout)["format"]["duration"])


def synth(index: int, text: str, speed: float) -> Path:
    prefix = f"line{index:02d}"
    for old in WORK.glob(f"{prefix}*.wav"):
        old.unlink()
    subprocess.run([str(VENV_PY), "-m", "mlx_audio.tts.generate", "--model", MODEL, "--voice", VOICE, "--lang_code", "a",
                    "--speed", f"{speed:.3f}", "--text", text, "--file_prefix", prefix, "--audio_format", "wav", "--join_audio"],
                   cwd=WORK, check=True, capture_output=True)
    return sorted(WORK.glob(f"{prefix}*.wav"))[-1]


def speech_span(path: Path) -> tuple[float, float, list[float]]:
    """First and last sound, and the middle of every inner pause (seconds)."""
    out = subprocess.run(["ffmpeg", "-i", str(path), "-af", "silencedetect=noise=-38dB:d=0.09", "-f", "null", "-"],
                         capture_output=True, text=True).stderr
    starts = [float(x) for x in re.findall(r"silence_start: ([\d.]+)", out)]
    ends = [float(x) for x in re.findall(r"silence_end: ([\d.]+)", out)]
    total = duration(path)
    first = ends[0] if starts and starts[0] < 0.02 and ends else 0.0
    last = total
    pauses = []
    for s in starts:
        e = next((x for x in ends if x > s), total)
        if e >= total - 0.02:
            last = s
        elif s > first:
            pauses.append((s + e) / 2)
    return first, last, pauses


def split_times(phrases: list[str], first: float, last: float, pauses: list[float]) -> list[tuple[float, float]]:
    """Phrase boundaries: the pause nearest to where the text says it should be."""
    chars = [len(p) for p in phrases]
    total = sum(chars)
    bounds, used, acc = [], set(), 0
    for c in chars[:-1]:
        acc += c
        guess = first + (last - first) * acc / total
        options = [p for p in pauses if p not in used and (not bounds or p > bounds[-1])]
        pick = min(options, key=lambda p: abs(p - guess)) if options else guess
        if options and abs(pick - guess) > 0.9:
            pick = guess  # no pause close enough: fall back to the text position
        used.add(pick)
        bounds.append(pick)
    edges = [first, *bounds, last]
    return [(edges[i], edges[i + 1]) for i in range(len(phrases))]


def srt_time(x: float) -> str:
    ms = int(round(x * 1000))
    return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02},{ms % 1000:03}"


def cmd_synth() -> None:
    WORK.mkdir(parents=True, exist_ok=True)
    placed, subs = [], []
    free_at = 0.0  # a line never starts before the previous one has ended
    for i, (start, end, phrases) in enumerate(LINES):
        text = " ".join(phrases)
        start = max(start, free_at + 0.2)
        slot = end - start
        speed = 1.0
        path = synth(i, text, speed)
        length = duration(path)
        if length > slot:
            speed = min(1.15, length / slot * 1.03)
            path = synth(i, text, speed)
            length = duration(path)
        first, last, pauses = speech_span(path)
        for phrase, (a, b) in zip(phrases, split_times(phrases, first, last, pauses)):
            subs.append([round(start + a - 0.08, 3), round(start + b + 0.12, 3), phrase])
        print(f"{start:6.1f}s  {length:4.1f}/{slot:4.1f}s  x{speed:.2f}  {len(pauses)} pauses  {text[:56]}")
        placed.append((start, path))
        free_at = start + length
    for a, b in zip(subs, subs[1:]):  # no two subtitles on screen at once
        a[1] = min(a[1], b[0] - 0.02)

    inputs, chains = [], []
    for i, (start, path) in enumerate(placed):
        inputs += ["-i", str(path)]
        ms = int(start * 1000)
        chains.append(f"[{i}:a]aresample=48000,aformat=channel_layouts=stereo,adelay={ms}|{ms}[v{i}]")
    chains.append("".join(f"[v{i}]" for i in range(len(placed))) +
                  f"amix=inputs={len(placed)}:normalize=0:duration=longest,apad=whole_dur={FILM},atrim=0:{FILM}[out]")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(chains),
                    "-map", "[out]", str(VOICE_TRACK)], check=True)

    SUBS_JS.write_text("// Generated by voiceover.py: subtitles = the spoken words, in film seconds.\n"
                       "window.FILM_SUBS = [\n" + "".join(f"  {json.dumps(x, ensure_ascii=False)},\n" for x in subs) + "];\n")
    SRT.write_text("\n".join(f"{n}\n{srt_time(a)} --> {srt_time(b)}\n{t}\n" for n, (a, b, t) in enumerate(subs, 1)))
    print("wrote", VOICE_TRACK, SUBS_JS.name, SRT.name, f"({len(subs)} subtitles)")


def cmd_mix(video: Path, music: Path, out: Path) -> None:
    chains = [
        "[0:a]highpass=f=70,equalizer=f=3200:t=q:w=1.2:g=2.5,acompressor=threshold=0.08:ratio=3:attack=5:release=120,"
        "aecho=0.8:0.5:35:0.07,volume=1.6,asplit=2[vo][key]",
        "[1:a]volume=0.85[mus]",
        "[mus][key]sidechaincompress=threshold=0.02:ratio=10:attack=15:release=450:makeup=1[duck]",
        "[duck][vo]amix=inputs=2:normalize=0:duration=first,loudnorm=I=-15:TP=-1.5:LRA=9[a]",
    ]
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(VOICE_TRACK), "-i", str(music), "-i", str(video),
                    "-filter_complex", ";".join(chains), "-map", "2:v", "-map", "[a]", "-c:v", "copy",
                    "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart", str(out)], check=True)
    print("wrote", out)


if __name__ == "__main__":
    if sys.argv[1:2] == ["synth"]:
        cmd_synth()
    elif sys.argv[1:2] == ["mix"] and len(sys.argv) == 5:
        cmd_mix(*map(Path, sys.argv[2:5]))
    else:
        sys.exit(__doc__)
