#[cfg(target_arch = "wasm32")]
compile_error!("the qs-factor CLI is unavailable on wasm32 targets");

use rusqsieve::{
    FactorConfig, Natural, Parallelism, ProgressAction, ProgressPhase, factor_with_progress,
};
use std::io::{self, IsTerminal, Read, Write};
use std::time::Instant;

#[derive(Clone, Copy, Eq, PartialEq)]
enum ProgressMode {
    Auto,
    Always,
    Never,
}

/// What to generate instead of factoring. Generation replaces the factorization entirely: nothing
/// is read from stdin, since there is no input to read.
#[cfg(feature = "rand")]
#[derive(Clone, Copy, Eq, PartialEq)]
enum Generate {
    Prime(usize),
    Rsa(usize),
}

struct Options {
    progress: ProgressMode,
    threads: Option<usize>,
    ecm: bool,
    #[cfg(feature = "rand")]
    generate: Option<Generate>,
}

/// The width the CLI generates at. Naming the type applies `Natural`'s default `PARTS_64`, which is
/// what `BITS` has to report — the generator's ceiling is the capacity, not a constant.
#[cfg(feature = "rand")]
type Wide = Natural;

fn main() {
    if let Err(error) = run() {
        eprintln!("qs-factor: {error}");
        std::process::exit(2)
    }
}

fn run() -> Result<(), String> {
    let started = Instant::now();
    let options = parse_options()?;
    #[cfg(feature = "rand")]
    if let Some(request) = options.generate {
        return generate(request, &options);
    }
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("cannot read stdin: {error}"))?;
    let input = text.trim();
    if input.is_empty() || input.bytes().any(|byte| !byte.is_ascii_digit()) {
        return Err("input must be exactly one unsigned decimal integer".into());
    }

    // Parse with the crate's public type first so CLI capacity and syntax stay
    // consistent with the library API. The SIQS engine has a deliberately
    // smaller practical bound than Natural's storage capacity.
    let natural: Natural = Natural::from_decimal(input).map_err(|error| error.to_string())?;
    if natural.is_zero() {
        return Err("zero has no prime factorization".into());
    }
    if natural.is_one() {
        return Ok(());
    }
    // Width alone is not a reason to refuse: the engine peels small factors first and only the
    // composite that reaches the quadratic sieve is range-limited. A wide input made of small
    // factors is ordinary work; a wide hard semiprime is rejected by the engine with a message
    // naming the composite's bit length.

    let show_progress = show_progress(&options);
    let thread_count = options.threads.unwrap_or_else(default_parallelism);

    if show_progress {
        eprintln!(
            "Factoring {}-bit input with {thread_count} worker{}",
            natural.bit_len(),
            if thread_count == 1 { "" } else { "s" }
        );
    }
    let parallelism = Parallelism::threads(thread_count)
        .ok_or_else(|| "thread count must be nonzero".to_string())?;
    let config = FactorConfig::default()
        .with_parallelism(parallelism)
        // Above the sieve ceiling the engine runs curves regardless; this switch is about the
        // range where SIQS would otherwise handle the composite on its own.
        .with_ecm(options.ecm)
        .with_tuning_overrides(
            env_parse("RUSQSIEVE_REL_PERCENT"),
            env_parse("RUSQSIEVE_SMALL_SKIP"),
            env_parse("RUSQSIEVE_THRESH_MARGIN"),
            env_parse("RUSQSIEVE_THRESH_ADJ"),
            env_parse("RUSQSIEVE_FB_BOUND"),
            env_parse("RUSQSIEVE_HALFW"),
            env_parse("RUSQSIEVE_LP_MULT"),
            env_parse("RUSQSIEVE_DLP_BOUND"),
            env_parse("RUSQSIEVE_RHO_ITERATIONS"),
            std::env::var_os("RUSQSIEVE_PROFILE").is_some(),
        );
    // Preprocessing reports no counter that moves, and above the sieve's range its Pollard-Brent
    // stage can now run for about a minute, so a line per progress interval would be several
    // hundred identical lines. Every tenth report is one line per second at the default 100 ms
    // interval.
    let mut preprocessing_reports = 0u64;
    let factors = factor_with_progress(natural.clone(), config, |snapshot| {
        if show_progress {
            let amount = snapshot.amount();
            match snapshot.phase() {
                ProgressPhase::Preprocessing => {
                    preprocessing_reports += 1;
                    if preprocessing_reports % 10 == 1 {
                        eprint!("\npreprocessing");
                    }
                }
                ProgressPhase::BuildingFactorBase => eprint!("\nbuilding factor base"),
                ProgressPhase::Sieving => match amount.total() {
                    rusqsieve::ProgressTotal::Exact(total)
                    | rusqsieve::ProgressTotal::Estimated(total) => eprint!(
                        "\nsieving: {}/~{} relations, {} workers",
                        amount.completed(),
                        total,
                        thread_count
                    ),
                    rusqsieve::ProgressTotal::Unknown => eprint!(
                        "\nsieving: {} relations, {} workers",
                        amount.completed(),
                        thread_count
                    ),
                    _ => eprint!(
                        "\nsieving: {} relations, {} workers",
                        amount.completed(),
                        thread_count
                    ),
                },
                ProgressPhase::LinearAlgebra => {
                    eprint!("\nlinear algebra: {} relations", amount.completed())
                }
                ProgressPhase::ExtractingFactor => eprint!("\nextracting factors"),
                _ => eprint!("\n{}", format!("{:?}", snapshot.phase()).to_lowercase()),
            }
            let _ = io::stderr().flush();
        }
        ProgressAction::Continue
    })
    .map_err(|error| format!("factor engine failed: {error}"))?;
    if show_progress {
        eprintln!();
    }

    // The engine checks its own result. Verify it once more through Natural
    // before exposing machine-readable output, so incomplete results never
    // look like a successful factorization.
    let mut verified_product = Natural::ONE;
    let mut rendered = Vec::with_capacity(factors.total_len());
    for value in factors.expanded() {
        let decimal = value.to_string();
        verified_product = verified_product
            .checked_mul(value)
            .ok_or_else(|| "factor product exceeded input capacity".to_string())?;
        rendered.push(decimal);
    }
    if verified_product != natural {
        return Err("factor engine returned an incomplete factorization".into());
    }

    let stdout = io::stdout();
    let mut output = stdout.lock();
    for factor in rendered {
        if let Err(error) = writeln!(output, "{factor}") {
            if error.kind() == io::ErrorKind::BrokenPipe {
                return Ok(());
            }
            return Err(format!("cannot write stdout: {error}"));
        }
    }

    if show_progress {
        eprintln!("elapsed: {:.3} s", started.elapsed().as_secs_f64());
    }
    Ok(())
}

