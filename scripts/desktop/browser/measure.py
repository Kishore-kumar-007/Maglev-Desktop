"""Sample readable Linux descendants. CPU includes only surviving processes."""
from pathlib import Path
import sys, time, os

def snapshot(pid):
    p = Path('/proc') / str(pid)
    try:
        stat = (p / 'stat').read_text().split()
        pss = int(next((line for line in (p / 'smaps_rollup').read_text().splitlines() if line.startswith('Pss:'))).split()[1])
        yield (pid, pss, int(stat[13]) + int(stat[14]))
        kids = set()
        for f in (p / 'task').glob('*/children'):
            try:
                kids.update(f.read_text().split())
            except OSError:
                pass
        for k in kids:
            yield from snapshot(k)
    except OSError:
        return

def read():
    return {pid: (mem, cpu) for pid, mem, cpu in snapshot(sys.argv[1])}
a = read()
t = time.monotonic()
time.sleep(2)
b = read()
print(sys.argv[2], len(b), round(sum((m for m, c in b.values())) / 1024, 1), round(100 * sum((b[k][1] - a[k][1] for k in b.keys() & a.keys())) / os.sysconf('SC_CLK_TCK') / (time.monotonic() - t), 2))
from collections import Counter
names = Counter()
for pid in b:
    try:
        names[(Path('/proc') / str(pid) / 'comm').read_text().strip()] += 1
    except OSError:
        pass
print(dict(names))
