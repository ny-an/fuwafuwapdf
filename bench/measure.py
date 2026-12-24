"""Run a command and report wall time and peak memory of its whole process tree.

    python bench/measure.py -- <command...>

Prints JSON: {"seconds", "peak_mb", "peak_tree_rss_mb", "peak_single_rss_mb",
"peak_tree_pss_mb", "exit", "stderr"}.
peak_tree_rss_mb sums RSS of all live descendants, sampled every 10 ms. For
multi-process programs such as Chromium this counts shared pages (libraries,
shared memory) once per process, so it over-states the real total.
peak_tree_pss_mb (Linux only) sums PSS instead, which splits shared pages
between the processes that share them: the fairest "RAM actually used" number.
Sampling misses the peak of a command that ends within a few samples, so
peak_mb, the number to quote, is the peak RSS the kernel recorded for a
command that is one process, and the PSS sum for one that starts others.
"""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time

import psutil

cmd = sys.argv[sys.argv.index('--') + 1:]
t0 = time.perf_counter()
# stderr goes to a file: a pipe nobody reads could fill up and stall the command.
err_file = tempfile.TemporaryFile()
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=err_file)
root = psutil.Process(proc.pid)
end = {}


def wait():
    # Not proc.poll() in the loop below: that would round times up to 10 ms.
    _, status, usage = os.wait4(proc.pid, 0)
    end.update(time=time.perf_counter(), exit=os.waitstatus_to_exitcode(status),
               maxrss=usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024))


waiter = threading.Thread(target=wait)
waiter.start()
most = 1
peak_tree = peak_single = peak_pss = 0
has_pss = sys.platform.startswith('linux')
while waiter.is_alive():
    try:
        procs = [root] + root.children(recursive=True)
    except psutil.NoSuchProcess:
        break
    most = max(most, len(procs))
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
waiter.join()
proc.returncode = end['exit']
dt = end['time'] - t0
peak_single = max(peak_single, end['maxrss'])
peak = peak_single if most == 1 else (peak_pss if has_pss else peak_tree)
err_file.seek(0)
err = err_file.read().decode(errors='replace')
print(json.dumps({'seconds': round(dt, 3), 'peak_mb': round(peak / 2**20, 1),
                  'peak_tree_rss_mb': round(peak_tree / 2**20, 1),
                  'peak_single_rss_mb': round(peak_single / 2**20, 1),
                  'peak_tree_pss_mb': round(peak_pss / 2**20, 1) if has_pss else None,
                  'exit': proc.returncode, 'stderr': err[-300:]}))