fn show_progress(options: &Options) -> bool {
    options.progress == ProgressMode::Always
        || options.progress == ProgressMode::Auto && io::stderr().is_terminal()
}

/// Writes one result line, treating a closed pipe as the end of output rather than a failure.
///
/// `println!` panics on `EPIPE` — stdout is a `LineWriter`, so a trailing newline flushes
/// immediately and the error surfaces inside the macro rather than at exit. `qs-factor --gen-rsa
/// 512 | head -1` is an ordinary way to use this, and the factorization path above already exits 0
/// on a broken pipe; generation must not exit 101 with a panic message instead.
#[cfg(feature = "rand")]
fn emit(value: &Natural) -> Result<(), String> {
    let stdout = io::stdout();
    match writeln!(stdout.lock(), "{value}") {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(format!("cannot write stdout: {error}")),
    }
}

/// Writes generated values to stdout, one decimal per line, so `--gen-rsa BITS | qs-factor` is a
/// complete round trip. The two primes behind a modulus are diagnostics and go to stderr with
/// everything else that is not the answer, and only when progress is on — stdout stays exactly one
/// integer either way.
#[cfg(feature = "rand")]
fn generate(request: Generate, options: &Options) -> Result<(), String> {
    let announce = show_progress(options);
    match request {
        Generate::Prime(bits) => {
            let prime = Wide::random_prime(bits).map_err(|error| error.to_string())?;
            emit(&prime)?;
        }
        Generate::Rsa(bits) => {
            // Each half needs room for two *distinct* primes once the leading pair is padded, and
            // five bits is where that starts: the padding leaves {29, 31}. Below it every draw of
            // that width is the same value, and `p * p` is not an RSA modulus — a square root
            // factors it without any of this.
            const MIN_HALF_BITS: usize = 5;
            if bits < 2 * MIN_HALF_BITS {
                return Err(format!(
                    "--gen-rsa needs at least {} bits for two distinct prime halves",
                    2 * MIN_HALF_BITS
                ));
            }
            if bits > Wide::BITS {
                return Err(format!(
                    "--gen-rsa supports at most {} bits, the integer capacity",
                    Wide::BITS
                ));
            }
            // An odd width splits unevenly. Both leading bits of each half are set, so the product
            // is exactly `bits` wide for either split and the modulus needs no rejection loop.
            let (high, low) = (bits - bits / 2, bits / 2);
            let mut p = Wide::random_prime(high).map_err(|error| error.to_string())?;
            let mut q = Wide::random_prime(low).map_err(|error| error.to_string())?;
            // Only reachable at the narrowest widths, where the candidate set is a handful of
            // values. At 5 bits a collision is a coin flip, so the bound is generous rather than
            // tight; at any realistic width the loop never runs.
            let mut redraws = 0;
            while p == q {
                if redraws == 64 {
                    return Err(format!(
                        "could not draw two distinct {low}-bit primes; widen --gen-rsa"
                    ));
                }
                q = Wide::random_prime(low).map_err(|error| error.to_string())?;
                redraws += 1;
            }
            if p > q {
                core::mem::swap(&mut p, &mut q);
            }
            let modulus = p
                .checked_mul(&q)
                .ok_or_else(|| "modulus exceeded the integer capacity".to_string())?;
            emit(&modulus)?;
            if announce {
                eprintln!("p = {p}");
                eprintln!("q = {q}");
            }
        }
    }
    Ok(())
}

