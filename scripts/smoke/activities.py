#!/usr/bin/env python3
"""Run the Activities layout fixture against private debug server and app artifacts."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from isolation import server_configuration

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--server", required=True, type=Path)
parser.add_argument("--app", required=True, type=Path)
args = parser.parse_args()
server = args.server.resolve(strict=True)
client = (args.app / "Contents/MacOS/diary-client").resolve(strict=True)
for artifact in (server, client):
    if b"DIARY_ACTIVITIES_GUI_SMOKE" not in artifact.read_bytes():
        parser.error(f"Activities fixture build required: {artifact}")
root = Path(tempfile.mkdtemp(prefix="diary-activities-")).resolve()
print(f"Activities evidence: {root}", flush=True)
workspace, runtime, settings = (root / name for name in ("workspace", "runtime", "settings"))
for directory in (workspace, runtime, settings):
    directory.mkdir(mode=0o700)
config = root / "server.yaml"
config.write_text(
    server_configuration()
    + f"schema_version: 1\npaths:\n  entries_root: {workspace}\n  runtime_root: {runtime}\n"
)
config.chmod(0o600)
env = dict(os.environ, DIARY_ACTIVITIES_GUI_SMOKE="1", DIARY_ACTIVITIES_SMOKE_SETTINGS=str(settings))


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=8)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


with (root / "server.log").open("w") as server_log:
    process = subprocess.Popen([server, "--config", config], env=env, stdout=server_log, stderr=server_log)
    try:
        ready = None
        for _ in range(400):
            assert process.poll() is None, "isolated server exited"
            ready = next(
                (path for path in runtime.glob("*/discovery.json")
                 if json.loads(path.read_text())["pid"] == process.pid),
                None,
            )
            if ready:
                break
            time.sleep(0.05)
        assert ready, "isolated server readiness timed out"
        log_path = root / "gui.log"
        with log_path.open("w") as output:
            app = subprocess.Popen([client, "--connect", ready], env=env, stdout=output, stderr=output)
            try:
                assert app.wait(timeout=195) == 0, "fixture app returned an error"
            finally:
                stop(app)
        reports = [
            json.loads(line.partition("SMOKE activities_gui ")[2])
            for line in log_path.read_text().splitlines()
            if "SMOKE activities_gui " in line
        ]
        # WKWebView may wrap the JSON string from evaluateJavaScript in JSON quotes.
        reports = [json.loads(report) if isinstance(report, str) else report for report in reports]
        final = next((report for report in reversed(reports) if report), None)
        (root / "result.json").write_text(json.dumps(final, indent=2) + "\n")
        assert final and final["state"] == "passed", final
        print(json.dumps(final))
    finally:
        stop(process)
