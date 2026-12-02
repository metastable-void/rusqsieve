# Changelog

## Unreleased

- Added `EcmBudget` and `FactorConfig::with_ecm_budget`, which turn on the
  elliptic curve method and set how much of it runs ahead of the sieve: a
  stage 1 bound `B1` and a curve count, with stage 2 to `100·B1` as before. The
  budget replaces the cheap 16-curve schedule that `with_ecm(true)` runs below
  256 bits, which only reaches factors of about 15 digits; where the engine
  commits to curves on its own, above the sieve's ceiling or on a wide composite
  known to be unbalanced, its deeper schedule is kept unless the budget's `B1`
  is larger. Callers factoring arbitrary composites, most of which have a
  medium factor, can now find it with curves instead of sieving the whole
  number. On 30 random unfactored 70-digit composites from factordb.com, four
  single-threaded workers on an Apple M3 Pro, `EcmBudget::new(11_000, 90)`
  raised throughput from 18.8 to 29.0 numbers a minute and cut the median from
  16.6 s to 1.4 s; `EcmBudget::new(50_000, 300)` managed only 21.1, because the
  balanced numbers in the set paid for its curves before reaching the sieve.

## 0.5.0 — 2026-08-10

- Added `Natural::<P>::random_prime(bits)`, which draws a random probable prime
  of exactly `bits` bits. Acceptance is `is_probable_prime` under
  `PrimalityConfig::default()` — the same test, with the same configuration, that
  the factorization pipeline applies to every cofactor it recovers, so a value
  this returns and a value the factorizer calls prime are prime under identical
  rules. The width runs from 2 through `Natural::<P>::BITS`; the ceiling is the
  capacity of the type the caller asked for, not a constant, so it is 1024 for
  the default `Natural` and 512 for `Natural<8>`. Failures are reported through
  the new `PrimeGenError`.
- From three bits up the second-highest bit of the result is set as well as the
  highest. That is the property that makes the output usable for RSA: two draws
  of `k` and `m` bits are each at least `1.5·2^(width-1)`, so their product is
  above `2^(k+m-1)` and below `2^(k+m)` — exactly the summed width, every time,
  with no rejection loop over the modulus. It also means the narrow widths have
  few candidates and some have exactly one; every three-bit result is 7. Two bits
  is the one width the rule cannot apply to and the one width that does not need
  it, since both values it leaves are prime.
- Candidates are trial-divided by the primes below `2^12` before the probable
  prime test runs. The bound is a shallow optimum measured rather than assumed —
  `profile_presieve_bound` sweeps it — and both sides cost: no pre-sieve at all
  is 4.27 s per 16 draws at 1024 bits against 2.92 s at `2^12`, while the full
  `2^16` table `smallfactor` already caches is 3.77 s, and below 512 bits that
  widest bound is slower than no pre-sieve. The pass never changes acceptance,
  and it is skipped at and below its own width, where a candidate can be a table
  prime itself.
- Entropy comes from `rand`, behind a new default-on `rand` feature. The
  dependency is declared under `cfg(any(unix, windows))` rather than
  unconditionally, so a `wasm32-unknown-unknown` build resolves no part of that
  tree even with the feature enabled — `cargo tree --target wasm32-unknown-unknown`
  still reports the crate with no dependencies at all, and the shipped module
  size is unchanged. Generation is variable-time like the rest of `Natural`: it
  exists for test vectors, benchmark corpora, and challenge inputs, and the
  documentation says plainly that it must not produce key material.
- `qs-factor` gained `--gen-prime BITS` and `--gen-rsa BITS`. They read no input
  and print exactly one decimal, so `qs-factor --gen-rsa 192 | qs-factor` is a
  round trip; `--gen-rsa` needs at least 10 bits, below which one half has a
  single candidate and the two primes cannot be distinct. The primes behind a
  modulus are diagnostics and appear on stderr only under `--progress always`,
  which is what keeps the pipe a real factorization rather than a lookup. A
  closed pipe — `--gen-rsa 512 | head -1` — ends the run at status 0 like the
  factoring path, rather than the panic and status 101 `println!` produces: stdout
  is a `LineWriter`, so the trailing newline flushes inside the macro and `EPIPE`
  surfaces there.
- Fixed the `aarch64-apple-darwin` release build, which this release's own `rand`
  dependency broke. zig resolves the macOS syslibroot's library search paths
  inside that root, so an absolute `SDKROOT` is prefixed onto itself and
  `-L$SDKROOT/usr/lib` is looked for at `$SDKROOT$SDKROOT/usr/lib`; the link then
  fails with "searched paths: none" for every system library it wanted.
  `build-release.sh` was canonicalizing `SDKROOT` to an absolute path, so it hit
  this whichever form the caller passed. It now hands zig a path relative to the
  directory cargo runs in, and accepts either form. The bug was latent for the
  crate's whole life and only surfaced now because the dependency tree had been
  empty: nothing asked the Apple SDK for a library until `libc` arrived under
  `rand` and emitted `#[link(name = "iconv")]`. Confirmed by building the target
  at the previous commit, where it still succeeds.
- Wasm ABI 6 adds `qs_max_input_bits`, the module's `PARTS * 64` storage width.
  The sieve ceiling has been readable since ABI 3, but the storage width was not,
  so the glue carried its own `1024` in three places — the number field and both
  deep-stage workers — that no build step compared against `PARTS`. A module built
  with a different width would have been handed values it cannot represent, and
  the failure would have surfaced as a generic setup error from the runtime
  instead of a refusal from the field. The coordinator now reports both widths in
  its ready message, the workers read theirs at init, and
  `tools/browser-arch-check.mjs` asserts the module's width against the fallback
  `web/input.js` uses before any module has loaded — verified by changing the
  fallback and watching the check fail. The two are different quantities and both
  are needed: input is refused on the storage width, and a stopped run is
  explained by the sieve ceiling, which is the smaller.
- Gated public API now documents itself as gated. The crate enables `doc_cfg`
  under `--cfg docsrs` and `[package.metadata.docs.rs]` passes it, so
  `random_prime` publishes with "Available on crate feature `rand` and (Unix or
  Windows) only" rather than appearing to be callable by every reader. Note for
  anyone copying the older incantation: `doc_auto_cfg` was removed in Rust 1.92
  and merged into `doc_cfg`, which now covers the automatic case on its own.
- Completed the 0.5 release gate on Rust 1.97.1 and Node 24.15: formatting,
  warnings-denied Clippy and rustdoc, the default, all-feature, no-default and
  CLI-without-`rand` test matrices, the complete 309-entry factorization corpus,
  the slow above-128-bit and deep rho/ECM tiers, C ABI smoke tests, scalar and
  SIMD Worker protocol tests at ABI v6, and Cargo package verification all pass.
  All eight supported release archives build and pass integrity checks; the
  GNU and musl x86-64 CLIs were executed from their archives and the packaged
  Apple binaries confirmed to be Mach-O arm64. Balanced-semiprime performance was
  held to parity against the pre-release commit across the whole 216-to-288-bit
  corpus, interleaved, median of three — every delta between −0.0% and −0.8%,
  which is host noise on an identical code path. Not run at this gate, unlike
  0.4's: the real-Chromium frontend check, which needs a browser harness the
  release host does not have; the Node Worker protocol checks cover the same glue
  without a browser.
- Wasm modules grew to 368,166 bytes scalar and 370,259 SIMD, from 196,216 and
  202,334 at the 0.4 gate — 88%, and the largest regression in this release. It
  buys the two stages a browser did not have before, `qs_rho` over wide moduli
  and the whole of ECM, which together are what let the frontend finish a
  composite the sieve refuses. Startup is unchanged in the Node harness. Size is
  a shipping gate for the browser, so this is the number to beat next rather than
  an accepted cost.

- The number field now fails constraint validation instead of accepting an input
  no build can represent. Past 1024 bits — what `Natural` holds — the control is
  marked invalid with `setCustomValidity` and `aria-invalid`, the Factor button is
  disabled, and the reason appears under the box, because a disabled button cannot
  raise a validation bubble of its own. Enter still reaches `run`, which re-checks
  and calls `reportValidity`, so trying to proceed explains itself rather than
  doing nothing. The button's disabled state now has exactly one writer, which
  also covers the runtime not being up and a run already being in flight.
- Moved those rules into `web/input.js`, a module with no DOM in it, and pinned
  them with `tools/input-validation-check.mjs` in `make test` and CI: 19 cases
  over the boundary itself (1024 bits accepted, 1025 refused), the digit-count
  precheck that keeps a pasted megabyte from becoming a `BigInt`, and the CJK
  input paths. It shares `validateDecimalInput` with the wasm workers, so the
  field and the runtime cannot disagree about what is acceptable.
