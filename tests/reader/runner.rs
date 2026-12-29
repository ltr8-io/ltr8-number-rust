//! The suite's own runner, in place of the test harness: it runs every test, or none. A filter,
//! `--skip`, `--exact`, `--ignored` and `--include-ignored` would run fewer tests than the suite
//! holds and pass, so each fails the run before any test starts.

use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::adapter::Adapter;
use super::run::panic_words;

/// A test of the suite: its name and what it runs.
#[derive(Clone, Copy)]
pub struct Test {
    pub name: &'static str,
    pub run: Run,
}

/// A test of the hub, given the port's adapter, or a test of the reader alone.
#[derive(Clone, Copy)]
pub enum Run {
    Hub(fn(fn() -> Adapter)),
    Own(fn()),
}

/// What the runner was asked.
#[derive(Debug, PartialEq, Eq)]
pub struct Asked {
    pub threads: usize,
    pub list: bool,
    pub quiet: bool,
}

/// The arguments read, or why the run refuses them: any that would run fewer tests.
pub fn asked(args: &[String]) -> Result<Asked, String> {
    let mut out = Asked {
        threads: std::thread::available_parallelism().map_or(1, |n| n.get()),
        list: false,
        quiet: false,
    };
    if let Some(n) = std::env::var("RUST_TEST_THREADS")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        out.threads = n;
    }
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (name, value) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        let mut value_of = |name: &str| -> Result<String, String> {
            match &value {
                Some(value) => Ok(value.clone()),
                None => rest
                    .next()
                    .cloned()
                    .ok_or_else(|| format!("{name} wants a value")),
            }
        };
        match name {
            "--test-threads" => {
                out.threads = value_of(name)?
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("--test-threads wants a number above 0")?;
            }
            "--color" | "--format" | "-Z" | "--report-time" => {
                if name != "--report-time" {
                    value_of(name)?;
                }
            }
            "--nocapture" | "--no-capture" | "--show-output" | "--test" | "--bench" => {}
            // Taken, and the tests run in their own order: no test holds anything of the order.
            "--shuffle" => {}
            "--shuffle-seed" => {
                value_of(name)?;
            }
            "-q" | "--quiet" => out.quiet = true,
            "--list" => out.list = true,
            other => {
                return Err(format!(
                    "this suite runs whole, and {other} would run fewer of its tests: run it with \
                     no filter and no --skip, --exact, --ignored or --include-ignored"
                ));
            }
        }
    }
    Ok(out)
}

/// Runs every test, on as many threads as asked, and exits with the harness's codes: 0 where all
/// pass, 101 where any fails or the arguments are refused.
pub fn main(tests: &[Test], adapter: fn() -> Adapter) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let asked = match asked(&args) {
        Ok(asked) => asked,
        Err(why) => {
            eprintln!("error: {why}");
            std::process::exit(101);
        }
    };
    if asked.list {
        for test in tests {
            println!("{}: test", test.name);
        }
        println!("\n{} tests, 0 benchmarks", tests.len());
        return;
    }
    let failed = run_all(tests, adapter, asked.threads, asked.quiet);
    if !failed.is_empty() {
        std::process::exit(101);
    }
}

/// Runs the tests and answers the names of those that failed.
pub fn run_all(
    tests: &[Test],
    adapter: fn() -> Adapter,
    threads: usize,
    quiet: bool,
) -> Vec<String> {
    let started = Instant::now();
    println!("\nrunning {} tests", tests.len());
    let next = AtomicUsize::new(0);
    let failed: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let out = Mutex::new(std::io::stdout());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(tests.len()).max(1) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst);
                    let Some(test) = tests.get(at) else {
                        break;
                    };
                    let began = Instant::now();
                    let answer = catch_unwind(AssertUnwindSafe(|| match test.run {
                        Run::Hub(run) => run(adapter),
                        Run::Own(run) => run(),
                    }));
                    let took = began.elapsed().as_secs_f64();
                    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
                    match answer {
                        Ok(()) => {
                            if !quiet {
                                let _ = writeln!(out, "test {} ... ok <{took:.3}s>", test.name);
                            }
                        }
                        Err(payload) => {
                            let _ = writeln!(out, "test {} ... FAILED <{took:.3}s>", test.name);
                            let _ = out.flush();
                            failed
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push((test.name.to_string(), panic_words(payload.as_ref())));
                        }
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_else(|e| e.into_inner());
    if !failed.is_empty() {
        println!("\nfailures:\n");
        for (name, words) in &failed {
            println!("---- {name} ----\n{words}\n");
        }
        println!("failures:");
        for (name, _) in &failed {
            println!("    {name}");
        }
    }
    println!(
        "\ntest result: {}. {} passed; {} failed; 0 ignored; 0 measured; 0 filtered out; \
         finished in {:.2}s\n",
        if failed.is_empty() { "ok" } else { "FAILED" },
        tests.len() - failed.len(),
        failed.len(),
        started.elapsed().as_secs_f64()
    );
    failed.into_iter().map(|(name, _)| name).collect()
}
