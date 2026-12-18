"""SteamOS Bluetooth LE keyboard, mouse, and media peripheral for Companion Deck."""

import asyncio
import json
from pathlib import Path
import signal
import socket
import struct
import sys

sys.path.insert(0, str(Path(__file__).with_name("dbus_next-0.2.3-py3-none-any.whl")))
from dbus_next import BusType, DBusError, Variant
from dbus_next.aio import MessageBus
from dbus_next.service import ServiceInterface, dbus_property, method
from dbus_next.constants import PropertyAccess

ROOT = "/org/legiontouch"
BLUEZ = "org.bluez"
DEVICE = BLUEZ + ".Device1"
PROPERTIES = "org.freedesktop.DBus.Properties"
OBJECT_MANAGER = "org.freedesktop.DBus.ObjectManager"

# Report IDs 1 (keyboard, plus LED output), 2 (five-button mouse), 3 (media).
# HOGP identifies reports using their Report Reference descriptor. The ID
# byte is part of the report map only, never part of the notification value.
REPORT_MAP = bytes.fromhex("""
    05 01 09 06 A1 01 85 01 05 07 19 E0 29 E7 15 00 25 01 75 01 95 08 81 02
    95 01 75 08 81 01 05 08 19 01 29 05 95 05 75 01 91 02 95 01 75 03 91 01
    05 07 19 00 29 73 15 00 25 73 75 08 95 06 81 00 C0
    05 01 09 02 A1 01 85 02 09 01 A1 00 05 09 19 01 29 05 15 00 25 01
    95 05 75 01 81 02 95 01 75 03 81 01 05 01 09 30 09 31 16 01 80 26 FF 7F
    75 10 95 02 81 06 09 38 15 81 25 7F 75 08 95 01 81 06 C0 C0
    05 0C 09 01 A1 01 85 03 15 00 26 FF 03 19 00 2A FF 03 75 10 95 01 81 00 C0
""")
MEDIA = {
    "Next track": 0xB5, "Previous track": 0xB6, "Play / pause": 0xCD,
    "Mute": 0xE2, "Volume up": 0xE9, "Volume down": 0xEA,
    "Brightness up": 0x6F, "Brightness down": 0x70,
}
MODIFIERS = {
    "ctrl": 1, "control": 1, "shift": 2, "alt": 4, "meta": 8,
    "windows": 8, "win": 8, "super": 8,
}
KEYS = {
    **{key: 4 + i for i, key in enumerate("abcdefghijklmnopqrstuvwxyz")},
    **{key: 30 + i for i, key in enumerate("1234567890")},
    **{f"f{i}": 57 + i for i in range(1, 13)},
    **{f"f{i}": 91 + i for i in range(13, 25)},
    "enter": 40, "return": 40, "escape": 41, "esc": 41, "backspace": 42,
    "tab": 43, "space": 44, "-": 45, "=": 46, "[": 47, "]": 48, "\\": 49,
    ";": 51, "'": 52, "`": 53, ",": 54, ".": 55, "/": 56,
    "comma": 54, "caps lock": 57, "capslock": 57, "print": 70, "printscreen": 70,
    "scrolllock": 71, "pause": 72, "insert": 73, "home": 74, "pageup": 75,
    "page up": 75, "delete": 76, "end": 77, "pagedown": 78, "page down": 78,
    "right": 79, "left": 80, "down": 81, "up": 82,
}
SHIFTED = dict(zip('!@#$%^&*()_+{}|:"~<>?', "1234567890-=[]\\;'`,./"))


def keyboard_report(chord):
    # Existing keyboard layout represents the literal + key as "Plus".
    parts = [part.strip().lower() for part in chord.split("+")]
    key = parts.pop()
    mask = 0
    for modifier in parts:
        if modifier not in MODIFIERS:
            raise ValueError(f"Unsupported modifier: {modifier}")
        mask |= MODIFIERS[modifier]
    if key == "plus":
        key = "+"
    if key in SHIFTED:
        mask |= MODIFIERS["shift"]
        key = SHIFTED[key]
    if key not in KEYS:
        raise ValueError(f"Unsupported key: {key}")
    return bytes([mask, 0, KEYS[key], 0, 0, 0, 0, 0])


