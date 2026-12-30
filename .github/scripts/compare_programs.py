"""Compares the size and compute units of the naclac programs of two builds.

Prints a Markdown table of every measure, appends it to the job summary, and
exits with an error when any measure differs or exists on one side only.
`show-example` prints the measures of one build, with nothing to compare.

    compare_programs.py bench <previous.json> <current.json>
    compare_programs.py examples <previous directory> <current directory>
    compare_programs.py show-example <directory>

A bench report is the harness's results.json. An examples directory holds the
built `.so` files and the `cu.md` of `naclac profile --output`.
"""

import json
import os
import pathlib
import re
import sys


def bench_measures(path):
    with open(path, encoding="utf-8") as report:
        implementations = json.load(report)["implementations"]
    measures = {}
    for entry in implementations:
        if entry["framework"] != "naclac":
            continue
        measures[(entry["key"], "size in bytes")] = entry["so_size_bytes"]
        for instruction, units in entry["compute_units"].items():
            measures[(entry["key"], f"{instruction} CU")] = units
    return measures


def example_measures(directory):
    directory = pathlib.Path(directory)
    measures = {}
    for program in sorted(directory.glob("*.so")):
        measures[(program.stem, "size in bytes")] = program.stat().st_size
    if not measures:
        sys.exit(f"{directory} has no .so file.")
    program = None
    units_rows = 0
    for line in (directory / "cu.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            program = line[3:]
        row = re.fullmatch(r"\| `([^`]+)` \| (.+) \|", line)
        if not row:
            continue
        cells = [int(cell.replace(",", "")) for cell in row[2].split(" | ")]
        for label, value in zip(["calls", "min CU", "avg CU", "max CU"], cells, strict=True):
            measures[(program, f"{row[1]} {label}")] = value
        units_rows += 1
    if not units_rows:
        sys.exit(f"{directory / 'cu.md'} has no compute-unit row.")
    return measures


def publish(table):
    print(table)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as output:
            output.write(table + "\n")


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "show-example":
        lines = ["| Program | Measure | Now |", "|---|---|---|"]
        for (program, measure), value in example_measures(sys.argv[2]).items():
            lines.append(f"| {program} | {measure} | {value} |")
        publish("\n".join(lines))
        return

    loaders = {"bench": bench_measures, "examples": example_measures}
    if len(sys.argv) != 4 or sys.argv[1] not in loaders:
        sys.exit(
            "Usage: compare_programs.py bench|examples <previous> <current>\n"
            "       compare_programs.py show-example <directory>"
        )
    load = loaders[sys.argv[1]]
    previous, current = load(sys.argv[2]), load(sys.argv[3])
    if not previous or not current:
        sys.exit("There is nothing to compare: one side has no naclac program.")

    lines = ["| Program | Measure | Previous | Now | Change |", "|---|---|---|---|---|"]
    changed = 0
    for key in dict.fromkeys([*previous, *current]):
        was, now = previous.get(key), current.get(key)
        if was is None or now is None:
            change = "added" if was is None else "removed"
        else:
            change = f"{now - was:+}"
        changed += was != now
        lines.append(
            f"| {key[0]} | {key[1]} | {'-' if was is None else was} "
            f"| {'-' if now is None else now} | {change} |"
        )

    verdict = f"{changed} of {len(lines) - 2} measures changed."
    publish("\n".join([verdict, "", *lines]))
    if changed:
        print(f"::error::{verdict} Check whether the change is intended.")
        sys.exit(1)


if __name__ == "__main__":
    main()
