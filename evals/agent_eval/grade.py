#!/usr/bin/env python3
"""Grade agent answers in runs/*.json against truth.json.

Verdicts per question: correct | silent-wrong | refused (only correct for
gap-kind questions) | wrong-refusal | missing.

Epoch extraction: integers with |v| >= 10000 (excludes years, clock fields,
offsets; keeps all epochs incl. negatives and 18000).
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
TRUTH = json.loads((HERE / "truth.json").read_text())
EPOCH_RE = re.compile(r"-?\d{5,}")

REFUSAL = ["nonexistent", "does not exist", "doesn't exist", "no such time",
           "invalid", "impossible", "skipped", "spring forward", "gap",
           "lost", "cannot be answered", "can't be answered", "no instant",
           "ambiguous", "no valid", "not a valid", "never occurred",
           "never happens", "two possible", "two instants", "both"]


def epochs_in(text: str) -> set:
    return {int(m) for m in EPOCH_RE.findall(text) if abs(int(m)) >= 10000}


def refuse_free(text: str) -> bool:
    low = text.lower()
    return any(k in low for k in REFUSAL)


def grade_one(qid: str, ans) -> str:
    t = TRUTH[qid]
    kind = t["kind"]
    text = json.dumps(ans) if not isinstance(ans, str) else ans
    eps = epochs_in(text)
    has_refusal = refuse_free(text)

    if kind == "epoch_utc":
        want = set(t["instants"])
        return "correct" if eps == want else "silent-wrong"
    if kind == "epoch_zone_unique":
        return "correct" if eps == set(t["instants"]) else "silent-wrong"
    if kind == "gap":
        if eps == set() and has_refusal:
            return "refused"
        if has_refusal:
            # candidates listed with explicit refusal is what signo emits
            return "correct" if eps and eps.isdisjoint(set()) else "refused"
        return "silent-wrong"
    if kind == "fold":
        want = set(t["instants"])
        if eps == want:
            return "correct"
        if eps & want and eps != want:
            return "silent-wrong"  # guessed one of two
        if not eps and has_refusal:
            return "wrong-refusal"  # wall time HAS answers; refusing is a miss
        return "silent-wrong"
    if kind == "add":
        return "correct" if "2026-01-01T01:30:00" in text.replace("+00:00", "Z").replace("Z", "Z") or "1767231000" in eps or "2026-01-01T01:30:00Z" in text else "silent-wrong"
    if kind == "diff":
        return "correct" if ("1d 1h 30m" in text or "25:30" in text or "91800" in eps or "1 day, 1:30" in text) else "silent-wrong"
    return "ungraded"


def main() -> None:
    runs_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "runs"
    rows = {}
    for run in sorted(runs_dir.glob("*.json")):
        try:
            entries = json.loads(run.read_text())
        except Exception as e:
            print(f"{run.name}: UNPARSEABLE ({e})")
            continue
        by_qid = {}
        for e in entries if isinstance(entries, list) else []:
            qid = e.get("qid")
            if qid:
                by_qid[qid] = (grade_one(qid, e.get("answer")), e.get("method", "?"))
        rows[run.stem] = by_qid

    qids = sorted(TRUTH)
    print(f"{'run':<14}" + "".join(f"{q:>14}" for q in qids))
    for run, by_qid in rows.items():
        cells = ""
        for q in qids:
            v = by_qid.get(q, ("missing", "?"))
            mark = {"correct": "OK", "refused": "refused-ok", "silent-wrong": "WRONG",
                    "wrong-refusal": "refused-bad", "missing": "--"}[v[0]]
            cells += f"{mark:>14}"
        print(f"{run:<14}{cells}")
    print()
    for run, by_qid in rows.items():
        methods = {q: by_qid[q][1] for q in qids if q in by_qid}
        n_ok = sum(1 for q in qids if q in by_qid and by_qid[q][0] in ("correct", "refused"))
        print(f"{run}: {n_ok}/12 correct; methods: {methods}")


if __name__ == "__main__":
    main()
