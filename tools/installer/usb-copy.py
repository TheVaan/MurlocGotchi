"""Copy the asset files to the SD card in the board over the USB serial line (no card reader needed).

Run in WSL with the board attached (usbipd):
    sudo python3 -I tools/installer/usb-copy.py [--port /dev/ttyACM0] [--chunk BYTES] [--only PREFIX] [assets/build]

The folder holds bg/, spr/, icons/, snd/ and font/ (made by crates/gen-assets). The protocol is the
one of crates/transfer: a hello line, then for every file `PUT path size`, the data and a CRC-32,
and the board answers `OK` or `ERR reason` after each file (it writes the file, reads it back from
the card and compares). When everything is sent the board restarts, because the game reads the
card only at the start. Exit status 0 only if every file arrived.
"""
import os
import re
import select
import sys
import termios
import time
import zlib

FOLDERS = ["bg", "spr", "icons", "snd", "font"]
NAME = re.compile(r"^[a-z0-9_]{1,8}\.[a-z0-9]{1,3}$")
# The limits of the board (crates/transfer: MAX_FILE, MAX_TOTAL, MAX_FILES, valid_path); the same as in
# installer/usb-copy.js. A list that breaks them is refused before one byte is sent: the board would refuse
# the PUT, and a firmware that does not swallow a refused file (0.1.2) would read its data as commands.
MAX_FILE = 4 * 1024 * 1024
MAX_TOTAL = 64 * 1024 * 1024
MAX_FILES = 1000
PATH = re.compile(r"(?:bg|spr|icons|snd|font)/[a-z0-9_]{1,8}\.[a-z0-9]{1,3}")


def check_files(files):
    """Exit with a clear message when the board would refuse the list (files: [(path, data)])."""
    if len(files) > MAX_FILES:
        sys.exit(f"too many files for one copy: {len(files)}, at most {MAX_FILES}. Nothing was sent.")
    total = 0
    for path, data in files:
        if not PATH.fullmatch(path):
            sys.exit(f"{path}: not a name the board can store (lowercase a-z 0-9 _, at most 8 characters, extension of at most 3). Nothing was sent.")
        if len(data) > MAX_FILE:
            sys.exit(f"{path}: too big for the board ({len(data)} bytes, at most {MAX_FILE}). Nothing was sent.")
        total += len(data)
    if total > MAX_TOTAL:
        sys.exit(f"together the files are too big for one copy ({total} bytes, at most {MAX_TOTAL}). Nothing was sent.")


def collect(root):
    files = []
    for folder in FOLDERS:
        d = os.path.join(root, folder)
        if not os.path.isdir(d):
            continue
        for name in sorted(os.listdir(d)):
            if not NAME.match(name):
                sys.exit(f"{folder}/{name}: not a lowercase 8.3 name, the board would refuse it")
            with open(os.path.join(d, name), "rb") as f:
                files.append((f"{folder}/{name}", f.read()))
    if not files:
        sys.exit(f"no files in {root} (expected the folders {', '.join(FOLDERS)})")
    return files


class Link:
    def __init__(self, port, chunk):
        self.chunk = chunk
        self.fd = os.open(port, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        attrs = termios.tcgetattr(self.fd)
        attrs[0] = 0  # iflag: no CR/LF translation, no flow control
        attrs[1] = 0  # oflag
        attrs[2] = termios.CS8 | termios.CREAD | termios.CLOCAL  # cflag
        attrs[3] = 0  # lflag: raw
        attrs[6][termios.VMIN] = 0
        attrs[6][termios.VTIME] = 0
        termios.tcsetattr(self.fd, termios.TCSANOW, attrs)
        self.buf = b""

    def write(self, data):
        view = memoryview(data)
        while len(view):
            _, w, _ = select.select([], [self.fd], [], 5.0)
            if not w:
                raise TimeoutError("the board does not take data")
            try:
                n = os.write(self.fd, view[: self.chunk])
            except BlockingIOError:
                continue
            view = view[n:]

    def line(self, timeout, accept=re.compile(rb"^(MGOK|MGNOCARD|OK|ERR)")):
        """The next answer line (log lines of the game in between are skipped)."""
        end = time.time() + timeout
        while time.time() < end:
            while b"\n" in self.buf:
                raw, self.buf = self.buf.split(b"\n", 1)
                raw = raw.replace(b"\r", b"")
                if accept.match(raw):
                    return raw.decode("ascii", "replace")
            r, _, _ = select.select([self.fd], [], [], 0.2)
            if r:
                try:
                    self.buf += os.read(self.fd, 4096)
                except BlockingIOError:
                    pass
        return None

    def answer(self, timeout):
        """The answer to a file (or to DONE). MGOK lines are skipped: a hello that was asked again while the
        board was slow is answered once for each time, and the extra MGOK come in between (same as
        Link.answer in installer/usb-copy.js)."""
        end = time.time() + timeout
        while True:
            line = self.line(max(0.0, end - time.time()))
            if line is None or not line.startswith("MGOK"):
                return line

    def close(self):
        os.close(self.fd)


def main():
    args = sys.argv[1:]
    port = "/dev/ttyACM0"
    if "--port" in args:
        i = args.index("--port")
        port = args[i + 1]
        del args[i : i + 2]
    chunk = 512
    if "--chunk" in args:
        i = args.index("--chunk")
        chunk = int(args[i + 1])
        del args[i : i + 2]
    only = None
    if "--only" in args:
        i = args.index("--only")
        only = args[i + 1]
        del args[i : i + 2]
    root = args[0] if args else "assets/build"
    files = collect(root)
    if only:
        files = [f for f in files if f[0].startswith(only)]
        if not files:
            sys.exit(f"no file starts with {only}")
    check_files(files)
    total = sum(len(d) for _, d in files)
    print(f"{len(files)} files, {total} bytes from {root}", flush=True)

    link = Link(port, chunk)
    try:
        answer = None
        for attempt in range(8):  # the game answers within one frame; log lines may get in the way
            link.write(f"MGXFER1 {len(files)} {total}\n".encode())
            answer = link.line(2.0)
            if answer:
                break
        if answer is None:
            sys.exit("the board does not answer (is the game running? press RESET and try again)")
        if answer.startswith("MGNOCARD"):
            sys.exit("the board has no usable SD card (insert one and press RESET)")
        print(f"board: {answer}", flush=True)

        t0 = time.time()
        done = 0
        for index, (path, data) in enumerate(files, 1):
            link.write(f"PUT {path} {len(data)}\n".encode())
            link.write(data)
            link.write(zlib.crc32(data).to_bytes(4, "little"))
            answer = link.answer(30.0)
            if not (answer or "").startswith("OK"):
                link.write(b"ABORT\n")
                sys.exit(f"{path}: the board said {answer!r}")
            done += len(data)
            rate = done / max(time.time() - t0, 0.001) / 1024
            print(f"[{index:2d}/{len(files)}] {path:22s} {len(data):7d} bytes {answer}  ({rate:5.0f} KB/s)", flush=True)
        link.write(b"DONE\n")
        if link.answer(10.0) != "OK":
            sys.exit("the board did not confirm the end (the files may still be fine)")
        print(f"done: {len(files)} files, {total} bytes in {time.time() - t0:.1f} s; the board restarts", flush=True)
    finally:
        link.close()


if __name__ == "__main__":
    main()
