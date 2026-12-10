"""Run a command and report wall time and peak memory of its whole process tree.

    python bench/measure.py -- <command...>

Prints JSON: {"seconds", "peak_tree_rss_mb", "peak_single_rss_mb", "exit", "stderr"}.
peak_tree_rss_mb sums RSS of all live descendants, sampled every 10 ms. For
multi-process programs such as Chromium this counts shared pages (libraries,
shared memory) once per process, so it over-states the real total.
peak_tree_pss_mb (Linux only) sums PSS instead, which splits shared pages
between the processes that share them: the fairest "RAM actually used" number.
"""
import json
import subprocess
import sys
import tempfile
import time

import psutil

cmd = sys.argv[sys.argv.index('--') + 1:]
t0 = time.perf_counter()
# stderr goes to a file: a pipe nobody reads could fill up and stall the command.
err_file = tempfile.TemporaryFile()
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=err_file)
root = psutil.Process(proc.pid)
peak_tree = peak_single = peak_pss = 0
has_pss = sys.platform.startswith('linux')
while proc.poll() is None:
    try:
        procs = [root] + root.children(recursive=True)
    except psutil.NoSuchProcess:
        break
    total = pss = 0
    for p in procs:
        try:
            rss = p.memory_info().rss
            if has_pss:
                pss += p.memory_full_info().pss
        except psutil.Error:
            continue
        total += rss
        peak_single = max(peak_single, rss)
    peak_tree = max(peak_tree, total)
    peak_pss = max(peak_pss, pss)
    time.sleep(0.01)
proc.wait()
dt = time.perf_counter() - t0
err_file.seek(0)
err = err_file.read().decode(errors='replace')
print(json.dumps({'seconds': round(dt, 3), 'peak_tree_rss_mb': round(peak_tree / 2**20, 1),
                  'peak_single_rss_mb': round(peak_single / 2**20, 1),
                  'peak_tree_pss_mb': round(peak_pss / 2**20, 1) if has_pss else None,
                  'exit': proc.returncode, 'stderr': err[-300:]}))
