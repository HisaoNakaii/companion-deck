"""Expose Companion Deck controller reports as a Linux evdev gamepad."""

import fcntl
import os
import struct
import sys

DEVICE_NAME = b"Companion Deck Controller"
REPORT = struct.Struct("<HBBhhhh")
EVENT = struct.Struct("@llHHi")
EV_SYN, EV_KEY, EV_ABS = 0, 1, 3

# Linux input-event-codes.h, in the same order as the network button mask.
BUTTONS = {
    0x0010: 0x13B,  # Start
    0x0020: 0x13A,  # Select
    0x0040: 0x13D,  # Left stick
    0x0080: 0x13E,  # Right stick
    0x0100: 0x136,  # Left shoulder
    0x0200: 0x137,  # Right shoulder
    0x0400: 0x13C,  # Guide
    0x1000: 0x130,  # South
    0x2000: 0x131,  # East
    0x4000: 0x134,  # West
    0x8000: 0x133,  # North
}
ABS_X, ABS_Y, ABS_Z, ABS_RX, ABS_RY, ABS_RZ = range(6)
ABS_HAT0X, ABS_HAT0Y = 16, 17
AXES = {
    ABS_X: (-32768, 32767), ABS_Y: (-32768, 32767),
    ABS_RX: (-32768, 32767), ABS_RY: (-32768, 32767),
    ABS_Z: (0, 255), ABS_RZ: (0, 255),
    ABS_HAT0X: (-1, 1), ABS_HAT0Y: (-1, 1),
}


def ioctl_code(number, size=0):
    # Linux x86-64 _IO/_IOW from linux/uinput.h.
    return ((0x40000000 | (size << 16)) if size else 0) | (ord("U") << 8) | number


def time_zero_event(kind, code, value):
    return EVENT.pack(0, 0, kind, code, value)


def events_for(report):
    buttons, lt, rt, lx, ly, rx, ry = REPORT.unpack(report)
    axes = {
        ABS_X: lx, ABS_Y: min(-ly, 32767), ABS_RX: rx, ABS_RY: min(-ry, 32767),
        ABS_Z: lt, ABS_RZ: rt,
        ABS_HAT0X: int(bool(buttons & 8)) - int(bool(buttons & 4)),
        ABS_HAT0Y: int(bool(buttons & 2)) - int(bool(buttons & 1)),
    }
    keys = (time_zero_event(EV_KEY, code, int(bool(buttons & mask))) for mask, code in BUTTONS.items())
    movement = (time_zero_event(EV_ABS, code, value) for code, value in axes.items())
    return b"".join((*keys, *movement, time_zero_event(EV_SYN, 0, 0)))


def create_gamepad(device):
    for event in (EV_KEY, EV_ABS):
        fcntl.ioctl(device, ioctl_code(100, 4), event)
    for code in BUTTONS.values():
        fcntl.ioctl(device, ioctl_code(101, 4), code)
    for code, (minimum, maximum) in AXES.items():
        fcntl.ioctl(device, ioctl_code(103, 4), code)
        setup = struct.pack("@H2x6i", code, 0, minimum, maximum, 0, 0, 0)
        fcntl.ioctl(device, ioctl_code(4, len(setup)), setup)
    # BUS_VIRTUAL with an independent controller name and no hardware vendor ID.
    setup = struct.pack("@4H80sI", 6, 0, 0, 1, DEVICE_NAME, 0)
    fcntl.ioctl(device, ioctl_code(3, len(setup)), setup)
    fcntl.ioctl(device, ioctl_code(1))


def run():
    path = "/dev/uinput" if os.path.exists("/dev/uinput") else "/dev/input/uinput"
    try:
        device = os.open(path, os.O_WRONLY)
    except FileNotFoundError:
        print("ERR Enable the Linux uinput module on the host to use Controller mode.", flush=True)
        return
    except PermissionError:
        print("ERR The Linux host user needs write access to /dev/uinput.", flush=True)
        return
    try:
        create_gamepad(device)
        print("OK", flush=True)
        previous = None
        while report := sys.stdin.buffer.read(REPORT.size):
            if len(report) != REPORT.size:
                break
            if report != previous:
                os.write(device, events_for(report))
                previous = report
        os.write(device, events_for(bytes(REPORT.size)))
        fcntl.ioctl(device, ioctl_code(2))
    except OSError as error:
        print(f"ERR Linux virtual gamepad failed ({error.strerror}).", flush=True)
    finally:
        os.close(device)


if __name__ == "__main__":
    run()