fn default_parallelism() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

fn env_parse<T: core::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

fn parse_options() -> Result<Options, String> {
    let mut progress = ProgressMode::Auto;
    let mut threads = None;
    let mut ecm = false;
    #[cfg(feature = "rand")]
    let mut generate = None;
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--progress" => {
                progress = match args.next().as_deref() {
                    Some("auto") => ProgressMode::Auto,
                    Some("always") => ProgressMode::Always,
                    Some("never") => ProgressMode::Never,
                    _ => return Err("--progress requires auto, always, or never".into()),
                }
            }
            "--threads" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--threads requires auto or a positive integer".to_string())?;
                threads = if value == "auto" {
                    None
                } else {
                    let count = value
                        .parse::<usize>()
                        .map_err(|_| "--threads requires auto or a positive integer".to_string())?;
                    if count == 0 {
                        return Err("--threads must be greater than zero".into());
                    }
                    Some(count)
                };
            }
            "--enable-ecm" => ecm = true,
            #[cfg(feature = "rand")]
            "--gen-prime" | "--gen-rsa" => {
                if generate.is_some() {
                    return Err("--gen-prime and --gen-rsa are mutually exclusive".into());
                }
                let value = args
                    .next()
                    .ok_or_else(|| format!("{argument} requires a bit count"))?;
                let bits = value
                    .parse::<usize>()
                    .map_err(|_| format!("{argument} requires a bit count, not {value:?}"))?;
                generate = Some(if argument == "--gen-prime" {
                    Generate::Prime(bits)
                } else {
                    Generate::Rsa(bits)
                });
            }
            "-h" | "--help" => {
                println!(
                    "Usage: qs-factor [OPTIONS]\n\
                     Reads one unsigned decimal integer from standard input.\n\n\
                     Options:\n  \
                       --progress auto|always|never\n  \
                       --threads auto|N\n  \
                       --enable-ecm\n  \
                       -h, --help"
                );
                // Generation reads no input, so it is a mode rather than an option; keep it in its
                // own block instead of implying it composes with the factoring flags.
                #[cfg(feature = "rand")]
                println!(
                    "\nGeneration modes (write to stdout, read no input):\n  \
                       --gen-prime BITS  a random prime of exactly BITS bits (2..={capacity})\n  \
                       --gen-rsa BITS    a random RSA modulus of exactly BITS bits: two\n                    \
                        distinct primes of about BITS/2 each (10..={capacity}).\n                    \
                        The primes go to stderr under --progress always.",
                    capacity = Wide::BITS
                );
                std::process::exit(0)
            }
            _ => return Err(format!("unknown argument: {argument}")),
        }
    }
    Ok(Options {
        progress,
        threads,
        ecm,
        #[cfg(feature = "rand")]
        generate,
    })
}
