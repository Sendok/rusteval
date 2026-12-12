import json
import sys
import subprocess
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
import benchmark_offline


class OfflineBenchmarkTests(unittest.TestCase):
    def test_workload_is_deterministic_and_uses_repeats_for_bounded_size(self):
        first = benchmark_offline.build_suite(17, 4)
        second = benchmark_offline.build_suite(17, 4)
        self.assertEqual(first, second)
        self.assertEqual(first["execution"]["repetitions"], 17)
        self.assertEqual(first["targets"], [{"id": "fixture", "kind": "fixture"}])
        self.assertEqual(len(first["cases"]), 1)
        self.assertEqual(len(first["cases"][0]["assertions"]), 1)
        self.assertEqual(first["execution"]["concurrency"], 4)
        self.assertEqual(benchmark_offline.planned_attempts(first), 17)

    def test_full_benchmark_is_exactly_ten_thousand_bounded_attempts(self):
        suite = benchmark_offline.build_suite(10_000, 4)
        self.assertEqual(len(suite["cases"]), 100)
        self.assertEqual(suite["execution"]["repetitions"], 100)
        self.assertEqual(benchmark_offline.planned_attempts(suite), 10_000)

    def test_rejects_attempts_outside_engine_bound(self):
        with self.assertRaises(ValueError):
            benchmark_offline.build_suite(0, 1)
        with self.assertRaises(ValueError):
            benchmark_offline.build_suite(10_001, 1)

    def test_result_validation_requires_exact_passing_fixture_run(self):
        valid = {
            "gate": {"status": "PASS"},
            "counts": {"planned": 17, "pass": 17, "fail": 0, "error": 0, "skip": 0},
        }
        self.assertEqual(benchmark_offline.validate_report(valid, 17), valid["counts"])
        invalid = {
            "gate": {"status": "PASS"},
            "counts": {"planned": 17, "pass": 16, "fail": 0, "error": 0, "skip": 1},
        }
        with self.assertRaises(ValueError):
            benchmark_offline.validate_report(invalid, 17)

    def test_percentile_uses_nearest_rank(self):
        self.assertEqual(benchmark_offline.percentile([1, 2, 3, 4, 5], 0.95), 5)

    def test_prd_reference_comparison_stays_disabled_while_profile_is_underspecified(self):
        machine = benchmark_offline.machine_info()
        self.assertFalse(machine["reference_machine"]["profile_fully_specified"])
        self.assertFalse(machine["comparable_to_reference"])

    def test_runner_uses_argument_vector_and_validates_cli_report(self):
        def fake_process(args, **kwargs):
            self.assertNotIn("shell", kwargs)
            self.assertEqual(args[1:3], ["run", "--config"])
            suite = json.loads(Path(args[3]).read_text(encoding="utf-8"))
            self.assertEqual(benchmark_offline.planned_attempts(suite), 17)
            output_dir = Path(args[5])
            output_dir.mkdir()
            report = {
                "gate": {"status": "PASS"},
                "counts": {"planned": 17, "pass": 17, "fail": 0, "error": 0, "skip": 0},
            }
            (output_dir / "synthetic-run.json").write_text(json.dumps(report), encoding="utf-8")
            return subprocess.CompletedProcess(args, 0, stdout="Gate PASS", stderr="")

        elapsed, counts = benchmark_offline._run_once(Path("rusteval"), 17, 4, fake_process)
        self.assertGreaterEqual(elapsed, 0)
        self.assertEqual(counts["pass"], 17)

    def test_runner_rejects_cli_failure(self):
        def failing_process(args, **kwargs):
            return subprocess.CompletedProcess(args, 2, stdout="", stderr="invalid")

        with self.assertRaises(RuntimeError):
            benchmark_offline._run_once(Path("rusteval"), 1, 1, failing_process)


if __name__ == "__main__":
    unittest.main()