def mouse_report(dx, dy, wheel, mask):
    # Companion Deck orders the buttons left/middle/right. HID uses left/right/middle.
    buttons = (mask & 25) | ((mask & 2) << 1) | ((mask & 4) >> 1)
    return struct.pack("<Bhhb", buttons, dx, dy, wheel)


def emit(state, text="", peer=""):
    print(json.dumps({"state": state, "text": text, "peer": peer}), flush=True)


def uuid(short):
    return f"0000{short:04x}-0000-1000-8000-00805f9b34fb"


def read_at(value, options):
    offset = options["offset"].value if "offset" in options else 0
    if offset > len(value):
        raise DBusError("org.bluez.Error.InvalidOffset", "Invalid offset")
    return value[offset:]


class Service(ServiceInterface):
    def __init__(self, short):
        super().__init__("org.bluez.GattService1")
        self.short = short

    @dbus_property(access=PropertyAccess.READ)
    def UUID(self) -> "s":
        return uuid(self.short)

    @dbus_property(access=PropertyAccess.READ)
    def Primary(self) -> "b":
        return True


class Characteristic(ServiceInterface):
    def __init__(self, service, short, flags, value):
        super().__init__("org.bluez.GattCharacteristic1")
        self.service, self.short, self.flags, self.value = service, short, flags, value

    @dbus_property(access=PropertyAccess.READ)
    def UUID(self) -> "s":
        return uuid(self.short)

    @dbus_property(access=PropertyAccess.READ)
    def Service(self) -> "o":
        return self.service

    @dbus_property(access=PropertyAccess.READ)
    def Flags(self) -> "as":
        return self.flags

    @method()
    def ReadValue(self, options: "a{sv}") -> "ay":
        if "read" not in self.flags:
            raise DBusError("org.bluez.Error.NotPermitted", "Write only")
        return read_at(self.value, options)

    @method()
    def WriteValue(self, value: "ay", options: "a{sv}"):
        if len(value) != 1:
            raise DBusError("org.bluez.Error.InvalidValueLength", "Expected one byte")
        if "write" in self.flags:
            self.value = value
        elif "write-without-response" not in self.flags:
            raise DBusError("org.bluez.Error.NotPermitted", "Read only")


class InputReport(Characteristic):
    def __init__(self, service, size):
        super().__init__(service, 0x2A4D, ["read", "notify", "encrypt-read", "encrypt-notify"], bytes(size))
        self.neutral = bytes(size)
        self.channels = {}

    @dbus_property(access=PropertyAccess.READ)
    def NotifyAcquired(self) -> "b":
        return bool(self.channels)

    @method()
    def AcquireNotify(self, options: "a{sv}") -> "hq":
        if "device" not in options:
            raise DBusError("org.bluez.Error.Failed", "Per-device notification support required")
        peer = options["device"].value
        self.drop(peer)
        local, remote = socket.socketpair(type=socket.SOCK_SEQPACKET)
        local.setblocking(False)
        self.channels[peer] = local
        # dbus-next sends the descriptor after this method returns.
        asyncio.get_running_loop().call_later(1, remote.close)
        return [remote.fileno(), options["mtu"].value if "mtu" in options else 23]

    def drop(self, peer):
        if peer in self.channels:
            self.channels.pop(peer).close()

    def send(self, peer, value):
        channel = self.channels.get(peer)
        if channel is None:
            return False
        try:
            return channel.send(value) == len(value)
        except BlockingIOError:
            return False
        except OSError:
            self.drop(peer)
            return False


class Reference(ServiceInterface):
    def __init__(self, characteristic, number, report_type):
        super().__init__("org.bluez.GattDescriptor1")
        self.characteristic = characteristic
        self.value = bytes([number, report_type])

    @dbus_property(access=PropertyAccess.READ)
    def UUID(self) -> "s":
        return uuid(0x2908)

    @dbus_property(access=PropertyAccess.READ)
    def Characteristic(self) -> "o":
        return self.characteristic

    @dbus_property(access=PropertyAccess.READ)
    def Flags(self) -> "as":
        return ["read", "encrypt-read"]

    @method()
    def ReadValue(self, options: "a{sv}") -> "ay":
        return read_at(self.value, options)


