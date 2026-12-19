//! `naclac profile`: runs each program's Rust tests and reports the compute
//! units its instructions used. Everything it needs is checked before the first
//! test runs, and nothing in the recorded data is guessed: a record it cannot
//! read exactly is an error that names the record.

use {
    crate::{
        cargo_progress,
        commands::{programs, workspace},
        ui,
    },
    colored::Colorize,
    naclac_idl::Idl,
    std::{
        fs,
        io::Read,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        thread,
        time::Instant,
    },
};

/// A program to profile: where its tests are sent, and what its
/// instructions are called, both from its own IDL.
struct Target {
    name: String,
    address: String,
    /// Instruction name and discriminator.
    instructions: Vec<(String, Vec<u8>)>,
}

fn load_target(idl_dir: &Path, name: &str) -> Target {
    let path = idl_dir.join(format!("{name}.json"));
    let json = fs::read_to_string(&path).unwrap_or_else(|e| {
        ui::error(format!(
            "Cannot read the IDL of '{name}' at {}: {e}. Run `naclac build` first (a program \
             that does not depend on naclac-lang has no IDL and cannot be profiled).",
            path.display()
        ))
    });
    let idl: Idl = serde_json::from_str(&json).unwrap_or_else(|e| {
        ui::error(format!(
            "The IDL of '{name}' at {} is not valid: {e}. Run `naclac build` to regenerate it.",
            path.display()
        ))
    });
    Target {
        name: name.to_string(),
        address: idl.address,
        instructions: idl
            .instructions
            .into_iter()
            .map(|ix| (ix.name, ix.discriminator))
            .collect(),
    }
}

fn clear_profile_file(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => ui::error(format!(
            "Cannot delete the old profile data {}: {e}",
            path.display()
        )),
    }
}

/// One program invocation in a transaction's logs.
struct Call {
    program: String,
    depth: usize,
    consumed: Option<u64>,
}

fn close_call(
    open: &mut Vec<usize>,
    calls: &[Call],
    program: &str,
    line: &str,
) -> Result<(), String> {
    let Some(index) = open.pop() else {
        return Err(format!(
            "log line `{line}` ends a program that never started"
        ));
    };
    if calls[index].program != program {
        return Err(format!(
            "log line `{line}` ends {program} while {} is the program running",
            calls[index].program
        ));
    }
    Ok(())
}

/// The program invocations a transaction's logs show, in order, with the
/// compute units each reported. Lines that are not about an invocation
/// (`Program log:`, `Program data:`, `Program return:`, anything else) carry
/// no invocation and are skipped.
fn parse_calls(logs: &[String]) -> Result<Vec<Call>, String> {
    let mut calls: Vec<Call> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for line in logs {
        if line.starts_with("Program log:")
            || line.starts_with("Program data:")
            || line.starts_with("Program return:")
        {
            continue;
        }
        let Some(rest) = line.strip_prefix("Program ") else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let (Some(program), Some(event)) = (words.next(), words.next()) else {
            continue;
        };
        match event {
            "invoke" => {
                let depth = words
                    .next()
                    .and_then(|word| word.strip_prefix('['))
                    .and_then(|word| word.strip_suffix(']'))
                    .and_then(|word| word.parse::<usize>().ok())
                    .ok_or_else(|| format!("unreadable log line `{line}`"))?;
                if depth != open.len() + 1 {
                    return Err(format!(
                        "log line `{line}` starts a program at depth {depth} while {} program(s) \
                         are running",
                        open.len()
                    ));
                }
                open.push(calls.len());
                calls.push(Call {
                    program: program.to_string(),
                    depth,
                    consumed: None,
                });
            }
            "consumed" => {
                let units = words
                    .next()
                    .and_then(|word| word.parse::<u64>().ok())
                    .ok_or_else(|| format!("unreadable log line `{line}`"))?;
                let Some(&index) = open.last() else {
                    return Err(format!(
                        "log line `{line}` reports a program that is not running"
                    ));
                };
                if calls[index].program != program {
                    return Err(format!(
                        "log line `{line}` reports {program} while {} is the program running",
                        calls[index].program
                    ));
                }
                calls[index].consumed = Some(units);
            }
            "success" => close_call(&mut open, &calls, program, line)?,
            failed if failed.starts_with("failed") => close_call(&mut open, &calls, program, line)?,
            _ => {}
        }
    }
    if !open.is_empty() {
        return Err(
            "the logs end while a program is still running; long logs are cut off at the \
             runtime's log limit"
                .to_string(),
        );
    }
    Ok(calls)
}

