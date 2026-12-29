## AUD-04: Homestead music

Original in-house procedural synthesis. Scripts are kept outside the repository; the toolkit dependencies are frozen copies.

- Generator: `/workspace/soundtrack/homestead/generate_homestead.py`, SHA-256 3ae9242b2fd96726cd8ba6ac085eb7de06f2cc21f6149298c4cb1a29555d1f80
- Frozen dependency: `/workspace/soundtrack/homestead/toolkit/title/synth_common.py`, SHA-256 f4ff5c2b71a1d8077b7c6c90a6628822bb6fd36d4b487c0f7309af2fde85ffda
- Frozen dependency: `/workspace/soundtrack/homestead/toolkit/title/generate_main_theme.py`, SHA-256 413da4c61cb3e42b91ce1241a170f5fa6db875e4c010374c7b12102aa8c31956
- Frozen dependency: `/workspace/soundtrack/homestead/toolkit/title/master_title_audio.py`, SHA-256 278c67cac09ec59bba24104b9aeb3fa74af0af5692c7dfc88bf5e3d296e8390b
- Frozen dependency: `/workspace/soundtrack/homestead/toolkit/min-80/generate_min80.py`, SHA-256 e18ba3e8c288ac3d1c84df18359698207cb1cc877de40ce9287d3c069f2d17a3

| File | Tool / method | Seed | Parameters | Measured LUFS | Measured dBTP | Output SHA-256 | Date |
| --- | --- | --- | --- | --- | --- | --- | --- |
| assets/audio/music/homestead_spring_day.ogg | Python 3, NumPy, SciPy in-house procedural synthesis; FFmpeg libvorbis quality 7, 44100 Hz stereo | 2026122901 | F major, 72 BPM, 40 bars; target -16.0 LUFS; reverb 3.0 s, decay 2.2 s, damping 3000.0 Hz; circular tails | -16.0 | -2.1 | 333ce476ae30eedc5a889677f370bb3fe3617bba19657c4b19d584651127979c | 2026-12-29 |
| assets/audio/music/homestead_evening.ogg | Python 3, NumPy, SciPy in-house procedural synthesis; FFmpeg libvorbis quality 7, 44100 Hz stereo | 2026122902 | F major, 72 BPM, 24 bars; target -19.0 LUFS; reverb 3.4 s, decay 2.6 s, damping 2300.0 Hz; circular tails | -19.0 | -6.6 | f92fd58ab0214e30acb60225294cea2f6c8fc5b806b390153e0dfd6e778dafcf | 2026-12-29 |
