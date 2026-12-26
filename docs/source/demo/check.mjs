// Runs the program for the browser and compares it with the examples in the documentation.
// node check.mjs [file.wasm]
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const file = process.argv[2] ?? new URL('../../assets/sito.wasm', import.meta.url);
const {instance} = await WebAssembly.instantiate(readFileSync(file), {});
const {memory, room, sift, answer} = instance.exports;

const report = text => {
  const bytes = new TextEncoder().encode(text);
  // Making room can move the memory, so it has to come first.
  const at = room(bytes.length);
  new Uint8Array(memory.buffer, at, bytes.length).set(bytes);
  const length = sift();
  return JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, answer(), length)));
};

const sample = readFileSync(new URL('../sample.log', import.meta.url), 'utf8');
const cleaned = readFileSync(new URL('../sample.cleaned.log', import.meta.url), 'utf8');
const {parts} = report(sample);
assert.equal(report(sample).cleaned, cleaned);
assert.equal(parts.map(part => part.name ?? part.text).join(''), cleaned);
assert.equal(report('').cleaned, '');
assert.equal(report('zażółć 金継ぎ').cleaned, 'zażółć 金継ぎ');
// Long texts make the memory grow.
assert.equal(report(sample.repeat(200)).cleaned.length, cleaned.length * 200);
console.log(`${parts.filter(part => part.name).length} secrets in the sample, as expected`);
