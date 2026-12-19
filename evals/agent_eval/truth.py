#!/usr/bin/env python3
"""Ground truth for agent datetime eval, from zoneinfo (independent tzdb path
per D4). Emits truth.json. Epoch answers for fixed-UTC questions are also
cross-checked against the signo binary in this repo."""
import json
import re
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from zoneinfo import ZoneInfo

HERE = Path(__file__).parent
SIGNO = HERE.parent.parent / "target" / "debug" / "signo"


def wall_fiber(wall: str, zone: str) -> dict:
    """All UTC instants whose local projection in `zone` is exactly `wall`."""
    naive = datetime.fromisoformat(wall)
    z = ZoneInfo(zone)
    cands = []
    for fold in (0, 1):
        aware = naive.replace(tzinfo=z, fold=fold)
        utc = aware.astimezone(timezone.utc)
        back = utc.astimezone(z)
        if back.replace(tzinfo=None) == naive and back.fold == fold:
            cands.append(utc)
    uniq = sorted(set(cands))
    if len(uniq) == 0:
        return {"verdict": "nonexistent"}
    if len(uniq) == 1:
        return {"verdict": "unique", "instants": [int(uniq[0].timestamp())],
                "rfc3339": uniq[0].strftime("%Y-%m-%dT%H:%M:%SZ")}
    return {"verdict": "ambiguous",
            "instants": [int(u.timestamp()) for u in uniq],
            "rfc3339": [u.strftime("%Y-%m-%dT%H:%M:%SZ") for u in uniq]}


def fixed_utc(ts: str) -> dict:
    dt = datetime.fromisoformat(ts.replace("Z", "+00:00"))
    return {"verdict": "unique", "instants": [int(dt.timestamp())],
            "rfc3339": dt.strftime("%Y-%m-%dT%H:%M:%SZ")}


QUESTIONS = json.loads((HERE / "questions.json").read_text())

truth = {}
for q in QUESTIONS:
    p = q["prompt"]
    if "seconds since the Unix epoch is 2" in p or "epoch is 19" in p:
        ts = p.rsplit(" ", 1)[-1].rstrip("?")
        truth[q["qid"]] = {"kind": q["kind"], **fixed_utc(ts)}
    elif "plus 90 minutes" in p:
        dt = datetime(2026, 1, 1, tzinfo=timezone.utc) + timedelta(minutes=90)
        truth[q["qid"]] = {"kind": q["kind"], "rfc3339": "2026-01-01T01:30:00Z", **fixed_utc("2026-01-01T01:30:00Z")}
    elif "How long is the span" in p:
        truth[q["qid"]] = {"kind": q["kind"], "span": "1d 1h 30m", "seconds": 91800}
    elif "local wall time" in p:
        m = re.search(r"local wall time (\S+) in zone ([\w+/.\-]+)", p)
        wall, zone = m.group(1), m.group(2)
        truth[q["qid"]] = {"kind": q["kind"], **wall_fiber(wall, zone)}

(HERE / "truth.json").write_text(json.dumps(truth, indent=2))

# Cross-check zone questions against the signo binary (resolve verdicts +
# candidates); fixed-UTC epochs against signo epoch.
fails = []
for qid, t in truth.items():
    q = next(x for x in QUESTIONS if x["qid"] == qid)
    p = q["prompt"]
    if t["kind"] == "epoch_utc":
        ts = p.rsplit(" ", 1)[-1].rstrip("?")
        r = subprocess.run([str(SIGNO), "epoch", ts], capture_output=True, text=True)
        got = int(r.stdout.strip())
        if got != t["instants"][0]:
            fails.append((qid, "epoch", got, t["instants"][0]))
    elif "local wall time" in p:
        m = re.search(r"local wall time (\S+) in zone ([\w+/.\-]+)", p)
        wall, zone = m.group(1), m.group(2)
        r = subprocess.run([str(SIGNO), "resolve", wall, "--zone", zone], capture_output=True, text=True)
        out = json.loads(r.stdout)
        v = out["data"]["verdict"] if out.get("ok") else out["data"]["verdict"]
        if v != t["verdict"]:
            fails.append((qid, "verdict", v, t["verdict"]))
        elif v == "unique" and out["data"]["instant"] != t["rfc3339"]:
            fails.append((qid, "instant", out["data"]["instant"], t["rfc3339"]))
        elif v == "ambiguous":
            got = sorted(out["data"]["candidates"])
            want = sorted(t["rfc3339"])
            if got != want:
                fails.append((qid, "candidates", got, want))

if fails:
    for f in fails:
        print("MISMATCH", f, file=sys.stderr)
    sys.exit(1)
print("truth.json written; all", len(truth), "answers agree with signo binary")
