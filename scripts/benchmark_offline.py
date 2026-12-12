#!/usr/bin/env python3
"""Run a generated offline fixture workload and record reproducible local timings."""

import argparse
import hashlib
import math
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

try:
    import resource
except ImportError:
    resource = None

MAX_ATTEMPTS = 10_000
MAX_CONFIG_BYTES = 1024 * 1024
REFERENCE_CPU_CORES = 4
REFERENCE_MEMORY_BYTES = 8 * 1024**3


def build_suite(attempts, concurrency):
    if type(attempts) is not int or not 1 <= attempts <= MAX_ATTEMPTS:
        raise ValueError("attempts must be within 1..10000")
    if type(concurrency) is not int or not 1 <= concurrency <= 64:
        raise ValueError("concurrency must be within 1..64")
    repetitions = min(attempts, 100)
    while attempts % repetitions:
        repetitions -= 1
    case_count = attempts // repetitions
    cases = [
        {
            "id": "case-{0}".format(index),
            "input": "synthetic benchmark input",
            "fixture_output": "BENCHMARK_OK",
            "assertions": [
                {"id": "exact-output", "type": "exact", "expected": "BENCHMARK_OK", "required": True}
            ],
        }
        for index in range(case_count)
    ]
    suite = {
        "schema_version": 1,
        "suite_id": "rusteval-offline-benchmark",
        "name": "Synthetic offline throughput workload",
        "targets": [{"id": "fixture", "kind": "fixture"}],
        "execution": {
            "concurrency": concurrency,
            "repetitions": repetitions,
            "timeout_ms": 5000,
            "max_retries": 0,
            "max_cost_microusd": 0,
            "strict_budget": True,
        },
        "quality_gate": {
            "minimum_pass_rate": 1.0,
            "minimum_coverage": 1.0,
            "block_critical_findings": True,
        },
        "cases": cases,
    }
    if len(json.dumps(suite, separators=(",", ":")).encode("utf-8")) > MAX_CONFIG_BYTES:
        raise ValueError("generated suite exceeds the engine's 1 MiB config limit")
    return suite


def planned_attempts(suite):
    return len(suite["cases"]) * len(suite["targets"]) * suite["execution"]["repetitions"]


def validate_report(report, expected_attempts):
    if not isinstance(report, dict) or report.get("gate", {}).get("status") != "PASS":
        raise ValueError("benchmark run did not pass its quality gate")
    counts = report.get("counts")
    expected = {"planned": expected_attempts, "pass": expected_attempts, "fail": 0, "error": 0, "skip": 0}
    if not isinstance(counts, dict) or any(
        type(counts.get(key)) is not int or counts[key] != value for key, value in expected.items()
    ):
        raise ValueError("benchmark run counts do not match the generated workload")
    return {key: counts[key] for key in expected}


def percentile(values, quantile):
    if not values or not 0 < quantile <= 1:
        raise ValueError("percentile requires values and a quantile in (0, 1]")
    ordered = sorted(values)
    rank = max(1, math.ceil(len(ordered) * quantile))
    return ordered[rank - 1]


def _run_once(binary, attempts, concurrency, process_runner=subprocess.run):
    suite = build_suite(attempts, concurrency)
    with tempfile.TemporaryDirectory(prefix="rusteval-benchmark-") as temp:
        root = Path(temp)
        config_path = root / "suite.json"
        output_dir = root / "reports"
        config_path.write_text(json.dumps(suite, separators=(",", ":")), encoding="utf-8")
        started = time.perf_counter()
        completed = process_runner(
            [str(binary), "run", "--config", str(config_path), "--output-dir", str(output_dir)],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
            text=True,
            timeout=300,
        )
        elapsed = time.perf_counter() - started
        if completed.returncode != 0:
            raise RuntimeError("rusteval fixture run failed with exit {0}".format(completed.returncode))
        reports = list(output_dir.glob("*.json"))
        if len(reports) != 1:
            raise RuntimeError("rusteval did not emit exactly one run report")
        report = json.loads(reports[0].read_text(encoding="utf-8"))
        counts = validate_report(report, attempts)
        return elapsed, counts


def _command_output(args):
    try:
        return subprocess.run(args, check=True, capture_output=True, text=True, timeout=5).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return None


