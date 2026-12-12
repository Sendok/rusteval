import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
import judge_scorecard


class JudgeScorecardTests(unittest.TestCase):
    def setUp(self):
        self.payload = {
            "schema_version": 1,
            "rows": [
                {"id": "private-item-a", "rubric": "relevance", "gold": "pass", "prediction": "pass"},
                {"id": "b", "rubric": "relevance", "gold": "pass", "prediction": "fail"},
                {"id": "c", "rubric": "relevance", "gold": "fail", "prediction": "pass"},
                {"id": "d", "rubric": "relevance", "gold": "fail", "prediction": "fail"},
                {"id": "e", "rubric": "relevance", "gold": "pass", "prediction": "ambiguous"},
                {"id": "f", "rubric": "relevance", "gold": "fail", "prediction": "ambiguous"},
            ],
        }

    def test_confusion_agreement_coverage_and_binary_metrics(self):
        result = judge_scorecard.score_payload(self.payload)
        overall = result["overall"]
        self.assertEqual(overall["n"], 6)
        self.assertEqual(overall["exact_agreement"], 2 / 6)
        self.assertEqual(overall["prediction_coverage"], 4 / 6)
        self.assertEqual(overall["binary_pass"]["precision"], 0.5)
        self.assertEqual(overall["binary_pass"]["recall"], 1 / 3)
        self.assertAlmostEqual(overall["cohen_kappa_unweighted"], 0.0)
        self.assertEqual(overall["confusion_matrix"]["pass"], {"pass": 1, "fail": 1, "ambiguous": 1})
        self.assertEqual(overall["confusion_matrix"]["fail"], {"pass": 1, "fail": 1, "ambiguous": 1})
        self.assertEqual(
            result["limitations"]["confidence_interval_assumption"],
            "independent representative items",
        )
        self.assertNotIn("private-item-a", str(result))

    def test_rejects_duplicate_ids_unknown_labels_and_empty_rows(self):
        duplicate = {**self.payload, "rows": self.payload["rows"] + [self.payload["rows"][0]]}
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(duplicate)
        unknown = {**self.payload, "rows": [{**self.payload["rows"][0], "prediction": "maybe"}]}
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(unknown)
        empty_stratum = {
            "schema_version": 1,
            "rows": [{"id": "x", "rubric": "", "gold": "pass", "prediction": "pass"}],
        }
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(empty_stratum)
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload({"schema_version": 1, "rows": []})

    def test_rejects_unknown_keys_and_missing_prediction(self):
        extra = {**self.payload, "prompt": "must not accept payloads"}
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(extra)
        missing = {"schema_version": 1, "rows": [{"id": "x", "rubric": "r", "gold": "pass"}]}
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(missing)

    def test_rejects_unbounded_freeform_identifiers(self):
        unsafe = {
            "schema_version": 1,
            "rows": [{"id": "person@example.test", "rubric": "policy", "gold": "pass", "prediction": "pass"}],
        }
        with self.assertRaises(ValueError):
            judge_scorecard.score_payload(unsafe)

    def test_perfect_single_class_reports_undefined_kappa_as_null(self):
        payload = {
            "schema_version": 1,
            "rows": [
                {"id": "one", "rubric": "policy", "gold": "pass", "prediction": "pass"},
                {"id": "two", "rubric": "policy", "gold": "pass", "prediction": "pass"},
            ],
        }
        metrics = judge_scorecard.score_payload(payload)["overall"]
        self.assertEqual(metrics["exact_agreement"], 1.0)
        self.assertAlmostEqual(metrics["exact_agreement_wilson_95"][0], 0.3423802275, places=7)
        self.assertEqual(metrics["exact_agreement_wilson_95"][1], 1.0)
        self.assertIsNone(metrics["cohen_kappa_unweighted"])
        self.assertIsNone(metrics["macro_f1_three_class"])


if __name__ == "__main__":
    unittest.main()
