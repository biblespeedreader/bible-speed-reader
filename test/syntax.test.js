import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

// main.js can't be imported outside the app (it needs the page), so at least check that every
// app script parses: one syntax error stops the whole app from starting.
test('every app script parses', () => {
  const dir = new URL('../app/js/', import.meta.url);
  for (const f of readdirSync(dir).filter((n) => n.endsWith('.js'))) {
    assert.doesNotThrow(() => execFileSync(process.execPath, ['--check', new URL(f, dir).pathname], { stdio: 'pipe' }), f);
  }
});
