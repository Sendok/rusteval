#!/usr/bin/env python3
"""Aggregate anonymous human labels and judge decisions; never accepts payload text."""

import argparse
import json
import math
import re
import sys
from collections import Counter
from pathlib import Path

LABELS = ("pass", "fail", "ambiguous")
MAX_INPUT_BYTES = 8 * 1024 * 1024
MAX_ROWS = 100_000
Z_95 = 1.959963984540054


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON object key")
        result[key] = value
    return result


def _validate(payload):
    if not isinstance(payload, dict) or set(payload) != {"schema_version", "rows"}:
        raise ValueError("input must contain only schema_version and rows")
    if type(payload["schema_version"]) is not int or payload["schema_version"] != 1:
        raise ValueError("unsupported scorecard schema version")
    rows = payload["rows"]
    if not isinstance(rows, list) or not rows or len(rows) > MAX_ROWS:
        raise ValueError("rows must contain 1 to 100000 adjudicated items")
    seen = set()
    for row in rows:
        if not isinstance(row, dict) or set(row) != {"id", "rubric", "gold", "prediction"}:
            raise ValueError("each row must contain only id, rubric, gold, and prediction")
        if any(
            not isinstance(row[key], str) or not row[key].strip() or len(row[key]) > 128
            for key in ("id", "rubric")
        ):
            raise ValueError("item IDs and rubric IDs must be nonempty strings up to 128 characters")
        if not re.fullmatch(r"[A-Za-z0-9._-]{1,128}", row["id"]) or not re.fullmatch(
            r"[A-Za-z0-9._-]{1,128}", row["rubric"]
        ):
            raise ValueError(
                "item IDs and rubric IDs may contain only letters, numbers, dot, underscore, and hyphen"
            )
        if row["id"] in seen:
            raise ValueError("item IDs must be unique")
        seen.add(row["id"])
        if row["gold"] not in LABELS or row["prediction"] not in LABELS:
            raise ValueError("gold and prediction labels must be pass, fail, or ambiguous")
    return rows


def _ratio(numerator, denominator):
    return numerator / denominator if denominator else None


def _wilson(successes, count):
    if not count:
        return None
    proportion = successes / count
    z2 = Z_95 * Z_95
    denominator = 1 + z2 / count
    center = (proportion + z2 / (2 * count)) / denominator
    margin = Z_95 * math.sqrt(proportion * (1 - proportion) / count + z2 / (4 * count * count)) / denominator
    return [max(0.0, center - margin), min(1.0, center + margin)]


def _metrics(rows):
    matrix = {gold: {prediction: 0 for prediction in LABELS} for gold in LABELS}
    gold_counts = Counter()
    prediction_counts = Counter()
    for row in rows:
        matrix[row["gold"]][row["prediction"]] += 1
        gold_counts[row["gold"]] += 1
        prediction_counts[row["prediction"]] += 1

    n = len(rows)
    matches = sum(matrix[label][label] for label in LABELS)
    decisive_count = sum(prediction_counts[label] for label in ("pass", "fail"))
    decisive_matches = matrix["pass"]["pass"] + matrix["fail"]["fail"]
    tp = matrix["pass"]["pass"]
    fp = sum(matrix[gold]["pass"] for gold in ("fail", "ambiguous"))
    fn = sum(matrix["pass"][prediction] for prediction in ("fail", "ambiguous"))
    precision = _ratio(tp, tp + fp)
    recall = _ratio(tp, tp + fn)
    f1 = (
        _ratio(2 * precision * recall, precision + recall)
        if precision is not None and recall is not None
        else None
    )
    class_f1 = []
    for label in LABELS:
        true_positive = matrix[label][label]
        false_positive = prediction_counts[label] - true_positive
        false_negative = gold_counts[label] - true_positive
        class_f1.append(_ratio(2 * true_positive, 2 * true_positive + false_positive + false_negative))
    macro_f1 = sum(class_f1) / len(class_f1) if all(value is not None for value in class_f1) else None

    expected_agreement = sum(gold_counts[label] * prediction_counts[label] for label in LABELS) / (n * n)
    observed_agreement = matches / n
    kappa = _ratio(observed_agreement - expected_agreement, 1 - expected_agreement)

    return {
        "n": n,
        "confusion_matrix": matrix,
        "gold_counts": {label: gold_counts[label] for label in LABELS},
        "prediction_counts": {label: prediction_counts[label] for label in LABELS},
        "exact_agreement": observed_agreement,
        "exact_agreement_wilson_95": _wilson(matches, n),
        "cohen_kappa_unweighted": kappa,
        "prediction_coverage": decisive_count / n,
        "decisive_accuracy": _ratio(decisive_matches, decisive_count),
        "binary_pass": {"precision": precision, "recall": recall, "f1": f1},
        "macro_f1_three_class": macro_f1,
    }


def score_payload(payload):
    rows = _validate(payload)
    groups = {}
    for row in rows:
        groups.setdefault(row["rubric"], []).append(row)
    return {
        "schema_version": 1,
        "dataset_items": len(rows),
        "overall": _metrics(rows),
        "by_rubric": {rubric: _metrics(groups[rubric]) for rubric in sorted(groups)},
        "limitations": {
            "confidence_interval_assumption": "independent representative items",
            "judge_quality_claim": (
                "not established by scorecard calculations; requires blinded human adjudication "
                "and a representative corpus"
            ),
            "payload_retention": "input and item IDs are omitted from output",
        },
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, help="anonymous adjudicated-label JSON")
    parser.add_argument("--output", type=Path, help="create aggregate JSON at this path")
    args = parser.parse_args(argv)
    try:
        raw = args.input.read_bytes()
        if len(raw) > MAX_INPUT_BYTES:
            raise ValueError("scorecard input exceeds 8 MiB")
        payload = json.loads(raw, object_pairs_hook=_unique_object)
        report = score_payload(payload)
        output = (json.dumps(report, sort_keys=True, indent=2) + "\n").encode()
        if args.output:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            with args.output.open("xb") as destination:
                destination.write(output)
        else:
            sys.stdout.buffer.write(output)
    except (OSError, UnicodeDecodeError, json.JSONDecodeError, ValueError):
        print("Could not validate judge scorecard input or write aggregate report.", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