class Advertisement(ServiceInterface):
    def __init__(self):
        super().__init__("org.bluez.LEAdvertisement1")

    @dbus_property(access=PropertyAccess.READ)
    def Type(self) -> "s":
        return "peripheral"

    @dbus_property(access=PropertyAccess.READ)
    def LocalName(self) -> "s":
        return "Companion Deck"

    @dbus_property(access=PropertyAccess.READ)
    def ServiceUUIDs(self) -> "as":
        return [uuid(0x1812)]

    @dbus_property(access=PropertyAccess.READ)
    def Appearance(self) -> "q":
        return 0x03C1

    @dbus_property(access=PropertyAccess.READ)
    def Discoverable(self) -> "b":
        return True

    @method()
    def Release(self):
        pass


class Peripheral:
    def __init__(self, bus, manager, adapter):
        self.bus, self.manager, self.adapter = bus, manager, adapter
        hid = ROOT + "/hid"
        self.reports = [InputReport(hid, size) for size in (8, 6, 2)]
        self.peer = ""
        self.candidate = ""
        self.announced = None
        self.retry_release = set()
        bus.export(hid, Service(0x1812))
        for name, short, flags, value in (
            ("information", 0x2A4A, ["read", "encrypt-read"], bytes.fromhex("11 01 00 02")),
            ("map", 0x2A4B, ["read", "encrypt-read"], REPORT_MAP),
            ("control", 0x2A4C, ["write-without-response", "encrypt-write"], b""),
        ):
            bus.export(f"{hid}/{name}", Characteristic(hid, short, flags, value))
        for number, report in enumerate(self.reports, 1):
            path = f"{hid}/report{number}"
            bus.export(path, report)
            bus.export(path + "/reference", Reference(path, number, 1))
        led = hid + "/led"
        bus.export(led, Characteristic(
            hid, 0x2A4D, ["read", "write", "write-without-response", "encrypt-read", "encrypt-write"], b"\x00"
        ))
        bus.export(led + "/reference", Reference(led, 1, 2))
        battery = ROOT + "/battery"
        bus.export(battery, Service(0x180F))
        # This test has no battery telemetry. 100 denotes the externally powered virtual device.
        bus.export(battery + "/level", Characteristic(battery, 0x2A19, ["read", "encrypt-read"], b"\x64"))
        info = ROOT + "/info"
        bus.export(info, Service(0x180A))
        bus.export(info + "/pnp", Characteristic(
            info, 0x2A50, ["read", "encrypt-read"], struct.pack("<BHHH", 1, 0xFFFF, 1, 1)
        ))
        bus.export(ROOT + "/advertisement", Advertisement())

    def publish(self, state, message, peer=""):
        status = (state, message, peer)
        if status != self.announced:
            self.announced = status
            emit(*status)

    async def refresh(self):
        objects = await self.manager.call_get_managed_objects()
        ready = {}
        connected = set()
        for path, interfaces in objects.items():
            if not path.startswith(self.adapter + "/") or DEVICE not in interfaces:
                continue
            device = interfaces[DEVICE]
            if not device["Connected"].value:
                continue
            connected.add(path)
            bonded = device.get("Bonded", device.get("Paired"))
            if bonded and bonded.value and any(path in report.channels for report in self.reports):
                ready[path] = f"{device['Alias'].value} ({device['Address'].value})"
        for report in self.reports:
            for path in report.channels.keys() - connected:
                report.drop(path)
        if self.peer in ready:
            inputs = ", ".join(
                name for name, report in zip(("keyboard", "mouse", "media"), self.reports)
                if self.peer in report.channels
            )
            self.publish("ready", f"Connected to {ready[self.peer]} · {inputs}")
        elif self.peer:
            self.publish("pairing", "Windows disconnected. Reconnect it in Bluetooth settings.")
        elif ready:
            self.candidate = next(iter(ready))
            self.publish("confirm", "Confirm the paired PC to enable input.", ready[self.candidate])
        else:
            self.candidate = ""
            self.publish("pairing", "On Windows, open Add device → Bluetooth → Companion Deck.")

    async def poll(self):
        while True:
            await self.refresh()
            if self.peer and self.announced[0] == "ready":
                for report in tuple(self.retry_release):
                    self.release(report)
            await asyncio.sleep(0.4)

    def release(self, report):
        if self.peer not in report.channels or report.send(self.peer, report.neutral):
            self.retry_release.discard(report)
        else:
            self.retry_release.add(report)

    async def tap(self, report, value):
        if not report.send(self.peer, value):
            raise ValueError("Bluetooth report was interrupted. Reconnect if it keeps happening.")
        await asyncio.sleep(0.025)
        self.release(report)

    async def dispatch(self, command):
        kind = command["type"]
        if kind == "confirm":
            if self.candidate and self.announced[0] == "confirm" and command.get("peer") == self.announced[2]:
                self.peer = self.candidate
                for report in self.reports:
                    self.release(report)
                await self.refresh()
            return
        if not self.peer or self.announced[0] != "ready":
            return
        if self.retry_release:
            for report in tuple(self.retry_release):
                self.release(report)
            if self.retry_release:
                return
        if kind == "pointer":
            mouse = self.reports[1]
            value = mouse_report(command["dx"], command["dy"], command["wheel"], command["mask"])
            if not mouse.send(self.peer, value):
                self.release(mouse)
        elif kind in ("key", "macro"):
            steps = [command["keys"]] if kind == "key" else command["steps"]
            reports = [keyboard_report(chord) for chord in steps]
            for value in reports:
                await self.tap(self.reports[0], value)
                await asyncio.sleep(0.025)
        elif kind == "media":
            await self.tap(self.reports[2], struct.pack("<H", MEDIA[command["command"]]))

    async def commands(self):
        reader = asyncio.StreamReader()
        await asyncio.get_running_loop().connect_read_pipe(lambda: asyncio.StreamReaderProtocol(reader), sys.stdin.buffer)
        while line := await reader.readline():
            command = json.loads(line)
            if command["type"] == "stop":
                break
            try:
                await self.dispatch(command)
            except ValueError as error:
                emit("warning", str(error))


