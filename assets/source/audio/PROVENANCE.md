## MIN-80: Upper Shafts music and ambience

Original in-house procedural synthesis. No recordings, downloaded samples, or generative AI audio models were used.

- Generator file (kept outside the repository): `/workspace/soundtrack/min-80/generate_min80.py`, sha256 `e18ba3e8c288ac3d1c84df18359698207cb1cc877de40ce9287d3c069f2d17a3`
- Generator file (kept outside the repository): `/workspace/soundtrack/min-80/synth_common.py`, sha256 `4b66f24b9cf95851b7a881914983485a3dca70f9bb868d5687d0a6f0a97194ad`
- Generator file (kept outside the repository): `/workspace/soundtrack/min-80/generate_main_theme.py`, sha256 `8315a59daa1db7be1fc3bebb0147b057206a3f1de7fe848437083e13a5c216ca`
- Generator file (kept outside the repository): `/workspace/soundtrack/min-80/master_title_audio.py`, sha256 `278c67cac09ec59bba24104b9aeb3fa74af0af5692c7dfc88bf5e3d296e8390b`

Tools: Python 3, NumPy, SciPy, FFmpeg. Output: OGG Vorbis, 44100 Hz, stereo, libvorbis quality 7. Seamless loops with wrapped reverb tails.

| File | Tool / method | Seed | Parameters | Measured LUFS | Measured dBTP | Date |
| --- | --- | --- | --- | --- | --- | --- |
| assets/audio/music/mine_upper.ogg | Python, NumPy, SciPy in-house procedural synthesis | 8001 | 128 s loop, 60 BPM, 32 bars, D minor; target -16 LUFS; reverb 6.5 s, decay 5.2 s; limiter ceiling -2.0 dB | -16.0 | -1.9 | 2026-12-29 |
| assets/audio/ambience/amb_upper_base.ogg | Python, NumPy, SciPy in-house procedural synthesis | 8002 | 48 s loop; target -24 LUFS; reverb 5.0 s, decay 3.8 s; limiter ceiling -2.0 dB | -24.0 | -9.9 | 2026-12-29 |
| assets/audio/ambience/amb_upper_deep.ogg | Python, NumPy, SciPy in-house procedural synthesis | 8003 | 57 s loop, detail seed 8004, cave air and distant drips; target -24 LUFS; reverb 6.0 s, decay 4.8 s; limiter ceiling -2.0 dB | -24.0 | -7.4 | 2026-12-29 |