/// A recorded transaction: its instructions (program, data) and its logs.
struct Record {
    instructions: Vec<(String, Vec<u8>)>,
    logs: Vec<String>,
}

fn parse_record(line: &str) -> Result<Record, String> {
    let value: serde_json::Value =
        serde_json::from_str(line).map_err(|e| format!("not valid JSON: {e}"))?;
    let instructions = value
        .get("instructions")
        .and_then(|v| v.as_array())
        .ok_or("the record has no `instructions` list")?
        .iter()
        .map(|ix| -> Result<(String, Vec<u8>), String> {
            let program = ix
                .get("program_id")
                .and_then(|v| v.as_str())
                .ok_or("an instruction has no `program_id`")?;
            let data = ix
                .get("data")
                .and_then(|v| v.as_str())
                .ok_or("an instruction has no `data`")?;
            let data = hex::decode(data)
                .map_err(|e| format!("an instruction's `data` is not hex: {e}"))?;
            Ok((program.to_string(), data))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let logs = value
        .get("logs")
        .and_then(|v| v.as_array())
        .ok_or("the record has no `logs` list")?
        .iter()
        .map(|log| -> Result<String, String> {
            Ok(log
                .as_str()
                .ok_or("a log entry is not a string")?
                .to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Record { instructions, logs })
}

/// The name of the instruction whose discriminator starts `data`, among the
/// program's own.
fn instruction_name(
    instructions: &[(String, Vec<u8>)],
    data: &[u8],
    program: &str,
) -> Result<String, String> {
    let matches: Vec<&str> = instructions
        .iter()
        .filter(|(_, discriminator)| !discriminator.is_empty() && data.starts_with(discriminator))
        .map(|(name, _)| name.as_str())
        .collect();
    match matches.as_slice() {
        [name] => Ok((*name).to_string()),
        [] => Err(format!(
            "an instruction's data starts with {} which matches no instruction in the IDL of \
             '{program}'; the IDL is out of date, run `naclac build`",
            hex::encode(&data[..data.len().min(8)])
        )),
        _ => Err(format!(
            "an instruction's data starts with {} which matches several instructions in the \
             IDL of '{program}': {}",
            hex::encode(&data[..data.len().min(8)]),
            matches.join(", ")
        )),
    }
}

/// The compute units of each of `target`'s instructions in one transaction,
/// named by its own IDL.
fn profile_record(record: &Record, target: &Target) -> Result<Vec<(String, u64)>, String> {
    let calls = parse_calls(&record.logs)?;
    let top: Vec<&Call> = calls.iter().filter(|call| call.depth == 1).collect();
    if top.len() != record.instructions.len() {
        return Err(format!(
            "the transaction has {} instruction(s) but its logs show {} top-level program \
             invocation(s)",
            record.instructions.len(),
            top.len()
        ));
    }
    let mut rows = Vec::new();
    for (index, ((program, data), call)) in record.instructions.iter().zip(&top).enumerate() {
        if &call.program != program {
            return Err(format!(
                "instruction {index} is for {program} but the logs show {}",
                call.program
            ));
        }
        if program != &target.address {
            continue;
        }
        let units = call.consumed.ok_or_else(|| {
            format!("no compute-unit line in the logs for instruction {index} of {program}")
        })?;
        rows.push((
            instruction_name(&target.instructions, data, &target.name)?,
            units,
        ));
    }
    Ok(rows)
}

fn no_transactions(target: &Target) -> String {
    format!(
        "No transaction to '{}' was recorded. Its tests must send transactions through \
         naclac-client's provider.",
        target.name
    )
}

/// Every instruction of `target` the tests recorded. The provider creates the
/// file on the first transaction it records, so a missing file means the tests
/// sent none through it.
fn read_profile(path: &Path, target: &Target) -> Result<Vec<(String, u64)>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(no_transactions(target)),
        Err(e) => {
            return Err(format!(
                "Cannot read the profile data {}: {e}",
                path.display()
            ))
        }
    };
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = |e: String| format!("{}:{}: {e}", path.display(), index + 1);
        let record = parse_record(line).map_err(at)?;
        rows.extend(profile_record(&record, target).map_err(at)?);
    }
    Ok(rows)
}

pub fn execute(requested: &[String], run_order: bool, output: Option<&str>) {
    let workspace_root = workspace::root();
    let config = workspace::config(&workspace_root);
    let names = programs::select(&programs::listed(&config), requested);
    let test_script = workspace::rust_test_script(&config);

    let idl_dir = naclac_client_gen::idl_dir(&workspace_root);
    let targets: Vec<Target> = names
        .iter()
        .map(|name| load_target(&idl_dir, name))
        .collect();

    let profile_file: PathBuf =
        naclac_client_gen::artifacts_dir(&workspace_root).join("naclac_profile.jsonl");
    clear_profile_file(&profile_file);

    let started = Instant::now();
    ui::header(
        "profile",
        format!(
            "{} program{}",
            targets.len(),
            if targets.len() == 1 { "" } else { "s" }
        ),
    );

    let mut all_reports: Vec<(String, Vec<(String, u64)>)> = Vec::new();

    for target in &targets {
        clear_profile_file(&profile_file);

        let mut script = test_script.clone();
        if let Some(idx) = script.find(" -- ") {
            script.insert_str(idx, &format!(" --package {}", target.name));
        } else {
            script = format!("{} --package {}", script, target.name);
        }

        ui::section(&target.name, ui::short(&target.address));
        let step = ui::Step::start("Running tests and recording compute units");

        let shell = if cfg!(target_os = "windows") {
            "cmd"
        } else {
            "sh"
        };
        let shell_flag = if cfg!(target_os = "windows") {
            "/C"
        } else {
            "-c"
        };

        let mut child = match Command::new(shell)
            .arg(shell_flag)
            .arg(&script)
            .current_dir(&workspace_root)
            .env("NACLAC_PROFILE_FILE", &profile_file)
            .envs(cargo_progress::ENV)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => step.fail(format!("Failed to execute test runner: {e}")),
        };

        let (Some(mut stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            step.fail("Cannot read the output of the test runner.");
        };

        let stdout_thread = thread::spawn(move || {
            let mut buffer = String::new();
            stdout.read_to_string(&mut buffer).map(|_| buffer)
        });

        let mut captured_stderr = String::new();
        let read = cargo_progress::read_updates(stderr, |line| {
            if let Some(progress) = cargo_progress::parse_progress(line) {
                step.set_message(format!(
                    "Running tests  {}",
                    cargo_progress::render(&progress)
                ));
                return;
            }
            captured_stderr.push_str(line);
            captured_stderr.push('\n');
        });

        if let Err(e) = read {
            step.fail(format!("Cannot read the output of the test runner: {e}"));
        }
        let status = match child.wait() {
            Ok(s) => s,
            Err(e) => step.fail(format!("Failed to wait on test execution: {e}")),
        };
        let stdout_str = match stdout_thread.join() {
            Ok(Ok(text)) => text,
            Ok(Err(e)) => step.fail(format!("Cannot read the output of the test runner: {e}")),
            Err(_) => step.fail("Reading the output of the test runner stopped unexpectedly."),
        };

        if !status.success() {
            step.failed("tests failed");
            if !stdout_str.is_empty() {
                ui::info(stdout_str);
            }
            if !captured_stderr.is_empty() {
                ui::info(captured_stderr);
            }
            std::process::exit(1);
        }

        let rows = match read_profile(&profile_file, target) {
            Ok(rows) => rows,
            Err(e) => step.fail(e),
        };
        if rows.is_empty() {
            step.fail(no_transactions(target));
        }
        step.done("profile recorded");
        all_reports.push((target.name.clone(), rows));
    }
    ui::end_section();

    clear_profile_file(&profile_file);

    for (prog_name, report_data) in &all_reports {
        print_final_summary(prog_name, report_data, run_order);
    }
    ui::end_section();

    if let Some(path) = output {
        fs::write(path, render_markdown(&all_reports, run_order))
            .unwrap_or_else(|e| ui::error(format!("Cannot write the profile report {path}: {e}")));
        ui::kv("report", path);
    }

    ui::milestone(format!(
        "Compute unit profiling complete · {}",
        ui::format_duration(started.elapsed())
    ));
}

/// The Markdown report of `naclac profile --output`: one table per program,
/// a row per instruction with its calls and min/avg/max compute units, in the
/// order of `print_final_summary`.
fn render_markdown(reports: &[(String, Vec<(String, u64)>)], run_order: bool) -> String {
    let mut text = String::from("# Compute units\n");
    for (program, data) in reports {
        let mut rows = summarize(data);
        if !run_order {
            rows.sort_by_key(|row| row.max);
        }
        text.push_str(&format!(
            "\n## {program}\n\n| Instruction | Calls | Min | Avg | Max |\n| :--- | ---: | ---: | ---: | ---: |\n"
        ));
        for row in &rows {
            text.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                row.name,
                group_digits(row.calls as u64),
                group_digits(row.min),
                group_digits(row.avg),
                group_digits(row.max),
            ));
        }
    }
    text
}