async def run():
    bus = await MessageBus(bus_type=BusType.SYSTEM, negotiate_unix_fd=True).connect()
    props = None
    gatt = None
    advertising = None
    restore_pairable = False
    peripheral = None
    tasks = set()
    try:
        root = bus.get_proxy_object(BLUEZ, "/", await bus.introspect(BLUEZ, "/"))
        manager = root.get_interface(OBJECT_MANAGER)
        objects = await manager.call_get_managed_objects()
        adapters = [path for path, interfaces in objects.items()
                    if "org.bluez.GattManager1" in interfaces and "org.bluez.LEAdvertisingManager1" in interfaces
                    and interfaces["org.bluez.Adapter1"]["Powered"].value]
        if not adapters:
            raise RuntimeError("No powered Bluetooth LE advertising adapter. Enable Bluetooth in SteamOS Desktop Mode.")
        path = adapters[0]
        adapter = bus.get_proxy_object(BLUEZ, path, await bus.introspect(BLUEZ, path))
        props = adapter.get_interface(PROPERTIES)
        gatt = adapter.get_interface("org.bluez.GattManager1")
        advertising = adapter.get_interface("org.bluez.LEAdvertisingManager1")
        peripheral = Peripheral(bus, manager, path)
        await asyncio.wait_for(gatt.call_register_application(ROOT, {}), 4)
        if not objects[path]["org.bluez.Adapter1"]["Pairable"].value:
            restore_pairable = True
            await asyncio.wait_for(props.call_set("org.bluez.Adapter1", "Pairable", Variant("b", True)), 2)
        await asyncio.wait_for(advertising.call_register_advertisement(ROOT + "/advertisement", {}), 4)
        stop = asyncio.Event()
        asyncio.get_running_loop().add_signal_handler(signal.SIGTERM, stop.set)
        tasks = {asyncio.create_task(coro) for coro in (peripheral.commands(), peripheral.poll(), stop.wait())}
        done, _ = await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
        for task in done:
            task.result()
    finally:
        for task in tasks:
            task.cancel()
        if tasks:
            await asyncio.gather(*tasks, return_exceptions=True)
        if peripheral and peripheral.peer:
            for report in peripheral.reports:
                peripheral.release(report)
            await asyncio.sleep(0.05)
        try:
            if restore_pairable:
                await asyncio.wait_for(props.call_set("org.bluez.Adapter1", "Pairable", Variant("b", False)), 1)
        except (DBusError, asyncio.TimeoutError):
            pass
        bus.disconnect()


if __name__ == "__main__":
    try:
        asyncio.run(run())
    except asyncio.TimeoutError:
        emit("error", "BlueZ did not finish setting up the Bluetooth peripheral.")
    except (DBusError, OSError, RuntimeError) as error:
        emit("error", f"Bluetooth test stopped · {error}")
