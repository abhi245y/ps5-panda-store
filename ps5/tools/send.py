#!/usr/bin/env python3
"""Send a payload to elfldr, print its output until it exits. Usage: send.py file.elf [host]"""
import socket, sys, time
host = sys.argv[2] if len(sys.argv) > 2 else __import__("os").environ["PS5_HOST"]
data = open(sys.argv[1], "rb").read()
start = time.time()
with socket.create_connection((host, 9021), 5) as s:
    s.settimeout(30)  # for all of it: the whole mod is 14 MB
    s.sendall(data)
    s.shutdown(socket.SHUT_WR)
    s.settimeout(30)
    try:
        while part := s.recv(4096):
            sys.stdout.write(part.decode(errors="replace"))
            sys.stdout.flush()  # into a file too: after a crash the last line counts
        print(f"[closed after {time.time() - start:.1f} s: the payload has exited]")
    except TimeoutError:
        sys.exit("[still open after 30 s: check for a stuck payload]")
