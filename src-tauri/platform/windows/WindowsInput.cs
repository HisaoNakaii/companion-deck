using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;

public static class WindowsInput
{
    [StructLayout(LayoutKind.Sequential)]
    private struct Input { public uint Type; public InputUnion Data; }
    [StructLayout(LayoutKind.Explicit)]
    private struct InputUnion
    {
        [FieldOffset(0)] public KeyboardInput Keyboard;
        [FieldOffset(0)] public MouseInput Mouse;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct KeyboardInput
    {
        public ushort Key, Scan;
        public uint Flags, Time;
        public UIntPtr Extra;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct MouseInput
    {
        public int X, Y;
        public uint Data, Flags, Time;
        public UIntPtr Extra;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern uint SendInput(uint count, Input[] inputs, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern short VkKeyScanEx(char character, IntPtr keyboardLayout);
    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr window, IntPtr process);
    [DllImport("user32.dll", EntryPoint = "GetWindowThreadProcessId")] private static extern uint GetForegroundProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] private static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll")] private static extern short GetKeyState(int key);
    public static bool CapsLock() { return (GetKeyState(0x14) & 1) != 0; }

    private static readonly Dictionary<string, ushort> Keys = new Dictionary<string, ushort>(StringComparer.OrdinalIgnoreCase) {
        {"Ctrl",0x11}, {"Alt",0x12}, {"Shift",0x10}, {"Meta",0x5b}, {"Win",0x5b},
        {"Backspace",0x08}, {"Tab",0x09}, {"Enter",0x0d}, {"Caps Lock",0x14}, {"Esc",0x1b},
        {"Escape",0x1b}, {"Space",0x20}, {"PageUp",0x21}, {"PageDown",0x22}, {"End",0x23},
        {"Home",0x24}, {"Left",0x25}, {"Up",0x26}, {"Right",0x27}, {"Down",0x28},
        {"←",0x25}, {"↑",0x26}, {"→",0x27}, {"↓",0x28}, {"Insert",0x2d}, {"Delete",0x2e},
        {"Previous track",0xb1}, {"Next track",0xb0}, {"Play / pause",0xb3}
    };

    public static InputSequence Parse(string shortcut)
    {
        if (String.IsNullOrWhiteSpace(shortcut)) throw new ArgumentException("Enter a keystroke.");
        var parts = shortcut == "+" ? new [] {"Plus"} : shortcut.Split('+').Select(part => part.Trim()).ToArray();
        var modifiers = new List<ushort>();
        for (int i = 0; i < parts.Length - 1; i++)
        {
            ushort modifier;
            if (!Keys.TryGetValue(parts[i], out modifier) || !new ushort[] {0x10,0x11,0x12,0x5b}.Contains(modifier))
                throw new ArgumentException("Unknown modifier: " + parts[i]);
            if (!modifiers.Contains(modifier)) modifiers.Add(modifier);
        }
        var key = parts.Last();
        if (key.Equals("Plus", StringComparison.OrdinalIgnoreCase)) key = "+";
        if (key.Equals("Comma", StringComparison.OrdinalIgnoreCase)) key = ",";
        ushort virtualKey;
        if (!Keys.TryGetValue(key, out virtualKey))
        {
            int f;
            if (key.Length > 1 && key.StartsWith("F", StringComparison.OrdinalIgnoreCase) &&
                Int32.TryParse(key.Substring(1), out f) && f >= 1 && f <= 24)
                virtualKey = (ushort)(0x6f + f);
            else if (key.Length == 1)
            {
                var layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero));
                var character = modifiers.Count > 0 ? Char.ToLowerInvariant(key[0]) : key[0];
                short mapping = VkKeyScanEx(character, layout);
                if (mapping == -1) throw new ArgumentException("Key is unavailable in the current Windows keyboard layout.");
                virtualKey = (ushort)(mapping & 0xff);
                foreach (var flag in new [] {new [] {0x100,0x10}, new [] {0x200,0x11}, new [] {0x400,0x12}})
                    if ((mapping & flag[0]) != 0 && !modifiers.Contains((ushort)flag[1])) modifiers.Add((ushort)flag[1]);
            }
            else throw new ArgumentException("Unknown key: " + key);
        }
        return new InputSequence(modifiers, virtualKey);
    }

    public sealed class InputSequence
    {
        private readonly List<ushort> modifiers;
        private readonly ushort key;
        internal InputSequence(List<ushort> modifiers, ushort key) { this.modifiers = modifiers; this.key = key; }
        public void Send()
        {
            var pressed = modifiers.Concat(new [] {key}).ToArray();
            var released = pressed.Reverse().Select(k => KeyInput(k, true)).ToArray();
            var events = pressed.Select(k => KeyInput(k, false)).Concat(released).ToArray();
            int size = Marshal.SizeOf(typeof(Input));
            if (SendInput((uint)events.Length, events, size) != events.Length)
            {
                SendInput((uint)released.Length, released, size);
                throw new InvalidOperationException("Windows rejected the input. Check the host session and app privileges.");
            }
        }
    }

