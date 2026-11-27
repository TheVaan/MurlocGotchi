"""Stream the board's USB serial log for N seconds (default 26); retries while the port re-enumerates.

Run as: sudo python3 -I ~/bin/mg-read.py [seconds] [regex]
Lines are printed as they arrive (flushed), so a background run can be read at any time.
"""
import os
import re
import select
import sys
import time

seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 26.0
pattern = re.compile(sys.argv[2]) if len(sys.argv) > 2 else None

end = time.time() + seconds
buf = b""
total = 0
fd = None
print("reader start", flush=True)
while time.time() < end:
    if fd is None:
        try:
            # O_NONBLOCK: never block in open() on a dead port; no tcsetattr (it can hang).
            fd = os.open("/dev/ttyACM0", os.O_RDONLY | os.O_NOCTTY | os.O_NONBLOCK)
            print("port open", flush=True)
        except OSError:
            time.sleep(0.3)
            continue
    r, _, _ = select.select([fd], [], [], 0.5)
    if not r:
        continue
    try:
        data = os.read(fd, 4096)
    except OSError as e:
        print("read error", e, flush=True)
        os.close(fd)
        fd = None
        continue
    if not data:
        continue
    total += len(data)
    buf += data
    while b"\n" in buf:
        line, buf = buf.split(b"\n", 1)
        text = line.decode("utf-8", "replace").replace("\r", "")
        if pattern is None or pattern.search(text):
            print(text, flush=True)
print("reader end, bytes:", total, flush=True)
