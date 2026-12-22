#!/usr/bin/env python3
"""Measure live process RSS, peak HWM, and CPU% for idle HvH and active AvA inside a real PTY."""

import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import termios
import time

BIN = "./target/release/termchess"
CLK_TCK = os.sysconf(os.sysconf_names["SC_CLK_TCK"])


def read_mem_kib(pid: int) -> tuple[int, int]:
    """Read current VmRSS and peak VmHWM in KiB from /proc/<pid>/status."""
    rss = 0
    hwm = 0
    text = Path(f"/proc/{pid}/status").read_text(encoding="utf-8")
    for line in text.splitlines():
        if line.startswith("VmRSS:"):
            rss = int(line.split()[1])
        elif line.startswith("VmHWM:"):
            hwm = int(line.split()[1])
    return rss, hwm


def read_cpu_ticks(pid: int) -> int:
    """Read total user + kernel CPU ticks from /proc/<pid>/stat."""
    stat = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8")
    tail = stat.rsplit(")", 1)[1].split()
    utime = int(tail[11])
    stime = int(tail[12])
    return utime + stime


def measure_profile(label: str, args: list[str], duration_s: float) -> tuple[float, float, float]:
    """Run termchess attached to a real PTY and return (rss_mib, hwm_mib, cpu_pct)."""
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 32, 100, 0, 0))
    proc = subprocess.Popen([BIN, *args], stdin=slave, stdout=slave, stderr=slave, close_fds=True)

    time.sleep(0.25)
    t0 = time.monotonic()
    ticks0 = read_cpu_ticks(proc.pid)
    peak_rss = 0
    peak_hwm = 0

    while (time.monotonic() - t0) < duration_s:
        rlist, _, _ = select.select([master], [], [], 0.05)
        if rlist:
            try:
                os.read(master, 8192)
            except OSError:
                break
        if proc.poll() is not None:
            break
        rss, hwm = read_mem_kib(proc.pid)
        peak_rss = max(peak_rss, rss)
        peak_hwm = max(peak_hwm, hwm)

    elapsed = max(0.01, time.monotonic() - t0)
    ticks1 = read_cpu_ticks(proc.pid) if proc.poll() is None else ticks0
    cpu_pct = ((ticks1 - ticks0) / CLK_TCK) / elapsed * 100.0

    os.write(master, b"q")
    proc.wait(timeout=2.0)
    os.close(master)
    os.close(slave)

    rss_mib = peak_rss / 1024.0
    hwm_mib = peak_hwm / 1024.0
    print(f"profile={label}: rss_mib={rss_mib:.2f} peak_hwm_mib={hwm_mib:.2f} cpu_pct={cpu_pct:.1f}%")
    return rss_mib, hwm_mib, cpu_pct


def main() -> int:
    """Benchmark memory and CPU footprint for idle HvH and active AvA workloads."""
    idle_rss, idle_hwm, idle_cpu = measure_profile("idle_hvh_tt4m", ["--mode", "hvh", "--tt-mb", "4"], 1.0)
    ava_rss, ava_hwm, ava_cpu = measure_profile(
        "active_ava_tt4m",
        ["--mode", "ava", "--depth", "5", "--time-ms", "150", "--ava-delay-ms", "0", "--tt-mb", "4"],
        1.5,
    )

    if idle_hwm > 32.0:
        raise AssertionError(f"Idle HvH peak HWM too high: {idle_hwm:.2f} MiB")
    if idle_cpu > 10.0:
        raise AssertionError(f"Idle HvH CPU% too high: {idle_cpu:.1f}%")
    if ava_hwm > 48.0:
        raise AssertionError(f"Active AvA peak HWM too high: {ava_hwm:.2f} MiB")
    if ava_rss <= 0.0:
        raise AssertionError("Failed to sample live AvA RSS")
    print("RSS/CPU BUDGET CHECK PASSED")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
