#!/usr/bin/env python3
"""Check the isolated demo's public contract and report bounded local timings."""

import argparse
import concurrent.futures
import hashlib
import http.client
import json
import math
from pathlib import Path
import subprocess
import time


LOT = "MN-CU-2026-0001"
VOIDED_LOT = "MN-CU-2026-0002"

def revision_path(lot):
    return f"/api/v1/public/passport/{lot}/pdf-revisions"
FIXTURES = Path(__file__).resolve().parents[1] / "backend/api-gateway/fixtures/demo-reports"
MAX_BODY = 16 * 1024


def get_json(port, path):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    try:
        connection.request("GET", path)
        response = connection.getresponse()
        if response.status != 200:
            raise RuntimeError(f"{path}: HTTP {response.status}")
        body = response.read(MAX_BODY + 1)
        if len(body) > MAX_BODY:
            raise RuntimeError(f"{path}: response exceeds {MAX_BODY} bytes")
        return json.loads(body)
    finally:
        connection.close()


def wait_for_api(process, port):
    end = time.monotonic() + 15
    while time.monotonic() < end:
        if process.poll() is not None:
            raise RuntimeError(f"local demo exited with code {process.returncode}")
        try:
            get_json(port, "/healthz")
            return
        except OSError:
            time.sleep(0.2)
    raise RuntimeError("local demo did not start within 15 seconds")


def expected_history(voided, lot=LOT):
    return {
        "lotCode": lot,
        "truncated": False,
        "items": [
            {
                "revision": revision,
                "sha256": hashlib.sha256((FIXTURES / f"assay-rev{revision}-syn.pdf").read_bytes()).hexdigest(),
                "state": state,
            }
            for revision, state in [(2, "VOID" if voided else "VERIFIED"), (1, "SUPERSEDED")]
        ],
    }


def check_history(port, expected):
    start = time.perf_counter_ns()
    if get_json(port, revision_path(expected["lotCode"])) != expected:
        raise RuntimeError("unexpected PDF history or public response fields")
    return (time.perf_counter_ns() - start) / 1_000_000


def run_case(binary, port, voided, samples, workers):
    # Minimal child environment: do not pass provider credentials or DATABASE_URL.
    env = {
        "APP_MODE": "demo",
        "API_BIND": f"127.0.0.1:{port}",
        "MINERAPROOF_DEMO_VOIDED": "1" if voided else "0",
    }
    with subprocess.Popen([str(binary)], env=env) as process:
        try:
            wait_for_api(process, port)
            if get_json(port, "/readyz") != {
                "status": "ready",
                "service": "mineraproof-api-gateway",
                "mode": "synthetic",
                "database": "not_required",
            }:
                raise RuntimeError("local demo did not report synthetic readiness")
            expected = expected_history(voided)
            check_history(port, expected)
            check_history(port, expected_history(True, VOIDED_LOT))
            with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
                latencies = sorted(pool.map(lambda _: check_history(port, expected), range(samples)))
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
    if process.returncode != 0:
        raise RuntimeError(f"demo did not shut down cleanly: exit {process.returncode}")
    return {
        "mode": "voided" if voided else "current",
        "requests": len(latencies),
        "parallelism": workers,
        "p95_ms": round(latencies[math.ceil(len(latencies) * 0.95) - 1], 2),
        "max_ms": round(latencies[-1], 2),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--port", type=int, default=18693)
    parser.add_argument("--samples", type=int, choices=range(1, 101), default=24, metavar="1..100")
    parser.add_argument("--workers", type=int, choices=range(1, 9), default=4, metavar="1..8")
    args = parser.parse_args()
    if not 1024 <= args.port <= 65535 or args.workers > args.samples:
        parser.error("use a non-privileged port and workers <= samples")
    results = [
        run_case(args.binary.resolve(), args.port, voided, args.samples, args.workers)
        for voided in (False, True)
    ]
    print(json.dumps({"scope": "loopback synthetic demo only, not a production benchmark", "results": results}))


if __name__ == "__main__":
    main()
