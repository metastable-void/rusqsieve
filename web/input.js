// What the number box will accept, and why it refuses the rest.
//
// Separate from `index.js` because it is the one part of the input handling with no DOM in it:
// text in, verdict out. That makes it testable in node (`tools/input-validation-check.mjs`), which
// matters more here than for most of the frontend — this is the boundary that decides whether a
// run starts at all, and every one of its rules is a rule the runtime would otherwise discover the
// hard way.
import { validateDecimalInput } from "./abi.js";
import { bitLength } from "./numtheory.js";

// What `Natural` can hold: PARTS = 16, so 1024 bits. Input width alone does not limit a *run* —
// the number is peeled with trial division, perfect-power detection, Pollard-Brent and curves
// first, and only the hard composite that survives meets the sieve's own ceiling — but nothing in
// this crate can represent a value past this one, so it is the field's hard limit.
export const MAX_INPUT_BITS = 1024;
// 1024 · log10(2), rounded up. A digit count is not a bit count, so this is a precheck that keeps a
// pasted megabyte of digits from becoming a BigInt purely to be refused; the bit-length test below
// it is the authority.
export const MAX_DECIMAL_DIGITS = 309;

// Fold what people actually type into what the parser reads.
//
// Full-width ０-９ come from any CJK IME left in full-width mode, which is the default in Japanese
// input on a great many systems — refusing them would refuse ordinary typing rather than a wrong
// number. Whitespace goes too, including the ideographic space U+3000 that a full-width keyboard
// produces, along with the byte-order mark that leads many pasted files.
export const normalizeNumberText = (text) =>
  text
    .replace(/[０-９]/gu, (digit) => String(digit.codePointAt(0) - 0xff10))
    .replace(/[\p{White_Space}\uFEFF]/gu, "");

// Whether `text` — already normalized — is something this build can be asked to factor.
//
// Returns the message the field should carry when it is not, and `""` when it is.
// `validateDecimalInput` is the same check the wasm workers apply to what they are sent, so the
// field cannot disagree with the runtime about what is acceptable; it is used here for its rules,
// not its wording.
//
// An empty box is not an error to show. Nobody should be told off for a box they have not filled
// in yet, but it is not proceedable either, which is what the empty message alongside `ok: false`
// says.
export function checkInput(text) {
  if (text.length === 0) return { ok: false, message: "" };
  if (!/^\d+$/u.test(text)) {
    // Normalization has already folded full-width ０-９ and removed every kind of space, so this is
    // a real non-digit rather than an artifact of how the digits were typed. Say so, because
    // someone who entered ７２ has every reason to read a bare "digits only" as being about them.
    return {
      ok: false,
      message: "Enter a whole number — digits only. Full-width ０-９ are accepted.",
    };
  }
  const significant = text.replace(/^0+/u, "") || "0";
  if (significant.length > MAX_DECIMAL_DIGITS) {
    return {
      ok: false,
      message:
        `That is ${significant.length} digits. This build holds at most ${MAX_INPUT_BITS} bits, ` +
        `which is ${MAX_DECIMAL_DIGITS} digits.`,
    };
  }
  try {
    validateDecimalInput(significant, MAX_INPUT_BITS);
  } catch {
    const value = BigInt(significant);
    if (value <= 0n) return { ok: false, message: "Enter a positive whole number." };
    return {
      ok: false,
      message: `That is a ${bitLength(value)}-bit number. This build holds at most ${MAX_INPUT_BITS} bits.`,
    };
  }
  return { ok: true, message: "" };
}