def _working_tree_clean():
    status = _command_output(["git", "status", "--porcelain"])
    return status == ""


def _memory_bytes():
    if resource is None:
        return None
    try:
        value = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    except AttributeError:
        return None
    return int(value if platform.system() == "Darwin" else value * 1024)


def _sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def machine_info():
    memory = None
    if hasattr(os, "sysconf"):
        try:
            memory = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
        except (ValueError, OSError):
            pass
    model = (
        _command_output(["sysctl", "-n", "machdep.cpu.brand_string"])
        if platform.system() == "Darwin"
        else platform.processor() or None
    )
    cpus = os.cpu_count()
    # The PRD says "4-core" but does not pin CPU model, core interpretation,
    # affinity, or OS. Until that profile is approved, comparison is unavailable.
    comparable = False
    return {
        "os": platform.platform(),
        "architecture": platform.machine(),
        "cpu_model": model,
        "logical_cpus": cpus,
        "memory_bytes": memory,
        "reference_machine": {
            "cpu_cores": REFERENCE_CPU_CORES,
            "memory_bytes": REFERENCE_MEMORY_BYTES,
            "profile_fully_specified": False,
        },
        "comparable_to_reference": comparable,
    }


def run_benchmark(binary, attempts, concurrency, warmups, samples):
    binary = Path(binary).resolve(strict=True)
    if not binary.is_file():
        raise ValueError("binary must identify a file")
    build_suite(attempts, concurrency)
    if not 0 <= warmups <= 10 or not 1 <= samples <= 100:
        raise ValueError("warmups must be 0..10 and samples 1..100")
    for _ in range(warmups):
        _run_once(binary, attempts, concurrency)
    timings = []
    counts = None
    for _ in range(samples):
        elapsed, counts = _run_once(binary, attempts, concurrency)
        timings.append(elapsed)
    machine = machine_info()
    peak_rss = _memory_bytes()
    binary_digest = _sha256_file(binary)
    reference_comparable = machine["comparable_to_reference"] and peak_rss is not None
    p95 = percentile(timings, 0.95)
    rss_limit = 150 * 1024 * 1024
    return {
        "schema_version": 1,
        "captured_at": datetime.now(timezone.utc).isoformat(),
        "revision": _command_output(["git", "rev-parse", "HEAD"]),
        "working_tree_clean": _working_tree_clean(),
        "rustc": _command_output(["rustc", "--version"]),
        "cli_binary_sha256": binary_digest,
        "machine": machine,
        "workload": {
            "kind": "offline_fixture",
            "attempts": attempts,
            "assertions_per_attempt": 1,
            "total_assertions": attempts,
            "concurrency": concurrency,
            "warmups": warmups,
            "samples": samples,
            "counts": counts,
        },
        "timing_seconds": {"raw": timings, "median": statistics.median(timings), "p95_nearest_rank": p95},
        "peak_child_rss_bytes": peak_rss,
        "prd_targets": {
            "p95_seconds": 5.0,
            "peak_rss_bytes": rss_limit,
            "comparison_allowed": reference_comparable,
            "p95_pass": p95 < 5.0 if reference_comparable else None,
            "rss_pass": peak_rss < rss_limit if reference_comparable else None,
        },
        "limitations": [
            "Fixture throughput excludes provider inference and network time.",
            "Peak child RSS is the operating-system child-process high-water mark across measured runs.",
            "PRD reference profile is underspecified (CPU model/core interpretation/OS); target comparisons stay unavailable.",
        ],
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/rusteval"))
    parser.add_argument("--attempts", type=int, default=MAX_ATTEMPTS)
    parser.add_argument("--concurrency", type=int, default=4)
    parser.add_argument("--warmups", type=int, default=1)
    parser.add_argument("--samples", type=int, default=100)
    parser.add_argument("--output", type=Path, default=Path("target/d2/offline-benchmark.json"))
    args = parser.parse_args(argv)
    try:
        report = run_benchmark(args.binary, args.attempts, args.concurrency, args.warmups, args.samples)
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        print("Wrote local offline benchmark evidence to {0}".format(args.output))
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, json.JSONDecodeError):
        print("Offline benchmark failed; no result was accepted.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
