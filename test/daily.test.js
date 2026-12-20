import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PLAN, LIMITS, readingFor, readingQuery, utcDate, msUntilNextReading, PLAN_EPOCH } from '../app/js/daily.js';
import { EN_VERSES } from '../app/js/versification-en.js';

test('every reading is within the strictest publisher limits', () => {
  for (const r of PLAN) {
    const n = r.to - r.from + 1;
    const book = EN_VERSES[r.book].reduce((a, b) => a + b, 0);
    assert.ok(n <= LIMITS.maxVerses, `${readingQuery(r)} has ${n} verses`);
    assert.ok(n / book <= LIMITS.maxBookShare, `${readingQuery(r)} is ${(100 * n / book).toFixed(0)}% of its book`);
    assert.ok(n / book < 0.5);
  }
});

test('the rotation covers every verse of the 66 books exactly once', () => {
  const seen = new Map();
  for (const r of PLAN) for (let v = r.from; v <= r.to; v++) {
    const k = `${r.book} ${r.chapter}:${v}`;
    assert.ok(!seen.has(k), `duplicate ${k}`);
    seen.set(k, true);
  }
  const total = Object.values(EN_VERSES).flat().reduce((a, b) => a + b, 0);
  assert.equal(seen.size, total);
  assert.equal(Object.keys(EN_VERSES).length, 66);
});

test('same day -> same reading for everyone; rotation is continuous and wraps', () => {
  assert.deepEqual(readingFor(PLAN_EPOCH), { index: 0, ...PLAN[0] });
  assert.equal(readingQuery(readingFor(PLAN_EPOCH)), 'Genesis 1');
  assert.equal(readingFor('2026-01-02').index, 1);
  const d = new Date(Date.parse(`${PLAN_EPOCH}T00:00:00Z`) + PLAN.length * 86_400_000);
  assert.equal(readingFor(utcDate(d)).index, 0);
  assert.ok(readingFor('2025-12-31').index === PLAN.length - 1);
});

test('split readings and day boundaries', () => {
  const jude = PLAN.filter((r) => r.book === 'JUD').map(readingQuery);
  assert.deepEqual(jude, ['Jude 1:1-9', 'Jude 1:10-18', 'Jude 1:19-25']);
  assert.equal(utcDate(new Date('2026-11-22T23:59:59Z')), '2026-11-22');
  assert.equal(msUntilNextReading(new Date('2026-11-22T23:00:00Z')), 3_600_000);
});
