/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M423 Long Delay (DSP audit 2026-12-13, issue #128; was DLY-60): the DLY-1K grown up, four taps of
 * 0 … 60 s, fractional, the distance at a temperature, DUMP for a call-in show.
 *
 *   ◄ TAP 1 ►   which tap the keys below work on        1234.56 ms   its time      59244.0 SMP   in samples
 *   42.34 m · 138.9 ft   the time as a distance at TEMP  −1 +1 −.01 +.01   the fine keys (ms; .01 ms ≈ half a sample)
 *   TIME        0.1 ms … 60 s (log)                    LEVEL   the tap's level, OFF … +6 dB     TEMP   −20 … 50 °C
 *   DUMP        drops the delay now and rebuilds it 2 % slow (REBUILD lit till it is back)     IN at the foot
 *
 * Why a separate file: each module face has its own file. Used by: index.ts.
 */

import type { InsertFace, Panel, Setting } from '../../src/modules/insert-rack';
import { keyName } from '../../src/modules/insert-kit';
import { dotName } from '../../src/views/xtm/lib/dot-name';

/** The width of the panel, its centre and its two columns, mm. Why: one module wide, as the DLY-1K. */
const W = 55.49, C = W / 2, L = 15, R = 40.5;

/** The M423 panel. Why: the faces are data (src/modules/insert-face.ts). */
const PANEL: Panel = {
  w: W, top: 196, bottom: 20,
  items: [
    { kind: 'html', key: 'tap', at: [C, 187], w: 52 },
    { kind: 'html', key: 'ms', at: [C, 176], w: 52 },
    { kind: 'html', key: 'smp', at: [C, 166], w: 52 },
    { kind: 'html', key: 'dist', at: [C, 158], w: 52 },
    { kind: 'html', key: 'fine', at: [C, 150], w: 52 },
    { kind: 'knob', key: 'ms', label: 'TIME', at: [C, 126], d: 16, barrel: true, min: 0.1, max: 60000, step: 0.01, log: true, unit: 'ms', ticks: 7,
      scale: [[0.1, '.1'], [10, '10'], [1000, '1s'], [60000, '60s']] },
    { kind: 'text', at: [C, 109], s: 'TIME' },
    { kind: 'knob', flute: true, key: 'level_db', label: 'LEVEL', at: [L, 94], d: 11, min: -60, max: 6, step: 0.5, unit: 'dB', ticks: 5,
      fmt: (v) => (v <= -60 ? 'OFF' : `${v > 0 ? '+' : ''}${v.toFixed(1)}`), scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [6, '+6']] },
    { kind: 'text', at: [L, 83], s: 'LEVEL dB' },
    { kind: 'knob', flute: true, key: 'temp_c', label: 'TEMP', at: [R, 94], d: 11, min: -20, max: 50, step: 1, unit: '°C', ticks: 8,
      scale: [[-20, '-20'], [0, '0'], [20, '20'], [50, '50']] },
    { kind: 'text', at: [R, 83], s: 'TEMP °C' },
    { kind: 'led', label: 'REBUILD (the delay is growing back after a DUMP)', at: [L, 72], colour: 'amber', meter: 'rebuild' },
    { kind: 'wire', from: [L, 72], to: [L, 63] },
    { kind: 'push', key: 'dump', label: 'DUMP (drop the delay now, rebuild it 2 % slow)', at: [L, 63], d: 9, colour: 'yellow' },
    { kind: 'text', at: [L, 55.5], s: 'DUMP', size: 2.2 },
    { kind: 'text', at: [L + 12, 71], s: 'REBUILD', size: 2 },
    { kind: 'led', label: 'IN', at: [C, 45], colour: 'red', meter: 'lamp' },
    { kind: 'wire', from: [C, 45], to: [C, 34] },
    { kind: 'push', key: 'insert', label: 'IN (lit: delayed)', at: [C, 34], d: 9, colour: 'red' },
    // its short name letter over letter beside the key (user, 2026-12-13: every on key named as the M466's EQ / INS)
    keyName('DLY', [C, 34]),
  ],
};

/** Gives a short number for the distance line (1.2k, 343, 34.3, 3.43). */
const short = (v: number) => (v >= 1000 ? `${(v / 1000).toFixed(2)}k` : v >= 100 ? v.toFixed(1) : v.toFixed(2));
/** Draws a step key on `key` by `by` (min 0, max 60 000 ms, or the tap 1 … 4). */
const step = (id: string, key: string, by: number, text: string, lo: number, hi: number, title: string) =>
  `<button type="button" class="ldl-step" data-ir-mod="${id}" data-ir-key="${key}" data-ir-kind="step" data-ir-step="${by}" data-ir-min="${lo}" data-ir-max="${hi}" title="${title}" aria-label="${title}">${text}</button>`;

/** Makes an M423 face with id `id`. Why: index.ts puts ten in the rack. */
export function m423(id: string): InsertFace {
  return {
    id, label: 'LONG DELAY', groups: [], panel: PANEL,
    html: (s: Record<string, Setting>) => {
      const ms = +(s.ms ?? 100), sel = Math.round(+(s.sel ?? 1));
      const off = +(s.level_db ?? 0) <= -60;
      return {
        tap: `<div class="ldl-row">${step(id, 'sel', -1, '◄', 1, 4, 'previous tap')}${dotName(`TAP ${sel}${off ? ' OFF' : ''}`, 9, 'ldl-dm')}${step(id, 'sel', 1, '►', 1, 4, 'next tap')}</div>`,
        ms: dotName(`${ms.toFixed(2)} ms`, 11, 'ldl-dm'),
        smp: dotName(`${(+(s.samples ?? 0)).toFixed(1)} SMP`, 11, 'ldl-dm'),
        dist: `<div class="ldl-dist" title="how far sound travels in ${ms} ms at ${s.temp_c ?? 20} °C">${short(+(s.metres ?? 0))} m · ${short(+(s.feet ?? 0))} ft</div>`,
        fine: `<div class="ldl-fine">${step(id, 'ms', -1, '−1', 0, 60000, '1 ms shorter')}${step(id, 'ms', 1, '+1', 0, 60000, '1 ms longer')}${step(id, 'ms', -0.01, '−.01', 0, 60000, '0.01 ms shorter (half a sample)')}${step(id, 'ms', 0.01, '+.01', 0, 60000, '0.01 ms longer (half a sample)')}</div>`,
      };
    },
  };
}
