# D2 judge scorecard input and metrics

The local `scripts/judge_scorecard.py` utility accepts UTF-8 JSON up to 8 MiB:

```json
{
  "schema_version": 1,
  "rows": [
    {"id": "synthetic-001", "rubric": "policy", "gold": "pass", "prediction": "ambiguous"}
  ]
}
```

The example row is illustrative, not a human label or judge evaluation. Each row must contain exactly `id`, `rubric`, `gold`, and `prediction`. IDs must be unique and contain only letters, numbers, dot, underscore, or hyphen. `gold` is the adjudicated reference label; `prediction` is the judge decision. Labels are `pass`, `fail`, or `ambiguous`. Rubric IDs allow per-rubric slices. Do not include prompts, completions, quotes, user identifiers, model names, or secrets.

The report includes a three-class confusion matrix, exact agreement, unweighted Cohen's kappa, a Wilson 95% interval for exact agreement, judge decision coverage (fraction not marked ambiguous), accuracy on decisive predictions, pass precision/recall/F1, macro-F1, and the same metrics by rubric. Undefined denominators are `null`; three-class macro-F1 is `null` if any class has no support or predictions. The interval assumes independent, representative items; it is descriptive and does not correct for annotator bias, rubric ambiguity, dataset shift, repeated examples, or leakage. A small or synthetic set is not evidence of judge quality.

The command writes aggregate-only JSON to stdout, or creates a new file with `--output` (it refuses to overwrite). Invalid input exits 2 and emits a generic diagnostic without echoing input values. No network or model calls are made.

```sh
python3 scripts/judge_scorecard.py /path/to/adjudicated-labels.json --output target/d2/judge-scorecard.json
```

No human-adjudicated corpus is currently included. Synthetic unit fixtures validate arithmetic and input rejection only.
