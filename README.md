# Long-Delay.WBSps.ca

The **M423 Long Delay** of the Ward-Beck XTM (EFFECTS → LONG DELAY, beside the REVERB bucket's DLY-1K): up to four taps
of 0 … 60 s on any flow, read between the samples, with the distance at a temperature and DUMP for a call-in show. A
bucket of ten. New in 2026|59 (DSP audit of 2026-12-13, [issue #128](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/128);
was DLY-60), numbered in the M42x range.

Purpose on a job: stadium delay towers set in metres or feet, the fractional alignment of two microphones, a programme
delay up to 60 s with DUMP.

## How to use

In the XTM, open EFFECTS → LONG DELAY. Push the screw below a module, pick a source at RECEIVER, and turn TIME. The
delayed sound is the flow `<source>.Delayed`: pick it in the router.

- **A delay tower:** set TEMP to the air temperature, then turn TIME until the line reads the distance in metres or feet.
- **A call-in show:** set TIME to 7 … 10 s. DUMP drops what was said; REBUILD stays lit until the delay is back.
- **More echoes:** go to TAP 2, 3 or 4 and turn its LEVEL up from OFF.

## Controls

| Control | |
|---|---|
| ◄ TAP n ► | the tap the keys work on, 1 … 4 (OFF when its level is) |
| screens | its time in ms, and in samples (red dot matrix) |
| distance line | the time as metres · feet at TEMP |
| −1 +1 −.01 +.01 | fine keys, ms (0.01 ms is about half a sample at 48 kHz) |
| TIME | 0.1 ms … 60 s, log |
| LEVEL | the tap's level, OFF … +6 dB (tap 1 0 dB, the others OFF to start) |
| TEMP | −20 … 50 °C: the speed of sound, 343 m/s at 20 °C (the venues') |
| DUMP | drops the delay at once (the shortest tap to 0); REBUILD lights while it grows back |
| IN | in / out (out: straight through; the ring keeps filling) |

**Fractional.** Every tap is read by a 3rd-order Lagrange interpolator over four samples: exact on whole samples, a
0.5-sample delay is the analytic one (weights 5/16, 15/16, −5/16, 1/16; phase delay 0.5 sample at 1 kHz).

**DUMP.** All taps drop by the shortest tap's delay within the block: what was held back is never aired. Then the delay
rebuilds with the read 2 % slower than the write (0.02 s more delay each second; a 10 s programme delay is back in
about 8 min), the REBUILD lamp lit till then. A change of TIME outside a rebuild jumps, as the DLY-1K's.

The ring is in memory and only as long as the longest tap (11 MB a channel for a minute at 48 kHz); the CLD keeps the
hours on disk. Output flow `<source>.Delayed`.

## Reuse it

- **As a crate:** `wbs-m423` needs only `serde_json`, no Tap and no sound card: `LongDelay::new`, `set`, `process`,
  `settings`, `meters`. `rust/examples/use_it.rs` delays one click by half a second and about half a sample.
- **As an insert:** Ward-Beck-Plugin-Core carries it as `M423`, for the Tap and for a web page (WebAssembly).
- **As a face:** `m423(id)` in `web/M423.ts` is the panel as data; `LongDelayView` in `web/index.ts` draws ten.
- It has no VST3 or CLAP plugin yet.

## Files

| Path | |
|---|---|
| [rust/src/lib.rs](rust/src/lib.rs) | `wbs-m423`: the Lagrange weights, the DSP (`LongDelay`) and its known-answer tests |
| [rust/examples/use_it.rs](rust/examples/use_it.rs) | a small program that uses the DSP |
| [module.json](module.json) | the card of the module: its board, its guide and the checks read it |
| [web/M423.ts](web/M423.ts) | the face, as data for the XTM's `src/modules/insert-rack.ts` |
| [web/index.ts](web/index.ts) | the bucket of ten (`LONG_DELAY_FACES`, `LongDelayView`) |
| [web/long-delay.css](web/long-delay.css) | the tap picker, fine keys, distance line |

[Ward-Beck-Plugin-Core](https://github.com/WardBeckSystems/Ward-Beck-Plugin-Core) `inserts` wraps the crate as the
insert `M423`; the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) runs it
(`apps/racks`, `/api/racks`), where this repo is also mounted at `modules/Long-Delay.WBSps.ca`.

Test procedure and link check: [TEST.md](TEST.md).

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
