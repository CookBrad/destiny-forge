# Audio provenance

All files below are original in-house procedural synthesis. No recordings, downloaded samples, or generative AI audio models were used.

Generator: `/workspace/soundtrack/tools/generate_mining_sfx.py` (kept outside the repository), sha256 `ee1212fd311c6e268285ab4cda49c5de804525e021d38d2f907f398d3a7ea03c`.
Tools: Python 3.13.5, NumPy 2.5.5, SciPy 1.18.1, FFmpeg 7.1.6 (loudnorm measurement, libvorbis encoding at quality 6).

Shared parameters: 44100 Hz sample rate, stereo; seed = 7900 + catalogue index; material layer gain 1.8; crystal and gem shimmer gain 0.012; short synthetic room reverb (0.38 s impulse, reflections at 11 to 61 ms); mastering to -14 LUFS integrated with a -1.45 dBTP limiter ceiling, re-checked after encoding.

| File | Tool / method | Generator version (sha256) | Seed | Parameters | Measured LUFS | Measured dBTP | Date |
| --- | --- | --- | --- | --- | --- | --- | --- |
| assets/audio/sfx/mining/pick_hit_metal_01.ogg | Python, NumPy, SciPy procedural synthesis; pick impact, metal family: filtered noise transient, low frame-drum body, damped iron modal resonators, rough low formant layer | ee1212fd311c | 7903 | variant 1 | -14.01 | -1.29 | 2026-12-29 |
| assets/audio/sfx/mining/pick_hit_metal_02.ogg | Python, NumPy, SciPy procedural synthesis; pick impact, metal family: filtered noise transient, low frame-drum body, damped iron modal resonators, rough low formant layer | ee1212fd311c | 7904 | variant 2 | -14.04 | -1.42 | 2026-12-29 |
| assets/audio/sfx/mining/pick_hit_metal_03.ogg | Python, NumPy, SciPy procedural synthesis; pick impact, metal family: filtered noise transient, low frame-drum body, damped iron modal resonators, rough low formant layer | ee1212fd311c | 7905 | variant 3 | -14.01 | -1.20 | 2026-12-29 |
| assets/audio/sfx/mining/pick_clank_01.ogg | Python, NumPy, SciPy procedural synthesis; tool tier too low: filtered noise transient, low body, double iron modal ring | ee1212fd311c | 7912 | variant 1 | -13.98 | -1.46 | 2026-12-29 |
| assets/audio/sfx/mining/node_break_metal_01.ogg | Python, NumPy, SciPy procedural synthesis; node break, metal family: heavy frame-drum impact, iron modal resonators, granular debris, rough low formant layer | ee1212fd311c | 7914 | variant 1 | -14.04 | -1.03 | 2026-12-29 |
| assets/audio/sfx/mining/node_burst_01.ogg | Python, NumPy, SciPy procedural synthesis; crack-2 to burst: low frame-drum impact, filtered air burst, granular earth debris | ee1212fd311c | 7917 | variant 1 | -14.01 | -1.09 | 2026-12-29 |
| assets/audio/sfx/mining/ladder_climb_01.ogg | Python, NumPy, SciPy procedural synthesis; ladder step: low footfall, wooden modal step, synthesized timber creak | ee1212fd311c | 7919 | variant 1 | -14.05 | -1.26 | 2026-12-29 |
| assets/audio/sfx/mining/ladder_climb_02.ogg | Python, NumPy, SciPy procedural synthesis; ladder step: low footfall, wooden modal step, synthesized timber creak | ee1212fd311c | 7920 | variant 2 | -14.05 | -1.53 | 2026-12-29 |
| assets/audio/sfx/mining/ladder_climb_03.ogg | Python, NumPy, SciPy procedural synthesis; ladder step: low footfall, wooden modal step, synthesized timber creak | ee1212fd311c | 7921 | variant 3 | -13.95 | -1.40 | 2026-12-29 |
| assets/audio/sfx/mining/ladder_climb_04.ogg | Python, NumPy, SciPy procedural synthesis; ladder step: low footfall, wooden modal step, synthesized timber creak | ee1212fd311c | 7922 | variant 4 | -13.95 | -1.83 | 2026-12-29 |
