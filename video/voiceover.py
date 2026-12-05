#!/usr/bin/env python3
"""AI voice-over for showcase.mp4, made locally with Kokoro-82M (mlx-audio).

Each line is synthesised on its own, placed at its start time and sped up
slightly if it would overrun its slot. The music ducks under the voice.

  storage/tools/mlx-venv/bin/python video/voiceover.py \
      storage/video/showcase/showcase.mp4 storage/video/showcase_music.wav \
      storage/video/showcase/showcase_vo.mp4
"""
import json
import subprocess
import sys
from pathlib import Path

VENV_PY = Path(__file__).resolve().parents[1] / "storage/tools/mlx-venv/bin/python"
MODEL = "mlx-community/Kokoro-82M-bf16"
VOICE = "am_michael"
WORK = Path(__file__).resolve().parents[1] / "storage/video/vo"

# (start, end of slot, text) in film seconds
LINES = [
    (0.3, 3.9, "Every decision rests on a document. Can you trust it?"),
    (4.0, 10.4, "In research: who paid for the study? Do the citations back the claims? Can results change later?"),
    (10.6, 17.3, "In industry, answers hide in thousands of PDF pages. And chatbots simply make the numbers up."),
    (17.5, 20.3, "One root cause: claims nobody can verify."),
    (20.4, 24.4, "This is Evidence Hub. Science, verified by algorithms."),
    (24.6, 32.8, "Verify the research. Fund the science. Preserve the evidence. One platform, two modules."),
    (33.2, 42.0, "Give it a paper. It checks each claim against the works it cites, and flags funding the paper doesn't declare."),
    (42.3, 46.9, "Every report gets a fingerprint on Bitcoin, free to verify."),
    (47.2, 53.8, "Upload a full paper, and every quote is matched against the text. Invented quotes are struck out."),
    (54.1, 58.1, "Backers then fund the next study, step by step."),
    (58.3, 68.8, "Our edge is not the model. It's how we verify. Same model, same twenty questions: eleven right with plain RAG. Eighteen with our pipeline."),
    (69.2, 77.8, "We proved it on SFS: eight thousand pages of technical documents. Ask anything, and get the exact row, with the page."),
    (78.2, 87.9, "Every answer runs through twelve stages, and you can watch each one. Ranges come from the SFS tables, computed in code."),
    (88.2, 92.8, "If a claim isn't supported, the answer goes to a specialist."),
    (93.0, 96.9, "And if a product doesn't exist, it says so."),
    (97.3, 107.5, "For a single support desk, that's seconds instead of minutes, and hundreds of hours saved, every year."),
    (108.2, 113.9, "AI, pipelines and blockchain. On open models you can run yourself."),
    (114.4, 119.6, "Evidence Hub. Every claim points to its source. If it can't, we say so."),
]


def duration(path: Path) -> float:
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "json", str(path)],
                         capture_output=True, text=True, check=True)
    return float(json.loads(out.stdout)["format"]["duration"])


def synth(index: int, text: str, speed: float) -> Path:
    prefix = f"line{index:02d}"
    for old in WORK.glob(f"{prefix}_*.wav"):
        old.unlink()
    subprocess.run([str(VENV_PY), "-m", "mlx_audio.tts.generate", "--model", MODEL, "--voice", VOICE, "--lang_code", "a",
                    "--speed", f"{speed:.3f}", "--text", text, "--file_prefix", prefix, "--audio_format", "wav", "--join_audio"],
                   cwd=WORK, check=True, capture_output=True)
    files = sorted(WORK.glob(f"{prefix}*.wav"))
    return files[-1]


def main() -> None:
    video, music, out = map(Path, sys.argv[1:4])
    WORK.mkdir(parents=True, exist_ok=True)
    placed = []
    free_at = 0.0  # a line never starts before the previous one has ended
    for i, (start, end, text) in enumerate(LINES):
        start = max(start, free_at + 0.2)
        slot = end - start
        speed = 1.0
        path = synth(i, text, speed)
        length = duration(path)
        if length > slot:
            speed = min(1.15, length / slot * 1.03)
            path = synth(i, text, speed)
            length = duration(path)
        print(f"{start:6.1f}s  {length:4.1f}/{slot:4.1f}s  x{speed:.2f}  {text[:60]}")
        placed.append((start, path))
        free_at = start + length

    inputs, chains = [], []
    for i, (start, path) in enumerate(placed):
        inputs += ["-i", str(path)]
        ms = int(start * 1000)
        chains.append(f"[{i}:a]aresample=48000,aformat=channel_layouts=stereo,adelay={ms}|{ms}[v{i}]")
    n = len(placed)
    inputs += ["-i", str(music), "-i", str(video)]
    voice = "".join(f"[v{i}]" for i in range(n))
    chains += [
        f"{voice}amix=inputs={n}:normalize=0:duration=longest,highpass=f=70,"
        "equalizer=f=3200:t=q:w=1.2:g=2.5,acompressor=threshold=0.08:ratio=3:attack=5:release=120,"
        "aecho=0.8:0.5:35:0.07,apad=whole_dur=120,volume=1.6,asplit=2[vo][key]",
        f"[{n}:a]volume=0.85[mus]",
        "[mus][key]sidechaincompress=threshold=0.02:ratio=10:attack=15:release=450:makeup=1[duck]",
        "[duck][vo]amix=inputs=2:normalize=0:duration=first,loudnorm=I=-15:TP=-1.5:LRA=9[a]",
    ]
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(chains),
                    "-map", f"{n + 1}:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k",
                    "-shortest", "-movflags", "+faststart", str(out)], check=True)
    print("wrote", out)


if __name__ == "__main__":
    main()
