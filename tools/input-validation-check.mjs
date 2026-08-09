// The number field's constraint validation, exercised without a DOM.
//
// The frontend disables the Factor button and marks the field invalid when the box holds something
// this build cannot factor, and the 1024-bit ceiling is the interesting edge of that: it is what
// `Natural` holds, so a number past it has no run to start. `web/input.js` carries those rules with
// no DOM in it precisely so this can drive them directly.
//
// The CJK cases are not decoration. A Japanese or Chinese IME left in full-width mode — the default
// on many systems — produces ０-９ and U+3000, and a field that refused those would be refusing
// ordinary typing rather than a wrong number.
import assert from "node:assert/strict";
import {
  MAX_DECIMAL_DIGITS,
  MAX_INPUT_BITS,
  checkInput,
  normalizeNumberText,
} from "../web/input.js";

const check = (raw) => checkInput(normalizeNumberText(raw));
const fullWidth = (text) =>
  text.replace(/[0-9]/gu, (digit) => String.fromCodePoint(0xff10 + Number(digit)));

// The boundary itself: the largest value that fits, and the smallest that does not.
const atLimit = (1n << BigInt(MAX_INPUT_BITS - 1)) + 1n;
const overLimit = 1n << BigInt(MAX_INPUT_BITS);
assert.equal(atLimit.toString(2).length, MAX_INPUT_BITS);
assert.equal(overLimit.toString(2).length, MAX_INPUT_BITS + 1);

const cases = [
  ["empty", "", false],
  ["whitespace only", "   ", false],
  ["one", "1", true],
  ["a 224-bit semiprime", "20128319311760246747500957225241816458030938064209221348089230748651", true],
  [`exactly ${MAX_INPUT_BITS} bits`, atLimit.toString(), true],
  [`${MAX_INPUT_BITS + 1} bits`, overLimit.toString(), false],
  ["far past the digit cap", "9".repeat(5000), false],
  ["zero", "0", false],
  ["leading zeros, then valid", "000000000000123", true],
  ["leading zeros, still too wide", `0000${overLimit}`, false],
  ["letters", "12a3", false],
  ["negative", "-17", false],
  ["decimal point", "3.5", false],
  ["full-width digits", "１２３４５６７８９", true],
  ["full-width, past the limit", fullWidth(overLimit.toString()), false],
  ["ideographic space between digits", "12　34", true],
  ["full-width and ASCII mixed", "１2３4", true],
  ["kanji numerals", "一二三", false],
  ["kana from an abandoned composition", "すうじ", false],
];

for (const [label, raw, expected] of cases) {
  const { ok, message } = check(raw);
  assert.equal(ok, expected, `${label}: expected ok=${expected}, got ok=${ok} (${message})`);
  // An accepted value carries no complaint, and a refusal explains itself — except for an empty
  // box, which is not proceedable but is nobody's mistake.
  if (ok) {
    assert.equal(message, "", `${label}: accepted but still carries a message`);
  } else if (normalizeNumberText(raw).length > 0) {
    assert.notEqual(message, "", `${label}: refused without saying why`);
  }
}

// The refusals have to say what is wrong, since a disabled button cannot.
assert.match(check(overLimit.toString()).message, new RegExp(`${MAX_INPUT_BITS + 1}-bit`));
assert.match(check("9".repeat(5000)).message, /5000 digits/);
assert.match(check("0").message, /positive/);
// Full-width digits must be judged on their value; the digits-only message must not read as a
// refusal of them.
assert.equal(check(fullWidth("123")).ok, true);
assert.match(check("一二三").message, /full-width ０-９ are accepted/iu);

// Normalization is what makes the CJK cases work, so pin it directly too.
assert.equal(normalizeNumberText("１２３"), "123");
assert.equal(normalizeNumberText("1　2 3\t4\n"), "1234");
assert.equal(normalizeNumberText("﻿42"), "42");

console.log(
  `ok: input validation accepts up to ${MAX_INPUT_BITS} bits (${MAX_DECIMAL_DIGITS} digits), ` +
    `refuses past it, and reads full-width ０-９ (${cases.length} cases)`,
);