- Made the field friendly to IME users. Full-width ０-９ already folded to ASCII;
  what did not work was everything around it. Nothing is validated while an IME is
  composing, since the control then holds an unconverted reading — kana on the way
  to 数字, a pinyin prefix — and marking it invalid would put an error under every
  keystroke of ordinary Japanese or Chinese input; `compositionend` is the first
  moment there is anything to judge. The normalizer likewise no longer assigns to
  `value` mid-composition, which corrupts pending text on several engines. The
  digits-only message now says full-width ０-９ are accepted, since someone who
  entered ７２ has every reason to read a bare "digits only" as being about them.
- Fixed the release archive shipping an incomplete frontend. `build-release.sh`
  carried a hand-maintained list of `web/` files that had already lost
  `rho-worker.js` and `ecm-worker.js`, so the packaged page would have loaded,
  booted, and then 404ed at the moment it reached the deep-rho or ECM stage. The
  list is now derived from the directory, as `make docs` already does for `docs/`,
  and the packaged frontend is audited for unresolved same-directory references
  before the archive is built — verified by removing a module and confirming the
  build fails with the file named.

- Added the elliptic curve method, in `src/ecm.rs`. Montgomery curves in
  `(X : Z)` coordinates with Suyama's `σ` parameterization; stage 1 raises the
  point to `lcm(1..B1)` along PRAC addition chains, about 1.55 point operations
  per bit against a binary ladder's 2; stage 2 is the standard continuation over
  a 210-wheel with one gcd for the whole stage rather than one per prime. Bounds
  follow the usual levels — `B1` of 2k, 11k, 50k or 250k with `B2 = 100·B1` —
  chosen by the composite's width. This is stronger than a textbook
  implementation (FLINT's uses a binary ladder and a gcd per prime) and short of
  GMP-ECM, whose stage 2 evaluates a polynomial at many points at once.
- ECM fills the gap the other two stages leave: Pollard–Brent costs `O(sqrt p)`
  in the smallest factor and stops being the cheaper of the two around 2^46, and
  SIQS charges by the size of `N` and refuses it past 400 bits, while ECM's cost
  is governed by the size of the factor. Measured single-threaded on an x86-64
  Xeon 8259CL: a 20-digit (66-bit) factor at `B1 = 50,000` in 8.9 s. End to end,
  a 465-bit composite with a 20-digit factor now factors in 44.7 s on one thread
  and 3.4 s on 96, where it previously returned `SiqsCompositeTooLarge`.
- Curves run across the caller's threads. They are independent trials of the
  same lottery — nothing shared past the read-only prime tables — so worker `w`
  of `T` takes curve indices `w`, `w + T`, `w + 2T`. Round robin rather than
  contiguous blocks is what makes *finding* a factor scale as well as
  *exhausting* the list: the curve that succeeds is usually near the front, and a
  block split leaves it queued behind its predecessors on one thread. Measured on
  a 512-bit composite with a 56-bit factor, 7.93 s on one thread against 0.33 s
  on 32; exhausting 300 curves at `B1 = 50,000` on a balanced 512-bit semiprime,
  75.68 s against 3.06 s — 24× and 25×. One `Setup` (Montgomery context, stage 1
  primes, and the stage 2 bitmap, 625 KB at `B1 = 50,000` and 3 MB at 250,000) is
  built once and lent to every thread; a thread privately owns about 7 KB, so
  thread count does not multiply the cache footprint.
- Curves run without being asked exactly where the balanced-semiprime premise has
  already been disproved, and nowhere else: a composite wider than the sieve
  accepts, or one whose small factor trial division peeled, or whose ancestor
  Pollard–Brent split. A balanced semiprime inside the sieve's range satisfies
  none of those and never pays for a curve unless the caller opts in, which is
  pinned by `curves_run_only_where_the_balanced_premise_has_been_disproved`. A
  256-bit balanced semiprime measured 6.72 s by default against 6.55 s with
  curves enabled — the reason to keep them off is that none can succeed, not that
  they are expensive.
- Exposed the switch on every surface: `FactorConfig::with_ecm(bool)` and
  `ecm()` in the Rust API; `RUSQSIEVE_FLAG_ENABLE_ECM` with the new
  `rusqsieve_factor_ex` and `rusqsieve_factor_ex_with_progress` in the C ABI,
  which takes it to version 3 while leaving both original entry points
  byte-identical in behavior; `qs_ecm` plus `qs_ecm_default_b1` and
  `qs_ecm_default_curves` in the Wasm ABI, which takes it to version 5; and
  `qs-factor --enable-ecm`. All three wasm entry points take a `committed` flag,
  which selects between the same two schedules the engine picks between natively,
  so the browser glue selects a schedule rather than carrying a copy of one.
- The browser runs curves on the same rule the engine does, not only where the
  coordinator refuses the composite: above the sieve's ceiling, and on any
  composite an earlier split already proved unbalanced, with `committed` sizing
  the run. A pool of `ecm-worker.js` workers walks disjoint stretches of the `σ`
  sequence. On a 478-bit product of ten 48-bit primes, driven through the real
  worker protocols on Node worker threads, the frontend now returns all ten
  primes in 19.3 s with no sieve run at all — rho splits the input in 7.4 s, the
  next four composites are split by curves in under a second each, and below 257
  bits the cheap schedule peels the rest in 0.1 to 0.2 s apiece. The same ladder
  before curves peeled five factors in 34.1 s and handed over a 239-bit
  remainder. `tools/ecm-check.mjs` drives that worker protocol on Node worker
  threads and runs in `make test` and CI.
- Split the Montgomery dispatch table into an outlined and an inlined entry
  point. ECM has some thirty multiply sites, and the `#[inline(always)]` table
  they inherited from the rho loop added 649 KiB to the wasm artifact for no
  gain, since each of those calls is a full multiply whose cost dwarfs the
  dispatch. The rho loop keeps the inlined one, which is worth 8-10% to it; the
  artifact is 368 KiB against 281 KiB before ECM.
- Made `Natural::gcd` width-aware. Binary GCD written over whole `Natural`s meant
  each of roughly a thousand iterations touched all sixteen limbs whatever the
  operands were worth, which showed in the shape as well as the size: a 128-bit
  gcd was only 7× cheaper than a 1024-bit one where the algorithm says 64×. It
  now works over the significant prefix, which only shrinks, and finishes in
  machine arithmetic once both operands fit in one word: 128-bit 6,473 → 1,398 ns
  (4.6×), 256-bit 12,327 → 3,552, 512-bit 22,976 → 8,440, 1024-bit 45,994 →
  22,870 (2.0×). `diff_gcd` checks 2,000 random pairs against `num-bigint`.
- Retuned Pollard-Brent's gcd batch from 128 to 512 iterations. The gcd is the
  one part of that loop that does not get cheaper when the modular arithmetic
  does, so making the multiply faster raised its share: it was 16% to 45% of the
  stage at batch 128 before the gcd fix and 5% to 9% after. Above 512 the curve
  flattens. Neither cost of a larger batch — iterations run past a collision, and
  a wider window for `q` to collect every factor of `n` and force backtracking —
  reaches short searches, because `batch` is `min(r - k, B)` and only binds once
  the walk is deep; 28 short-cycle inputs at batch sizes to 2048 split with no
  failures. End to end on ten 512-bit composites with a 40-bit factor: 0.481 s
  median at 128 against 0.443 s at 512.
- Together with the Montgomery work, the rho stage is 5.21× faster at 128 bits,
  3.10× at 256, 2.21× at 512 and 1.83× at 1024 than at the start of this release.
  Against YAFU 3.1.9 on ten 512-bit composites with a 40-bit factor, medians are
  0.442 s against 1.196 s — 2.2× on the rho work after subtracting each binary's
  startup — winning 9 of the 10.
- Recorded the measurement failures behind these numbers in `BENCHMARKING.md`: a
  benchmark that optimized itself away, a layout probe made of a comment, a
  non-interleaved sweep that inverted a result, an edit that never applied, a
  probe built differently from the thing it stood in for, an intrinsic whose
  mechanism was absent from the disassembly, a `#[target_feature]` wrapper
  enabled on nothing, and a dispatch that cost more than it dispatched.
- Rewrote the Montgomery arithmetic the rho stage runs on, in
  `src/natural/montgomery.rs`. The old implementation multiplied into a
  double-width product, copied it into a 33-word scratch array that was zeroed on
  entry, reduced, and copied out — hundreds of bytes of memory traffic per
  multiply whatever the modulus, which at a 128-bit modulus was most of the cost.
  It now uses coarsely integrated operand scanning with no materialized product,
  symmetric squaring, inner loops monomorphized over the modulus limb count, and
  raw limb buffers the rho loop holds across iterations so nothing is copied or
  cleared per operation. Full-stage rates on an x86-64 Xeon 8259CL: 128-bit
  5,812,766 → 17,776,441 iterations/s (3.06×), 256-bit 4,306,730 → 9,210,792
  (2.14×), 512-bit 2,194,421 → 3,729,081 (1.70×), 1024-bit 730,330 → 1,179,364
  (1.61×). `diff_montgomery_arithmetic` checks every limb count from 1 to 16
  against division-based modular arithmetic.
- Chose the limb width per target. wasm has `i64.mul` but no widening 64×64
  multiply, so 64-bit limbs there mean every product is emulated out of 32-bit
  pieces; 32-bit limbs keep each product inside one instruction. Measured through
  `qs_rho` on the shipped artifact, same build and moduli: 400 bits 1.40 against
  1.08 M iterations/s, 512 bits 0.99 against 0.83, 768 bits 0.51 against 0.37,
  1024 bits 0.30 against 0.22 — 20% to 41% from 400 bits up, which is where the
  browser's deep rho runs. Both widths are generated from one macro and pinned
  against each other by `narrow_and_wide_limbs_agree`, so the host test suite
  covers the wasm path.
- Measured the result against the implementations this is compared to. On the
  same inner loop — one Montgomery squaring, one modular add, one modular
  subtract, one Montgomery multiply — against GMP 6.3.0's mpn assembly, which is
  what YAFU reaches through mpz and FLINT through mpn: ahead by 1.15× to 1.45×
  from two through seven limbs, at parity at eight, behind by 7% to 13% at twelve
  and sixteen where GMP runs two carry chains through hand-written
  `mulx`/`adcx`/`adox`. End to end against YAFU 3.1.9 on ten fixed 512-bit
  composites with a 40-bit factor, both verified to return it: 0.573 s against
  1.196 s median, winning 9 of 10; at 1024 bits over eight inputs, 1.834 s
  against 3.309 s, winning 8 of 8.
- Raised the Pollard–Brent budget for composites the sieve refuses. Above
  `MAX_SIQS_BITS` rho is not a cheap peel in front of SIQS — it is the entire
  factoring attempt — but its budget was still sized as a fraction of a sieve run
  that never happens: 6.29M iterations at every width, reaching a smallest factor
  of about 2^44.6. A 512-bit input carrying a 48-bit factor was therefore refused
  with `SiqsCompositeTooLarge` after 2.7 s of work that was nearly deep enough.
  The range above the ceiling now gets a wall-clock budget instead — a flat 12M
  iterations, 1.7 s at 400 bits rising to 9 s at 1024 as per-iteration cost grows
  with the square of the limb count, reaching a smallest factor near 2^46 at
  every width. Factors up to 32 bits are covered by more than four orders of
  magnitude of margin.
- Cut that budget back once ECM was available. An earlier version of this release
  tiered it upward with width — 128M iterations to 512 bits, 72M to 768, 48M
  beyond, about a minute each, reaching 2^53 to 2^50.5 — which is the right shape
  only if rho is the last stage. It is not: past roughly 2^46 a curve finds the
  factor sooner than the rho iterations would, so those extra iterations bought
  nothing but a delay in front of ECM. The measured effect of the handover, all
  single-threaded: a 465-bit composite with a 20-digit factor 29.8 s → 6.2 s, a
  498-bit product of ten 50-bit primes 65.3 s → 11.3 s.
- Nothing at or below the ceiling changed. SIQS runs there, rho finds nothing on
  a balanced semiprime, and no curve can either, so both searches would be pure
  overhead on the main workload. The budgets are pinned value-for-value by
  `budgets_at_and_below_the_ceiling_are_unchanged`, and an interleaved A/B against
  a 0.4.2 binary built from `9bf03b8` measured 128- through 272-bit balanced
  inputs within host noise (−4.2% to 0.0%).
- Added `RUSQSIEVE_RHO_ITERATIONS` (`FactorConfig::with_tuning_overrides`) to
  override the rho budget outright. It is no longer how anyone should reach a
  large factor: 56- and 64-bit factors needed 4G iterations and 1,452 s for the
  pair when rho was the only stage that could reach them, and the default ladder
  now returns them in 10.4 s and 12.5 s single-threaded, 2.9 s and 2.3 s on 32
  threads (`default_ladder_reaches_56_and_64_bit_factors_above_the_ceiling`).
- Fixed wide products of many middling primes stalling in the sieve. The
  sieve-fraction budget assumes the node is a balanced semiprime SIQS will finish
  cheaply, and a cofactor that reached the recursion by splitting under rho
  disproves that assumption — it has at least three prime factors, one of them
  small enough for rho to find. A 498-bit product of ten 50-bit primes peeled two
  factors while it was above the ceiling, then crossed 400 bits, lost the deep
  budget, and handed its 399-bit remainder to the 369..=400 tier, which wanted
  206,403 relations at about two relations per second: weeks of sieving on a
  number whose every factor rho finds in seconds. Cofactors of a rho split now
  keep the deep budget from 257 bits up, where a sieve run stops costing seconds.
  The same input now peels factors until a 250-bit remainder is left and finishes
  in about 9 s, verified against all ten primes. A split by *either* search sets
  the mark, which matters once rho hands the middle of the range to ECM: with
  only rho setting it, the same input reached 399 bits with the mark unset and
  fell into the sieve again. Balanced semiprimes never take that branch, since
  neither search splits them and nothing below them inherits the mark.
- Baked the measured basic-block alignment flag into `make native` and
  `build-release.sh`. Loop alignment in the fat-LTO native binary was previously
  decided by luck that unrelated edits re-rolled — two inert lines in the CLI's
  progress closure, in an arm that never ran, moved a 512-bit input with a 40-bit
  factor from 1.45 s to 1.57 s while the library's own iteration rate was
  unchanged. `-C llvm-args=-align-all-nofallthru-blocks=5` removes the luck and
  is faster on both workloads: medians of five interleaved runs measured balanced
  192/216/224/232/256/272-bit inputs 2.1% to 4.0% faster and Pollard-Brent
  dominated inputs 6.3% to 8.6% faster, for a `qs-factor` binary that grows from
  773 KiB to 893 KiB. 64-byte alignment was measured and is no better for 38%
  more size. The flag is probed, not assumed, since `-C llvm-args` rejects an
  unknown option outright; wasm is excluded deliberately.
- Exposed Pollard–Brent through the Wasm ABI as `qs_rho` and moved the browser's
  deep search onto it, across a pool of rho workers. The frontend previously ran
  that search on the main thread in `BigInt`, which is both the slowest available
  implementation and the one that blocks painting, so its budget had to stay
  small enough to slice — 2^23 iterations, a reach of about 2^45. A 478-bit
  product of ten 48-bit primes therefore peeled one factor by luck (48-bit
  factors cost ~20M iterations, and ten of them give a √10 birthday speedup) and
  then exhausted its budget, handing a 430-bit composite to a sieve that cannot
  finish it. Each worker now walks a disjoint range of polynomial constants over
  the same modulus, so `T` workers run `T` independent walks for a √T speedup,
  and the budget is bounded by patience rather than by frame time. Measured under
  Node against the scalar module, wasm runs the loop at 654k iterations/s at 512
  bits and 183k/s at 1024 against `BigInt`'s 288k/s and 115k/s. The per-worker
  budget was 2^25 iterations up to 512 bits and is now a flat 2^22, for the same
  reason the native budget was cut: eight workers reach about 2^46 there, and
  past that a curve is cheaper than the iterations would be. Measured through the
  shipped exports on a 512-bit modulus, 2^22 iterations cost 3.9 s per worker
  against 0.88 s for one curve at `B1 = 50,000`, while the old budget cost 30.9 s
  — 35 curves of the same wall time. A
  runtime without a compiled module or without `Worker` falls back to the sliced
  main-thread search.
- Raised the Wasm ABI to version 4 for `qs_rho`. The rho workers depend on the
  export rather than silently falling back to `BigInt`, so an older module paired
  with current glue is rejected at initialization; the native C ABI is unchanged.
- Applied the same policy to the browser. The frontend refused a composite above
  the sieve limit after a 2^15-iteration peel — a reach of about 2^29, which could
  not even guarantee a 32-bit factor — and now spends a deep budget first: 2^23
  iterations to 512 bits and 2^22 beyond, about half a minute of `BigInt` work at
  either end (288k iterations/s at 512 bits, 115k/s at 1024 measured in node),
  reaching about 2^45 and 2^43. `pollardBrentSliced` yields every 2^14 inner
  iterations, roughly 50 ms of work, so the page keeps painting and reports
  progress against the budget; `pollardBrent` is now a wrapper around it and its
  behavior below the ceiling is unchanged. The browser ladder also carries the
  split evidence on its own stack, so a cofactor of a rho split gets the deep
  budget from 257 bits up exactly as the native ladder does.

## 0.4.2 — 2026-08-01

- Fixed exhausted sieving being reported as a memory limit. The native
  scheduler exited its family loop without checking whether the relation target
  had been met and ran the linear algebra anyway; on a rank-deficient matrix the
  solver returned no dependency, and `extract` mapped every `MatrixError` to
  `ResourceLimit`, so a 399-bit input that reached 13% of its target failed with
  "resource limit exceeded: Memory" on a machine with gigabytes free. Budget
  exhaustion now returns `FactorError::InsufficientRelations`, and solver
  outcomes keep their own identities: the new `FactorError::NoDependency` covers
  a matrix that met its target but admitted no nontrivial dependency, while
  `ResourceLimit` is reserved for an actual allocation bound.
  `EngineSession::extract_factor` refuses to run below target for the same
  reason, and `budget_exhausted` reports the condition to schedulers.
- Replaced the blanket 512-bit input rejection with a 400-bit limit on the
  composite that reaches SIQS. Trial division, the primality test,
  perfect-power detection, and Pollard–Brent are not width limited, so an input
  of any width whose factors are small now factors normally — previously a
  513-bit number that was a power of two was refused outright. A hard composite
  above the sieve's range returns `FactorError::SiqsCompositeTooLarge(bits)`,
  naming the composite rather than the caller's input. The check lives in
  `engine::prepare`, the one point every scheduler passes through.
- Added a 369..=400-bit parameter tier. The range previously inherited
  RSA-110's geometry, which left the factor base and interval unchanged while
  the residues grew by ~2^17: a 384-bit semiprime retained 276 relations from
  4.9M polynomials against a 108,838 target. Measured at 384 bits over four
  factor-base/interval pairs and four large-prime multipliers, the tier moves to
  a 6.0M bound and 524,288 half-width (5.02 rel/s and 395 partials/s, against
  1.92 and 198 for the inherited values). This keeps inputs in the range making
  steady progress; it is not a performance-qualified tier, and 120-digit work is
  GNFS territory.
- Scaled the polynomial-family budget with input width — 100,000 through 288
  bits as before, 250,000 through 368, 750,000 above — instead of a flat
  100,000 sized for the browser tiers. Most late relations come from
  large-prime cycles, whose yield grows superlinearly, so a fixed cap truncated
  large runs just as they became productive. The browser scheduler and
  `browser-arch-check` now read the budget from the session
  (`qs_coord_family_budget`) and the sieve limit from the runtime
  (`qs_max_siqs_bits`) rather than hard-coding either.
- Raised the Wasm ABI to version 3 for those two new exports. The glue depends
  on them rather than duplicating the values, so a version-2 module paired with
  current glue is now rejected at initialization instead of faulting on a
  missing export. The native C ABI is unchanged at version 2: no function was
  added or removed, though `RUSQSIEVE_INPUT_OUT_OF_RANGE` now reflects the
  composite-based range rule and no longer fires on input width alone.
- `make docs-verify` now checks that every `ex.qs_*` export the published glue
  calls exists in `docs/rusqsieve.wasm` and `docs/rusqsieve-simd.wasm`. The
  previous check only resolved file references, so a `docs/` tree carrying wasm
  older than its JavaScript passed while the deployed demo failed at
  coordinator initialization — which is exactly what this release would have
  shipped.

## 0.4.1 — 2026-08-01

- Bumped the crate patch version after the 0.4.0 release.
- Performance-qualified the native SIQS path through the 364-bit RSA-110
  workload. Runtime-dispatched AVX2 advances eight Gray-code root lanes while
  preserving the x86-64 SSE2 baseline, and RSA-110 families now use all 4,096
  nonredundant variants. A factor-verified 192-worker run improved from
  392.50 s to 366.12 s (−6.7%) with peak RSS essentially unchanged near 2 GiB.
- Added AVX2/SSE2 and Wasm SIMD128 report scans that enumerate high-bit lanes
  without a branch per score byte. Block Lanczos now traverses `B·x` row-major
  and parallelizes disjoint forward/transpose output ranges with a measured
  eight-worker cap. RSA-110 completed in 366.12 s and 2.06 GiB versus the
  supplied portable YAFU binary at 405.06 s and 9.41 GiB on the same host.
- Retuned the exact 320-bit crossover to a 2.75M factor-base bound, 491,520
  half-width, 100-bit report cutoff, YAFU-scale DLP window, and 1,024-pattern
  families. A factor-verified 192-worker profile took 33.11 s versus YAFU's
  33.60 s; using all 384 logical workers took 30.50 s.
- Split the RSA-100 midpoint into a 3.25M/524,288 tier with a YAFU-scale DLP
  window and 2,048-pattern families. Its factor-verified 192-worker run took
  54.01 s, down from the 320.1 s release gate and within 6.5% of portable
  YAFU's 50.70 s; exact 3.22M geometry, smaller families, and deeper reporting
  were measured and rejected.
- Recorded fresh real-Chromium checks of the shipped SIMD artifacts: verified
  factors returned in 62.237 s at 272 bits and 185.830 s at 288 bits,
  improving the previous 67.433/222.006 s controls.

## 0.4.0 — 2026-07-31

- Added a true portable 64-way Montgomery block-Lanczos recurrence over `GF(2)`
  for native and Wasm residual matrices from 272 input bits upward. It applies
  sparse `BᵀB`, handles rank-deficient blocks with the complete three-term
  recurrence, retries deterministic starting blocks, lifts through structured
  filtering, and verifies every dependency against the original matrix.
- Added split 87–100-decimal-digit SIQS tiers, combined partial relations, and
  bounded double-large-prime collection. High-tier DLP uses a production
  SQUFOF splitter with a bounded Pollard fallback and caps products at 12× or
  16× the factor-base-bound square; `single_limit^1.8` flooded this relation
  graph with unique vertices.
- Added nearest-integer high-tier log weights and a measured 500-prime score
  skip. On the 96-thread tuning host, fixed 289- and 304-bit anchors completed
  in 41.8 s and 103.5 s.
- Extended Knuth–Schroeppel multiplier selection above 288 bits, added complete
  Q/2 SIQS polynomials for `kN ≡ 1 (mod 8)`, and increased high-tier
  self-initializing families to 13 A factors / 2,048 Gray-code polynomials.
  Report resieving now uses flat fixed-stride worker scratch, an L2-sized
  position bitset, known-factor division, and a tiny-prime prefilter; sieve
  weights are precomputed once. A portable 32 KiB dense-prefix kernel, a
  YAFU-density 102-bit/DLP collection policy, allocation-free graph rerooting,
  union-by-size partial combining, and optional x86-64-baseline SIMD root
  advancement subsequently reduced the verified 96-thread RSA-100 run from
  622.6 s to 355.4 s (317.2 s collection and 36.9 s filtering/Lanczos/
  extraction; 4.71M polynomials), then to a 339.2 s profiled run. The final
  release gate returned the exact factors in 320.1 s with 1.48 GiB peak
  resident memory. The portable YAFU reference remains faster at 185.94 s, so
  no parity claim is made.
- A matched fixed 272-bit browser run reduced LA/extraction from 5.574 s to
  1.721 s and wall time from 83.599 s to 80.072 s. The 281–288 tier removes the
  old 700k-to-500k factor-base discontinuity: on an exact 288-bit fixture,
  1.4M/262,144 plus Lanczos reduced wall time from 420.223 s to 258.512 s.
  A matched 256-bit M4RI control remained within noise. A final real-Chromium
  confirmation of the shipped artifacts completed the 256-, 272-, and 288-bit
  fixtures in 23.702 s, 69.783 s, and 226.901 s. After the high-tier work,
  repeated endpoint checks completed in 67.433 s at 272 bits and 222.006 s at
  288 bits; multiplier/Q/2 changes are deliberately gated above 288 bits.
- Completed the 0.4 release gate on Rust 1.97.1 and Node 24.15: formatting,
  warnings-denied Clippy and rustdoc, default/all-feature/no-default tests, the
  complete 309-entry factorization corpus, C ABI smoke tests, scalar/SIMD
  Worker protocol tests, Cargo package/install verification, and a real
  Chromium run all pass. All eight supported release archives build and pass
  integrity checks; packaged GNU/musl CLIs and native C static/shared libraries
  were executed on the reference host.

## 0.3.0 — 2026-07-26

Breaking minor release for the API, environment, dead-code, safety, CI, and
documentation work deferred from 0.2.1.

### Configuration and supported path

- The library no longer reads `RUSQSIEVE_*` environment variables. All
  numerical tuning is owned by `FactorConfig`; only `qs-factor` maps the
  benchmark environment into a doc-hidden tuning constructor. Relation targets
  are clamped above the dependency threshold rather than accepting the old
  failure-inducing 50% setting.
- `FactorConfig` now contains only controls the optimized engine honors:
  parallelism, progress cadence, an optional deterministic witness seed, and
  internal benchmark tuning. The silently ignored reference-QS, resource-limit,
  primality, trial-division, and small-factor fields were removed.
- Every `Natural<P>` value through 512 significant bits uses the optimized SIQS
  engine, including `P > 16`. Wider values consistently return
  `FactorError::InputTooLarge`; the dramatically slower and uncancellable
  single-polynomial fallback was deleted.
- Seeded Miller–Rabin witnesses use ChaCha8 and full-width rejection sampling
  over `[2, n−2]`. No round can be silently consumed by a zero base. Equal
  seeds reproduce the same stream on native and Wasm; the default remains
  deterministic and Baillie–PSW remains the primary primality safeguard.

### Removed misleading and unreachable surfaces

- Deleted the public-in-private-module `Montgomery` façade and its
  non-Montgomery differential test. The old test only asserted ordinary
  `(a·b) mod m` semantics and could not detect the missing Montgomery domain.
- Deleted the fake `BlockLanczos` protocol, `F2BlockVector`, never-used sparse
  matrix multiply jobs/kernels, false identity `provenance` accessor,
  `MatrixSolver`/`MatrixConfig`, `extended_gcd` result without coefficients,
  always-zero work metrics, `CombinedRelation`, and the entire unreachable
  `work` module.
- Deleted the synchronous `FactorSession` state-machine stub and every
  `qs_session_*`/worker-import stub export. The active coordinator/worker Wasm
  protocol remains; the raw Wasm ABI is now version 2.
- Reduced `qs` to what the optimized engine actually consumes: factor-base
  construction and tier parameters. The segmented `x²−N` reference sieve and
  its SIQS-claiming names are gone.
- Consolidated deterministic `u64` Miller–Rabin, modular exponentiation, modular
  multiplication, and xorshift into `u64math`, retaining the documented
  Jaeschke/Sinclair witness provenance.
- `engine` wire serialization, dependency extraction, and SIQS
  self-initialization were split into focused submodules. The larger suggested
  engine-kernel/relation and `natural` pure-move splits remain deferred because
  combining them with this release's logic changes would make review harder.

### Public API and ABI hardening

- Removed inert Cargo features and the non-additive
  `limit-to-512-bits` feature. `Natural`'s default identity is fixed at
  `Natural<16>`. The remaining `cli`, `wasm-simd128`, and `fuzzing` features
  each gate real code.
- Added `#[non_exhaustive]` where public enums need room to grow; made parse and
  buffer error details accessor-based; added the requested `#[must_use]`
  coverage and `TryFrom<Natural<P>> for u64`.
- `PrimeFactors` is no longer publicly default-constructible but unpopulatable.
  Its distinct and expanded iterators are named public types, and
  `IntoIterator for &PrimeFactors` supports ordinary `for` loops.
- Release libraries use unwinding, so the C ABI's panic-to-internal-error
  contract is live. Explicit C and Rust worker counts are capped at 256.
- The C ABI is version 2 and adds `rusqsieve_abi_version`,
  `rusqsieve_strerror`, enum-typed statuses, progress/cancellation, and a
  cancellation status. The C module is visible in rustdoc with explicit
  safety contracts.
- Wasm exports that consume caller pointers are `unsafe extern "C"` internally;
  input is copied after checked linear-memory bounds rather than assigned a
  fabricated `'static` lifetime. Unsafe allowances are scoped to the raw Wasm
  boundary and the SIMD kernel.
- Worker relation packets encode only significant root bytes instead of
  padding every root to 128 bytes. This wire change is covered by the Wasm ABI
  bump; no speedup is claimed.

### Tests, CI, and documentation

- Added a deterministic five-case corpus at each browser product, boundary, and
  comparison target—216, 224, 232, 240, 256, and 272 bits—plus a real
  Chromium/Web Worker benchmark driver. Eight-worker SIMD A/B measurements
  retuned five SIQS tiers. Verified corpus means fell by 35.9% at 216 bits
  (5.097 s → 3.266 s), 16.8% at 224 bits (6.417 s → 5.340 s), 28.0% at 232 bits
  (11.258 s → 8.107 s), 7.5% at 240 bits (14.733 s → 13.629 s), and 8.0% at 256
  bits (38.334 s → 35.279 s). The initially retained `(factor-base bound, half-width,
  threshold adjustment)` settings are `(135k, 131072, 0)`,
  `(150k, 131072, 0)`, `(200k, 131072, −3)`, `(350k, 131072, −1)`, and
  `(400k, 196608, −5)` respectively.
- Updated the web demo's one-click examples to the verified 224-, 240-, 256-,
  and 272-bit balanced-semiprime anchors. During sieving above 256 bits it now
  shows sieve-local elapsed time and an approximate ETA calibrated for the
  accelerating partial-cycle relation yield.
- Replaced the demo's single-line number field with a wrapping, self-expanding
  textarea. IME composition is never rewritten or intercepted; committed line
  breaks are rejected, while blur and factorization start normalize CJK
  full-width digits and remove Unicode whitespace.
- Rejected several measured non-wins instead of retaining speculative
  optimization code: a dense prime-only hot stream regressed the 240-bit corpus
  mean by 0.5%; 64-way bit-sliced dependency back-substitution left the 272-bit
  LA tail unchanged; and the pre-M4RI 272-bit interval/factor-base sweeps merely
  shifted time between sieving and LA without a reliable end-to-end gain.
- Added opt-in LA subphase profiling and removed repeated scans/XORs over
  already-zero high words during echelon construction. On the identical
  9,227×9,619 reduced 256-bit matrix, native echelon time fell from 1.625 s to
  1.153 s. In real Chromium, the five-case 256-bit LA/extraction mean fell from
  4.324 s to 2.803 s (−35.2%) and total time from 35.279 s to 33.923 s (−3.8%).
  The smaller 224-bit corpus also improved: LA/extraction 0.479 s to 0.374 s
  (−21.8%), total 5.340 s to 5.222 s (−2.2%).
  On the fixed 272-bit anchor, browser LA/extraction fell from 7.563 s to
  4.550 s (−39.8%); sieving variance masked most of that gain in total wall
  time (92.359 s to 91.749 s).
- Added a real eight-pivot M4RI panel solver: each completed panel is reduced
  once, its 256 combinations are built in one flat table, and every remaining
  row clears eight pivot columns with one table XOR. Differential tests compare
  its nullspace with the dense and scalar solvers. A 3,200-column crossover
  and 64 MiB working-set guard retain the scalar path outside the measured
  range. On the fixed native 256-bit reduced matrix, echelon time fell from
  1.153 s to 0.592 s. In Chromium, five-case LA/extraction means fell from
  0.374 s to 0.317 s at 224 bits (−15.2%) and from 2.803 s to 1.769 s at
  256 bits (−36.9%); total means became 5.176 s and 32.917 s. The fixed
  272-bit anchor's LA/extraction fell from 4.550 s to 2.788 s (−38.7%).
- Recalibrated browser SIQS tiers after M4RI changed the sieve/LA balance.
  Five-case Chromium means retained 175k instead of 150k at 224 bits
  (5.176 s → 5.075 s), `(450k,196608,−4)` instead of
  `(400k,196608,−5)` at 256 bits (32.917 s → 32.259 s), and
  `(700k,262144,−4)` instead of `(500k,327680,−4)` at 272 bits
  (105.110 s → 94.880 s). Re-sweeps at 216, 232, and 240 bits produced
  no corpus win and were not retained.
- Added GitHub Actions for host-native debug and release-profile tests, the
  feature matrix, fmt, clippy with warnings denied, both Wasm build paths, the
  C smoke executable, and scheduled slow 192–256-bit corpus coverage.
- Moved CI's native and C smoke jobs back to the Ubuntu GNU host target. The
  prior musl C link mixed `musl-gcc` with Ubuntu's GNU `libgcc_eh.a`, whose
  `_dl_find_object` dependency cannot be satisfied by musl. GNU and musl
  release packaging remain unchanged.
- Added an executable documentation audit: every `SPEC §` source citation must
  resolve to a real heading and source comments may not name absent Markdown
  files.
- Extended differential arithmetic tests to square roots, perfect powers,
  decimal formatting/parsing, endian serialization (including tolerated zero
  padding), and shifts at/above word and capacity boundaries.
- Added public-path tests for 2 and 3, a 127-bit prime square, recursive
  three-prime input, a large power of two, and `Natural<17>` routing through
  the optimized engine.
- Added hostile C tests for non-UTF-8, embedded NUL, one million digits,
  `SIZE_MAX` threads, independent concurrent result objects, ABI/status
  helpers, and progress cancellation. `make test` now compiles and runs the C
  smoke program.
- Added cargo-fuzz targets for worker-packet deserialization, decimal parsing,
  and the native C boundary.
- Reconciled the Makefile and release builder so both SIMD artifacts pass
  `-C target-feature=+simd128`. Linux release targets cover both GNU and musl.
- Updated README, SPEC, rustdoc, C header, feature descriptions, supported
  widths, module map, solver/provenance description, ABI exports, panic
  behavior, SIMD build claims, side-channel warnings, and release targets to
  describe the shipped code.

### Montgomery arithmetic

- Added a real fixed-limb Montgomery context for native big-integer
  Pollard–Brent. It computes `−N⁻¹ mod 2⁶⁴`, `R² mod N`, maintains encoded
  residues across the complete rho loop, and performs REDC with word
  multiplication and carry propagation. Randomized differential tests cover
  every significant width from one through sixteen limbs.
- At 256 bits, 100 000 modular squares measured 0.034880 s with
  division-based reduction and 0.011247 s with Montgomery reduction, a 3.10×
  kernel speedup. On the fixed unbalanced 224-bit rho input, 200 fresh CLI
  invocations measured 2.33 s before and 1.33–1.34 s after.
- The rho iteration budget was intentionally not raised. Interleaved fixed
  balanced 224-bit runs measured 5.55–5.58 s before and 5.55–5.62 s after,
  which is a wash; balanced RSA-like inputs do not pay for a deeper rho search.

### Deliberately not implemented

- ECM is not included. Real Montgomery reduction now exists, but ECM would
  still be unsuccessful overhead on balanced RSA-like semiprimes unless it is
  separately budgeted, measured on unbalanced inputs, and disabled by default
  for the balanced artifact. Pollard p−1 was likewise not inserted as
  unconditional overhead. The bounded Pollard–Brent-to-SIQS ladder remains.
- No optional serde dependency was added. The active worker wire is private,
  versioned, fuzzed, and substantially smaller; adding a general serialization
  contract was only a “consider” item and would expand the public format
  surface without serving the current raw-Wasm protocol.
- No SIQS speedup is claimed for 0.3.0. The measured Montgomery improvement is
  confined to native big-integer rho; balanced end-to-end time is unchanged.
  The extensive 0.2.1 interleaved measurements and rejected changes remain
  recorded below.

## 0.2.1 — 2026-07-25

Patch release: correctness fixes and internal-only performance/resource work.
Every change is behind a private item or a function body; no public Rust
signature, C ABI symbol, or Wasm export changed, and no Cargo feature was added
or removed.

### Correctness (behaviour changes)

- **Balanced semiprimes from 65 to 85 bits now factor.** They failed
  deterministically before, including `18446744400127067027 = 4294967311 ×
  4294967357`, and so did any larger input whose cofactor landed in that band.
  `choose_a` drew coefficient factors from factor-base primes above 1000 (10
  bits and up) while accepting only primes within one bit of `ideal_bits`, which
  is 6 there, so the candidate pool was empty for every polynomial family and no
  polynomial was ever built. The lower bound is now derived from `ideal_bits`,
  the acceptance window widens when the pool comes up short, and a
  `debug_assert` fails loudly if the constraint set is ever empty again.
- **A polynomial-coefficient famine is reported as a parameter-selection
  failure, not as "no factor found".** It is detected once in `prepare`, the
  single point both the native and the Wasm/session schedulers pass through, and
  names the factor-base size, the target `A` width, and the candidate count.
  With the fix above reverted locally the minimum reproducer fails in under a
  millisecond instead of sieving 100 000 families for ~1.6 s.
- **`EngineSession::take_jobs` no longer spins forever** when `choose_a`
  declines every family; it shares the native scheduler's 100 000-family bound,
  which was previously two uncoordinated constants. The unbounded loop also grew
  its buffered-result map without limit.
- **Baillie–PSW is the final primality decision above 2^64** — trial division,
  a base-2 Miller–Rabin, then a strong Lucas test with Selfridge Method A
  parameters — in both the library and the browser RSA generator. The 16
  Miller–Rabin rounds remain as an extra layer but no longer carry the
  guarantee: they draw bases from a fixed 32-entry table, so they are
  deterministic rather than probabilistic and a strong pseudoprime to all of
  bases 2..53 would be a guaranteed false positive. Below 2^64 the seven-base
  Jaeschke/Sinclair witness set is proven exact and is unchanged. The
  perfect-square test in front of Selfridge's `D` search is load-bearing, not an
  optimization: that search does not terminate for a square. Measured cost of
  the primality path itself: 0.390 s → 0.439 s per 800 calls above 2^64, **+12.6%**
  — but a factorization makes only a handful of such calls, at `factor_node`
  entry and on recovered factors, never per survivor, so this is 0.007% of a
  256-bit run and no round-count reduction is warranted.
- **Cofactors of 64 bits or less are cancellable.** `smallfactor::factor_u64`
  and its Pollard–Brent loop polled nothing and could not be interrupted.
- **One panicking worker no longer masks the cause.** The job mutex is recovered
  with `unwrap_or_else(|e| e.into_inner())` instead of poisoning every other
  worker with `PoisonError`, and the first panic payload is propagated instead of
  discarded by `let _ = h.join()`.
- **A bounded, cancellable Pollard–Brent stage runs before SIQS at every size.**
  See the note on its budget below.
- Oversized dense linear-algebra fallbacks return a resource-limit error instead
  of silently taking the O(n³) path on the unfiltered matrix, which on Wasm
  permanently inflated the tab's heap.
- **The browser demo could not factor anything.** Two separate faults, both from
  moving the coordinator into its own Worker:
  - `docs/`, which is committed and is what GitHub Pages serves, never received
    `coordinator.js`: the Makefile's published-asset list was hand-maintained and
    was not updated. The page 404s and `boot()` awaits a `ready` message that
    never arrives, so it hangs with the button disabled rather than degrading.
    The list is now derived from `web/` (excluding the local preview server), and
    `make docs-verify` fails if any same-directory reference in the published
    HTML or JS does not resolve — checked against both drift directions.
  - `EngineSession` dropped duplicate-`A` families in `take_jobs`, but the WASM
    coordinator numbers families itself and never calls `take_jobs`. Two families
    that pick the same `A` sieve identical polynomials, so ingesting both puts
    duplicate columns in the matrix and every dependency they form is trivial
    (`x ≡ ±y`) — extraction then reports "no factor" on an input that factors.
    A 110-bit semiprime the native path splits in 14 ms produced 3 duplicate
    families out of 56 and failed outright. The filter now runs where relations
    are ingested, so it protects any scheduler.
  - Added `tools/browser-arch-check.mjs`, which drives the real
    coordinator-Worker plus sieve-Worker protocol on node worker threads and
    asserts a known semiprime comes back correctly factored, and wired it plus
    `docs-verify` into `make test`. Neither fault was reachable by any existing
    test; the architecture was only ever exercised by hand in a browser.

### Tests

- Added the independently verified 309-entry, 7–256-bit factorization corpus at
  `tests/data/`. `cargo test` factors all 280 entries through 128 bits, including
  all 117 in the 65–85-bit regression band, in ~23 s; the 29 larger ones run from
  `supplied_factorization_corpus_above_128_bits` under
  `cargo test --profile release-test -- --ignored`, also ~23 s. All 309 entries
  are verified — product equals `n`, and every listed factor is itself accepted as
  a single prime.
- The dead zone is pinned against the sieve directly, by asserting that
  `prepare` yields a non-empty coefficient pool and that family 0 produces
  polynomials at 65, 70, 75, 80, 85 and 90 bits, and that SIQS alone recovers a
  factor there. An end-to-end `factor()` test would no longer catch a
  regression: the new Pollard–Brent stage splits that whole band first.
- Added a `#[profile.release-test]` profile. `cargo test --release` cannot link
  this crate from a cold cache — `crate-type = ["rlib", "cdylib", "staticlib"]`
  collides on `librusqsieve.rlib` and combines badly with `panic = "abort"` and
  fat LTO — so the slow tiers had no way to run optimized.
- Extended primality coverage to 12 Carmichael numbers and 8 base-2 strong
  pseudoprimes below 2^64, plus, above it, the two smallest strong pseudoprimes
  to all bases through 37 and 41, and a Carmichael number above 2^64. A test
  asserts the strong Lucas step actually executed: no Baillie–PSW pseudoprime is
  known, so every one of these tests would also pass if that step were dead code.
  The counter is thread-local, because `cargo test` runs test functions
  concurrently and a process-wide counter let one test satisfy another's
  assertion.
- Added a test pinning the sieve-root translation, which `find_factor`'s
  duplicate of `prepare` had already diverged on.

### Performance

Measured on a 48-core Xeon Platinum 8259CL @2.50GHz (L1d 32 KiB, L2 1 MiB/core,
L3 71.5 MiB shared), release build, 4 threads, interleaved A/B against the
published 0.2.0 binary, three repetitions, run-to-run spread under 2%. Balanced
corpus semiprimes at 192, 224 and 256 bits.

Sieve and linear algebra, seconds (0.2.0 → 0.2.1): 192-bit 0.70 → 0.68,
224-bit 5.07 → 4.87, 256-bit 37.6 → 36.7. End-to-end wall time is a wash,
because the new Pollard–Brent stage and Baillie–PSW spend 0.5–1.5% of it.
**This is well short of the 10% the remediation brief asked for, and several of
the changes it prescribed were measured to be losses and were not kept** — see
"Measured and rejected".

Kept:

- Sieve-threshold retune. The threshold's large-prime term is now `log2` of the
  large-prime acceptance bound rather than an independent per-tier constant:
  admitting a cofactor the relation collector will reject costs a full trial
  division for nothing. The small-prime give-back is derived from the skipped set
  (`Σ w(p)/(p−1)`, ≈4–6 bits) instead of a hardcoded 8. The remaining offset is
  a measured per-tier value — 0 at 192 bits, −2 at 224, −4 at 256 — replacing a
  single global constant; deeper thresholds trade survivors for polynomials and
  the optimum deepens with size. Worth ~5% at 224 bits over the shipped default.
- Candidate scan. Scores are biased by `128 − threshold` so the scan is one
  masked compare per eight positions. A byte-at-a-time scan had replaced this and
  cost 13.8% of sieve time at 224 bits against 2.5%; note that computing the bias
  inside the scan is not enough, since a runtime bias costs an add and an or per
  word and measured 2.7× slower than the masked test.
- Wrapping rather than saturating score writes, guarded by a bound proved from
  the smallest scored prime instead of assumed. Forcing saturating writes
  everywhere measured +1.5 cpu-s on 12.3 at 224 bits, about 7% of sieve time.
  This is the invariant `RUSQSIEVE_SMALL_SKIP` could previously break silently
  into wrapping overflow and false negatives.
- FLINT's `extra_bits < sieve[i]` stopping rule for trial division, which had
  been dropped. It ends the gated scan once the primes divided out account for
  the recorded score, cutting it to ~64% of the factor base on average.
- Cheap arithmetic: `mod_u64` no longer materializes a discarded 128-byte
  quotient; `mul_mod` drops two of three Knuth divisions and documents plus
  `debug_assert`s the reduced-operand precondition; `knuth_divmod` uses inline
  buffers instead of four heap `Vec`s per call; `WideNatural::rem_natural` and
  `overflowing_mul` no longer round-trip through 256-byte temporaries;
  `EngineJobResult::to_bytes` presizes; `primes_to` uses the cached sieve instead
  of rebuilding 1 229 primes per node; the factor base comes from a segmented
  sieve of Eratosthenes instead of O(√p) trial division per odd number
  (`fb_build` 0.066 s → 0.031 s at 256 bits, and it is paid per Web Worker at
  browser startup).
- Per-family setup: binary shift-subtract xgcd replaces the extended Euclid with
  a hardware divide per iteration.
- The `nvar` cap is `min(9)`, not `min(6)`, so a 256-bit family amortizes its
  setup over all 128 polynomials rather than half of them. Per-family setup fell
  from 19.0 to 10.2 cpu-s at 256 bits, the single largest measured win here.
  `bainv` grows to ~585 KiB at that size; check that against L2 on a target
  before raising the cap further.
- `choose_a` quality: rejection sampling with bounded retry keeps `A` within
  ±25% of target instead of accepting the first draw, `A` values are
  de-duplicated across families, the candidate pool is hoisted into the context
  instead of rescanning the factor base per family, and the residual conversion
  to `u64` is checked rather than truncating to the low limb.
- Large-prime acceptance is `256 × factor_base_bound`, replacing
  `1 << lp_allowance` — which reached 34 360× the factor-base bound at 256 bits,
  against msieve's 100–200. Retained partials at 256 bits fell from 263 024 to
  117 878 and cycle yield rose from 3.7% to 8.2%. The partial-relation forest
  stores relation indices, so re-rooting no longer clones a 16-limb `Natural` and
  a `Vec` along every tree path on every ingest.
- `pollard_u64` is Brent with Montgomery multiplication and a batched GCD every
  128 steps, replacing Floyd with a `u128 %` and a GCD on every iteration.
  **20.8× faster** on a representative double-large-prime cofactor (two 27-bit
  primes: 2.515 s → 0.121 s per 1 000 splits), 18.4× on a 48-bit one. Split
  results are identical on a fixed cofactor corpus.
- `find_factor` calls `prepare` instead of carrying a near-line-for-line copy of
  it. The pinned interval translation is `sieve_half_width % prime`; the
  duplicate's `interval as u32 % prime` was numerically equal only because
  `interval` is that same positive half width, and a test now pins it.
- Browser: relation collection and the GF(2) solve run in a dedicated
  coordinator Worker. Before, `coord.qs_coord_extract` ran on the main thread
  with no `await tick()` after reporting the phase, so the page froze on a stale
  status for the ~8 s serial term — over half of a 48-worker 256-bit run.
- The unreachable second sieve kernel is deleted. `score_polynomial_blocked` was
  gated at 1 MiB of scores while the largest shipped interval produces 640 KiB,
  so no tier could reach it, and forcing it on was slower.

Measured and rejected — each was implemented, measured, and removed:

- **msieve-style resieving** (brief §2.1). Replaying the sparse tail's root
  progressions over a candidate bitmap cut the gated scan from 2.40 to 1.49
  cpu-s at 224 bits and from 26.5 to 12.0 at 256, but the resieve pass itself
  cost 1.59 and 17.1 cpu-s — a net loss at every size and at every cutoff swept
  (interval/2 down to interval/32, and off). The reason is structural, not a
  tuning failure: the multiply-shift gate it competes against is only ~9 cycles
  per prime, and the resieve's cost falls per *polynomial* while its saving
  accrues per *survivor* — this engine sees about 5 survivors per polynomial.
  The brief's ≥10× per-survivor target is not reachable on that ratio.
- **Four Russians / M4RI for the dense residual** (brief §2.11c). Gray-code
  tables over 4-column blocks made `f2_dense` 75% *slower* at 256 bits (2.34 s →
  4.08 s). Pivots are installed incrementally, so every insertion invalidates its
  block's 16-row table and the rebuild cost dominates the XORs saved. A real
  M4RI needs the basis materialized densely first.
- **Twice-log2 sieve weights** (brief §2.3). Finer log resolution requires
  saturating score writes, since a smooth value's score then exceeds a byte, and
  that cost ~7% of sieve time while buying no measurable reduction in survivors.
  Weights are `ceil(log2 p)` with the resolution error absorbed by the tuned
  offset.
- **Raising the tiny-prime skip.** Swept 100/200/400/800/1600/3200 against the
  threshold offset at 224 bits; the flat optimum stays at 100. Each additional
  skipped prime widens the gap between a smooth value's score and its true log,
  so more smooth values fall under the threshold and polynomial count rises
  faster than score-write traffic falls.
- **Retuning the factor base and interval.** The table's own comment claimed the
  optimum above 224 bits was ≈9k primes at 256, against the 20 911 it builds.
  Re-measured at 256 bits (sieve + linear algebra, seconds): 150k → 79.6,
  250k → 50.8, 350k → 39.9, 500k → 35.9 (shipped), 700k → 37.2, 1M → 45.7;
  half-widths 327 680 → 35.9, 458 752 → 37.8, 655 360 → 43.8. The table is
  right and the comment was wrong; the comment is fixed.
- **Raising the number of `A` factors** to amortize per-family setup further.
  At 224 bits, 12-bit factors cut setup from 1.73 to 0.98 cpu-s and 11-bit to
  0.56, but wall time did not improve (4.48 / 4.47 / 4.62 s): `A` quality
  degrades and `bainv` grows.
- **Double large primes** (brief §2.6) remain disabled, now on our own
  measurement rather than an inherited claim. `LargePrime::Two`,
  `classify_cofactor` and cycle combination are all reachable — one constant is
  the whole switch — but at 192 bits, 4 threads (sieve+collect): off 0.605 s
  (5 632 polys, 1 945 cycles); on with the threshold matched to the single-prime
  bound 0.607 s (5 408 polys, 2 040 cycles); on with the threshold 4 bits deeper
  0.680 s; on with the threshold widened to `2 · log2(large-prime bound)`, which
  is what a genuine double actually needs, **did not finish in 300 s**. At a
  matched threshold it buys 4% fewer polynomials and the extra cofactor splits
  eat exactly that. `README.md` and `SPEC.md` no longer advertise it.
- **Per-column allocations in the dense O(n³) solver** are hoisted out of the
  loop (41 816 allocation pairs at 256 bits), moved out only on the two paths
  that consume them. No measurable wall-time change on the filtered path, where
  the dense solver runs on the reduced matrix; kept as a memory-traffic and
  clarity win on the unfiltered fallback.

Not reproduced from the brief's baseline figures: the ≈14% available at 224 bits
from threshold retuning alone. On this host, 0.2.0's shipped default measures
4.72 s and its own optimum 4.47 s — about 5%. The brief's reference host has a
quarter of the cores and half the L3 per thread, and the survivors-versus-
polynomials tradeoff is cache-sensitive.

Also worth recording, since it changes where the remaining time goes: the gated
trial-division scan is memory-bound, not compute-bound. It reads ~9.4 cycles per
factor-base prime while streaming 32 bytes per prime across four separate arrays
(`FactorBaseEntry`, `pinv`, `root1`, `root2`). Packing prime, roots and weight
into one 16-byte record would cut that to two streams and ~24 bytes and is the
largest identified remaining win at 256 bits, where the scan is ~11% of runtime.
It matters more on the small-L2 targets this crate aims at than on this host.

### Bounded Pollard–Brent stage, and a corrected premise

A bounded, cancellable Pollard–Brent stage over `Natural` now runs between the
perfect-power test and SIQS at every size. There was previously no trial division
and no rho above 2^64 on that path, even though a generic `pollard_rho` existed
unused elsewhere in the crate.

The brief expected this to beat SIQS outright from 65 to 100 bits. It does not,
and shipping it that way was a large regression. Measured on balanced corpus
semiprimes (release, single-threaded, seconds — rho with the brief's suggested
16 M-iteration budget, against SIQS alone): 70-bit 0.03 / 0.03, 80-bit **0.56 /
0.03**, 90-bit **2.16 / 0.01**. Rho costs `O(sqrt p)` in the smallest factor
while SIQS at those sizes is already trivial.

So the stage is budgeted rather than gated on bit length, at roughly 1% of the
estimated sieve cost for the input's tier — 1 024 iterations up to 128 bits,
~131 k at 224, ~328 k at 256, measured at 0.7–1.5% of total wall time. That
covers factors to about 2^26 at 192 bits and 2^34 at 256, above the 10^4
trial-division bound and below the 2^64 machine-word path. Where it pays is
unbalanced inputs, which SIQS is worst at: the corpus entry
`13695626177198106295200293487798368178679518660650179392786377544541`
(224 bits, smallest factor 11 624 449) now splits in 0.01 s against about 5 s of
sieving. The budget is the total across all polynomial constants tried; it was
per-constant at first, which made the stage cost 8× its nominal budget — 27 s of
a 64 s 256-bit run — while reporting the same number.

### Documentation and naming

- All eight `SPEC §x.y` citations in `src/` resolved to a wrong section or to
  nothing (`SPEC.md` has sections 1–17; they cited §19.3, §20, §21.1, §15.3,
  §12.5, §12.6, §6.11). All are repointed.
- The comment citing `CLAUDE-AUDIT.md`, a file absent from the crate, is gone
  with the blocked-sieve kernel it documented.
- `SPEC.md` §7.4 and `README.md` described byte scores, resieving and
  double-large-prime combination that the shipped engine does not do; both now
  match the code, including the threshold derivation.
- `qs::parameters`' comment claiming a smaller optimum above 224 bits than the
  table it documents is replaced with the measurements above.
- `smallfactor::pollard_brent` claimed `n` must be odd while handling even `n`.
- `sieve_root_pair` claimed an overflow bound from a hardcoded minimum prime
  that a tuning knob could invalidate; the bound is now computed and the comment
  describes what the code does.
- `legendre_u32` computes a Jacobi symbol, which equals the Legendre symbol only
  for an odd prime modulus. Every caller passes one; the precondition is now
  documented and `debug_assert`ed, and both symbols have direct tests against the
  Euler criterion — neither had any coverage.
- `tonelli_shanks_u32` short-circuits `p ≡ 3 (mod 4)` to `n^((p+1)/4)`, so the
  majority of calls never run the named algorithm. Documented, and its one
  assertion — `assert_eq!(tonelli_shanks_u32(10, 13), Some(7).or(Some(6)))`,
  which `Option::or` collapses to `== Some(7)` — is replaced by an explicit
  membership check plus exhaustive coverage of both branches.
- `filtered_dependencies` said "singleton-row elimination"; it eliminates rows of
  weight 1 through 6 with Markowitz-style pivot selection.
- The 64-dependency cap was justified by "what block solvers conventionally
  return"; this crate has no block solver, so the real reason is stated.
- `PrimalityConfig::rounds` accepts up to 2³²−1 while the witness table has 32
  entries, so rounds beyond 32 repeat witnesses for the cost of a full modexp.
  Documented.
- `ResourceLimitKind::PolynomialBatches`, `ProgressUnit::Polynomials` and
  `FactorConfig`'s doc all attributed SIQS to counters that only ever describe
  the reference `x² − N` path.

Addendum B.5 item 5 asked for the sweep to be extended to `web/*.js` and
`tools/*.mjs`, which it had not covered. Checked every algorithm-naming
identifier there — `pollardBrent`, `millerRabinWitness`, `strongLucasSelfridge`,
`jacobi`, `modPow`, `integerRoot`, `perfectPower`, `trialDivide`, `randomPrime`,
`rsaNumber`, `siqsParallel`, `MR_BASES`, `SMALL_PRIMES`. All implement what they
claim; `pollardBrent` in particular is genuine Brent (`r`-doubling epochs,
batched GCD over runs of ≤128, and the `g == n` backtrack replaying from `ys`),
matching the Rust side. Two comment defects found and fixed: `randomOdd`'s
derivation stated its own bound as `0.75·2^(bits-1)` when forcing the top two
bits gives `0.75·2^bits` (the conclusion it draws is right), and `randomPrime`
still described primality as "the same deterministic-then-strong Miller-Rabin as
isPrime" after `isPrime` became Baillie-PSW above 2^64.

One substantive browser defect came out of that sweep: `factorize` spent a 2^21
Pollard-Brent budget on anything below 84 bits, on the same premise the Rust side
had. Measured in node (BigInt, single-threaded), 2^21 against 2^15: an 80-bit
balanced semiprime 825 ms vs 44 ms, an 85-bit one 724 ms vs 44 ms, while the
unbalanced 127-bit case splits in 0.3 ms either way — and the sieve handles those
sizes in milliseconds. That was up to 825 ms of blocked main thread for work the
workers do faster. The bit-length special case is gone and the budget is a
uniform 2^15.

`Montgomery`, `BlockLanczos`, `extended_gcd`, `prepare_siqs`'s SIQS-claiming
names, `SparseBinaryMatrix::provenance`, `MatrixSolver` and the always-zero job
metrics are untouched here: resolving them removes or renames public items, so
they belong to 0.3.0.

### Attempted or deliberately not attempted, and still open

- **Per-prime `pinv` for the per-family reductions.** Not done. Lemire's fast
  remainder is exact only for a 32-bit dividend, and these reductions are a
  multi-limb `Natural` modulo a 32-bit prime. Precomputing `2^64 mod p` and
  `2^128 mod p` per prime to replace `rem_u64` was worked through and costs about
  the same number of hardware divides, while adding 8 bytes per prime to a loop
  that is already memory-bound. The binary xgcd part of that item did land.
- **`record`'s linear `find`** over the survivor's power list is unchanged. The
  list holds roughly 15 entries, so this is very likely noise; it was not
  measured and is not claimed either way.
- **The browser coordinator Worker (§2.11a) is unmeasured.** The change is
  clearly right — the main thread no longer blocks for the serial solve — but
  there is no browser in this environment, so no before/after number is claimed.
  Its supporting number, the ~8 s serial term, comes from the brief's published
  scaling fit, not from a measurement taken here.
- **No small-L2 re-measurement (§2.12).** The bucket-sieving and blocked-kernel
  negative results are re-confirmed only on a large-L3 host (71.5 MiB shared,
  four threads), which is precisely the configuration the brief warns those
  results are overfit to. The conclusion should be treated as provisional for
  mobile and Wasm targets until someone re-runs it on one.
- **§2.11b is a partial**: the `BTreeSet` filtering structures are now sorted
  `Vec`s, which removes the tree overhead, but not the flat CSR with in-place
  compaction the brief asked for. `f2_filter` at 256 bits moved 0.258 s → 0.225 s.
- **§2.11d is a partial**: back-substitution's parity dot product is unrolled
  four lanes wide but still scalar; it does not use `xor_wasm_simd`. Not measured
  in isolation.
- Acceptance criteria not met, stated plainly: §2.1's ≥10× per-survivor
  reduction (structurally unreachable here — see above), §2.3's ≥10% at 224 and
  256 bits (≈4% and ≈2% of sieve time), and §2.4's order-of-magnitude drop in
  partial-relation memory (2.2×, from 263 024 retained partials to 117 878).

## 0.2.0 — 2026-07-25

- Replaced the broad implementation-facing Rust API with a documented,
  high-level factorization surface.
- Made SIQS factor bases and relations, sparse-matrix kernels, scheduler
  sessions, worker packets, primality policy, and limb mutation crate-private.
- Encapsulated `FactorConfig`; supported tuning now uses builder methods for
  parallelism and progress cadence.
- Replaced `Parallelism::Exact` with the nonzero
  `Parallelism::Threads`/`Parallelism::threads` interface.
- Made progress snapshots read-only and added documented accessors.
- Clarified `PrimeFactors` cardinality with `distinct_len`, `total_len`, and
  `expanded`; removed direct map extraction.
- Added cooperative cancellation to the native SIQS engine.
- Enabled `deny(missing_docs)` for the complete public Rust API.
- Kept the decimal-string C ABI and opaque result ownership model unchanged.
- Replaced the aspirational implementation specification and historical
  performance audit with documentation of the shipped 0.2 architecture,
  verified results, and remaining work.
- Added complete crates.io metadata and an explicit publish allowlist containing
  the Rust/C/Wasm sources, production browser frontend, release tooling,
  licenses, and supporting documentation.