const BAR_WIDTH: usize = 16;

/// One instruction's compute units across every call the tests made to it.
#[derive(Debug, PartialEq)]
struct Summary {
    name: String,
    calls: usize,
    min: u64,
    avg: u64,
    max: u64,
}

/// Groups `data` by instruction name, in the order each instruction first
/// ran. `avg` is the mean rounded to the nearest unit.
fn summarize(data: &[(String, u64)]) -> Vec<Summary> {
    let mut grouped: Vec<(Summary, u128)> = Vec::new();
    for (name, units) in data {
        let units = *units;
        match grouped.iter_mut().find(|(row, _)| &row.name == name) {
            Some((row, total)) => {
                row.calls += 1;
                row.min = row.min.min(units);
                row.max = row.max.max(units);
                *total += u128::from(units);
            }
            None => grouped.push((
                Summary {
                    name: name.clone(),
                    calls: 1,
                    min: units,
                    avg: units,
                    max: units,
                },
                u128::from(units),
            )),
        }
    }
    grouped
        .into_iter()
        .map(|(mut row, total)| {
            let calls = row.calls as u128;
            row.avg = ((total + calls / 2) / calls) as u64;
            row
        })
        .collect()
}

/// `n` with a comma between each group of three digits.
fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Prints one program's table: a row per instruction with its calls and
/// min/avg/max compute units, and a bar of its max relative to the table's
/// highest max. Column widths come from the data, never from the terminal.
fn print_final_summary(program: &str, data: &[(String, u64)], run_order: bool) {
    let mut rows = summarize(data);
    if !run_order {
        rows.sort_by_key(|row| row.max);
    }
    ui::section(
        program,
        format!(
            "compute units · {} instruction{} · {} call{}",
            rows.len(),
            if rows.len() == 1 { "" } else { "s" },
            data.len(),
            if data.len() == 1 { "" } else { "s" }
        ),
    );
    let table_max = rows.iter().fold(0, |top, row| top.max(row.max));

    let cells: Vec<[String; 4]> = rows
        .iter()
        .map(|row| {
            [
                group_digits(row.calls as u64),
                group_digits(row.min),
                group_digits(row.avg),
                group_digits(row.max),
            ]
        })
        .collect();
    let headers = ["calls", "min", "avg", "max"];
    let name_width = rows.iter().fold("instruction".len(), |width, row| {
        width.max(row.name.chars().count())
    });
    let widths: [usize; 4] = std::array::from_fn(|col| {
        cells
            .iter()
            .fold(headers[col].len(), |width, row| width.max(row[col].len()))
    });

    ui::info(
        format!(
            "{:<name_width$}  {:>w0$}  {:>w1$}  {:>w2$}  {:>w3$}",
            "instruction",
            headers[0],
            headers[1],
            headers[2],
            headers[3],
            w0 = widths[0],
            w1 = widths[1],
            w2 = widths[2],
            w3 = widths[3],
        )
        .dimmed(),
    );
    for (row, cell) in rows.iter().zip(&cells) {
        let name = format!("{:<name_width$}", row.name).bold();
        let calls = format!("{:>w$}", cell[0], w = widths[0]).dimmed();
        let min = format!("{:>w$}", cell[1], w = widths[1]).dimmed();
        let avg = format!("{:>w$}", cell[2], w = widths[2]);
        let max = format!("{:>w$}", cell[3], w = widths[3]).bold();
        let bar = ui::bar(row.max as usize, table_max as usize, BAR_WIDTH);
        ui::info(format!("{name}  {calls}  {min}  {avg}  {max}  {bar}"));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        group_digits, instruction_name, parse_calls, parse_record, profile_record, summarize,
        Summary, Target,
    };

    #[test]
    fn calls_are_grouped_by_instruction_in_first_run_order() {
        let data: Vec<(String, u64)> = [("take", 10), ("make", 7), ("take", 11), ("take", 30)]
            .iter()
            .map(|(name, units)| (name.to_string(), *units))
            .collect();
        let row = |name: &str, calls, min, avg, max| Summary {
            name: name.to_string(),
            calls,
            min,
            avg,
            max,
        };
        assert_eq!(
            summarize(&data),
            [row("take", 3, 10, 17, 30), row("make", 1, 7, 7, 7)]
        );
    }

    #[test]
    fn the_average_rounds_to_the_nearest_unit() {
        let data = vec![("a".to_string(), 1), ("a".to_string(), 2)];
        assert_eq!(summarize(&data)[0].avg, 2);
        let data = vec![
            ("a".to_string(), 1),
            ("a".to_string(), 1),
            ("a".to_string(), 2),
        ];
        assert_eq!(summarize(&data)[0].avg, 1);
    }

    #[test]
    fn digits_are_grouped_in_threes() {
        assert_eq!(group_digits(0), "0");
        assert_eq!(group_digits(999), "999");
        assert_eq!(group_digits(1_000), "1,000");
        assert_eq!(group_digits(1_400_000), "1,400,000");
        assert_eq!(group_digits(u64::MAX), "18,446,744,073,709,551,615");
    }

    fn logs(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    fn target() -> Target {
        Target {
            name: "escrow".to_string(),
            address: "Prog".to_string(),
            instructions: vec![
                ("make".to_string(), vec![0]),
                ("take".to_string(), vec![2, 7]),
            ],
        }
    }

    #[test]
    fn calls_come_out_in_order_with_their_own_units() {
        let calls = parse_calls(&logs(&[
            "Program Prog invoke [1]",
            "Program log: Program Other invoke [1]",
            "Program Inner invoke [2]",
            "Program Inner consumed 105 of 190000 compute units",
            "Program Inner success",
            "Program Prog consumed 3591 of 200000 compute units",
            "Program Prog success",
        ]))
        .unwrap();
        let shown: Vec<(&str, usize, Option<u64>)> = calls
            .iter()
            .map(|call| (call.program.as_str(), call.depth, call.consumed))
            .collect();
        assert_eq!(shown, [("Prog", 1, Some(3591)), ("Inner", 2, Some(105))]);
    }

    #[test]
    fn logs_that_end_inside_a_program_are_an_error() {
        let error = parse_calls(&logs(&["Program Prog invoke [1]", "Log truncated"]))
            .err()
            .unwrap();
        assert!(error.contains("log limit"), "{error}");
    }

    #[test]
    fn a_depth_that_does_not_follow_the_running_programs_is_an_error() {
        let error = parse_calls(&logs(&["Program Prog invoke [2]"]))
            .err()
            .unwrap();
        assert!(error.contains("depth 2"), "{error}");
    }

    #[test]
    fn a_consumed_line_for_another_program_is_an_error() {
        let error = parse_calls(&logs(&[
            "Program Prog invoke [1]",
            "Program Other consumed 5 of 9 compute units",
        ]))
        .err()
        .unwrap();
        assert!(error.contains("Other"), "{error}");
    }

    #[test]
    fn an_instruction_is_named_by_its_own_discriminator_only() {
        let target = target();
        assert_eq!(
            instruction_name(&target.instructions, &[2, 7, 9], "escrow").unwrap(),
            "take"
        );
        let unknown = instruction_name(&target.instructions, &[9, 9], "escrow")
            .err()
            .unwrap();
        assert!(unknown.contains("naclac build"), "{unknown}");
    }

    #[test]
    fn a_transaction_gives_each_target_instruction_its_own_units() {
        let record = parse_record(
            r#"{"instructions":[{"program_id":"System","data":"00"},{"program_id":"Prog","data":"00"},{"program_id":"Prog","data":"0207"}],
                "logs":["Program System invoke [1]","Program System success",
                        "Program Prog invoke [1]","Program Prog consumed 100 of 200 compute units","Program Prog success",
                        "Program Prog invoke [1]","Program Prog consumed 250 of 200 compute units","Program Prog success"]}"#,
        )
        .unwrap();
        let rows = profile_record(&record, &target()).unwrap();
        assert_eq!(rows, [("make".to_string(), 100), ("take".to_string(), 250)]);
    }

    #[test]
    fn a_target_instruction_without_a_units_line_is_an_error() {
        let record = parse_record(
            r#"{"instructions":[{"program_id":"Prog","data":"00"}],
                "logs":["Program Prog invoke [1]","Program Prog success"]}"#,
        )
        .unwrap();
        let error = profile_record(&record, &target()).err().unwrap();
        assert!(error.contains("no compute-unit line"), "{error}");
    }

    #[test]
    fn a_record_whose_logs_and_instructions_disagree_is_an_error() {
        let record = parse_record(
            r#"{"instructions":[{"program_id":"Prog","data":"00"},{"program_id":"Prog","data":"00"}],
                "logs":["Program Prog invoke [1]","Program Prog consumed 1 of 2 compute units","Program Prog success"]}"#,
        )
        .unwrap();
        let error = profile_record(&record, &target()).err().unwrap();
        assert!(error.contains("2 instruction(s)"), "{error}");
    }

    #[test]
    fn a_record_missing_a_field_is_an_error() {
        assert!(parse_record(r#"{"logs":[]}"#).is_err());
        assert!(parse_record(r#"{"instructions":[],"logs":[1]}"#).is_err());
        assert!(parse_record("not json").is_err());
    }
}