    private static Input KeyInput(ushort key, bool release)
    {
        uint flags = release ? 2u : 0;
        if ((key >= 0x21 && key <= 0x2e) || key == 0x5b || key == 0xb0 || key == 0xb1 || key == 0xb3) flags |= 1u;
        return new Input { Type = 1, Data = new InputUnion { Keyboard = new KeyboardInput { Key = key, Flags = flags } } };
    }

    private static int mouseMask;
    private static readonly uint[] MouseDown = { 0x0002, 0x0020, 0x0008, 0x0080, 0x0080 };
    private static readonly uint[] MouseUp = { 0x0004, 0x0040, 0x0010, 0x0100, 0x0100 };

    public static void SendMouse(int dx, int dy, int wheel, int mask)
    {
        var inputs = new List<Input>();
        for (int i = 0; i < 5; i++)
        {
            int bit = 1 << i;
            if (((mouseMask ^ mask) & bit) == 0) continue;
            uint data = i >= 3 ? (uint)(i - 2) : 0;
            inputs.Add(MouseEvent((mask & bit) != 0 ? MouseDown[i] : MouseUp[i], data, 0, 0));
        }
        if (dx != 0 || dy != 0) inputs.Add(MouseEvent(0x0001, 0, dx, dy));
        if (wheel != 0) inputs.Add(MouseEvent(0x0800, unchecked((uint)(wheel * 120)), 0, 0));
        if (inputs.Count == 0) return;
        int size = Marshal.SizeOf(typeof(Input));
        if (SendInput((uint)inputs.Count, inputs.ToArray(), size) != inputs.Count)
        {
            var release = new List<Input>();
            for (int i = 0; i < 5; i++)
                if (((mask | mouseMask) & (1 << i)) != 0)
                    release.Add(MouseEvent(MouseUp[i], i >= 3 ? (uint)(i - 2) : 0, 0, 0));
            if (release.Count > 0) SendInput((uint)release.Count, release.ToArray(), size);
            mouseMask = 0;
            throw new InvalidOperationException("Windows rejected pointer input.");
        }
        mouseMask = mask;
    }

    private static Input MouseEvent(uint flags, uint data, int dx, int dy)
    {
        return new Input { Type = 0, Data = new InputUnion { Mouse = new MouseInput { Flags = flags, Data = data, X = dx, Y = dy } } };
    }

    public static void RequireForeground(string expectedPath)
    {
        uint processId;
        GetForegroundProcessId(GetForegroundWindow(), out processId);
        if (processId != 0)
        {
            using (var process = Process.GetProcessById((int)processId))
                if (String.Equals(process.MainModule.FileName, expectedPath, StringComparison.OrdinalIgnoreCase)) return;
        }
        throw new InvalidOperationException("Bring the configured app to the foreground on the Windows PC first.");
    }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    private class DeviceEnumerator {}
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDeviceEnumerator
    {
        [PreserveSig] int EnumAudioEndpoints(int flow, uint mask, out IntPtr devices);
        [PreserveSig] int GetDefaultAudioEndpoint(int flow, int role, out IDevice device);
    }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDevice
    {
        [PreserveSig] int Activate(ref Guid iid, uint context, IntPtr parameters, [MarshalAs(UnmanagedType.IUnknown)] out object result);
    }
    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IEndpointVolume
    {
        int Register(IntPtr notify);
        int Unregister(IntPtr notify);
        int GetChannelCount(out uint count);
        int SetMasterVolumeLevel(float level, ref Guid context);
        int SetMasterVolumeLevelScalar(float level, ref Guid context);
        int GetMasterVolumeLevel(out float level);
        int GetMasterVolumeLevelScalar(out float level);
        int SetChannelVolumeLevel(uint channel, float level, ref Guid context);
        int SetChannelVolumeLevelScalar(uint channel, float level, ref Guid context);
        int GetChannelVolumeLevel(uint channel, out float level);
        int GetChannelVolumeLevelScalar(uint channel, out float level);
        int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid context);
        int GetMute([MarshalAs(UnmanagedType.Bool)] out bool muted);
    }
    public sealed class AudioState { public int volume {get;set;} public bool muted {get;set;} }
    public static AudioState Audio(int? volume, bool toggleMute)
    {
        var enumerator = (IDeviceEnumerator)new DeviceEnumerator();
        IDevice device = null;
        object endpoint = null;
        try
        {
            Marshal.ThrowExceptionForHR(enumerator.GetDefaultAudioEndpoint(0, 1, out device));
            Guid iid = typeof(IEndpointVolume).GUID, context = Guid.Empty;
            Marshal.ThrowExceptionForHR(device.Activate(ref iid, 23, IntPtr.Zero, out endpoint));
            var audio = (IEndpointVolume)endpoint;
            bool muted;
            audio.GetMute(out muted);
            if (toggleMute) { muted = !muted; audio.SetMute(muted, ref context); }
            if (volume.HasValue) audio.SetMasterVolumeLevelScalar(volume.Value / 100f, ref context);
            float level;
            audio.GetMasterVolumeLevelScalar(out level);
            return new AudioState { volume = (int)Math.Round(level * 100), muted = muted };
        }
        finally
        {
            if (endpoint != null) Marshal.ReleaseComObject(endpoint);
            if (device != null) Marshal.ReleaseComObject(device);
            Marshal.ReleaseComObject(enumerator);
        }
    }
}
