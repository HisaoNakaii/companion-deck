using System;
using System.IO;
using System.Runtime.InteropServices;

public static class WindowsGamepad
{
    private const uint Success = 0x20000000;

    [StructLayout(LayoutKind.Sequential)]
    private struct Report
    {
        public ushort Buttons;
        public byte LeftTrigger, RightTrigger;
        public short LeftX, LeftY, RightX, RightY;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr LoadLibrary(string path);

    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr vigem_alloc();
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern void vigem_free(IntPtr client);
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern uint vigem_connect(IntPtr client);
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr vigem_target_x360_alloc();
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern void vigem_target_free(IntPtr target);
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern uint vigem_target_add(IntPtr client, IntPtr target);
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern uint vigem_target_remove(IntPtr client, IntPtr target);
    [DllImport("ViGEmClient.dll", CallingConvention = CallingConvention.Cdecl)]
    private static extern uint vigem_target_x360_update(IntPtr client, IntPtr target, Report report);

    public static void Run(string library)
    {
        IntPtr client = IntPtr.Zero, target = IntPtr.Zero;
        bool attached = false;
        try
        {
            if (LoadLibrary(library) == IntPtr.Zero)
                throw new InvalidOperationException("The bundled ViGEm client could not load.");
            client = vigem_alloc();
            if (client == IntPtr.Zero)
                throw new InvalidOperationException("Could not allocate a ViGEm client.");
            uint status = vigem_connect(client);
            if (status == 0xE0000001)
                throw new InvalidOperationException("Install ViGEmBus on the Windows PC, then try Controller mode again.");
            Check(status, "Could not open ViGEmBus");
            target = vigem_target_x360_alloc();
            if (target == IntPtr.Zero)
                throw new InvalidOperationException("Could not allocate an Xbox 360 controller.");
            Check(vigem_target_add(client, target), "Could not attach the Xbox 360 controller");
            attached = true;
            Console.WriteLine("OK");
            using (var input = new BinaryReader(Console.OpenStandardInput()))
            {
                while (true)
                {
                    var packet = input.ReadBytes(12);
                    if (packet.Length != 12)
                        break;
                    var report = new Report {
                        Buttons = (ushort)(BitConverter.ToUInt16(packet, 0) & 0xF7FF),
                        LeftTrigger = packet[2], RightTrigger = packet[3],
                        LeftX = BitConverter.ToInt16(packet, 4), LeftY = BitConverter.ToInt16(packet, 6),
                        RightX = BitConverter.ToInt16(packet, 8), RightY = BitConverter.ToInt16(packet, 10)
                    };
                    Check(vigem_target_x360_update(client, target, report), "Could not update the Xbox 360 controller");
                }
            }
        }
        catch (Exception error)
        {
            Console.WriteLine("ERR " + error.Message.Replace('\r', ' ').Replace('\n', ' '));
        }
        finally
        {
            if (attached)
            {
                vigem_target_x360_update(client, target, new Report());
                vigem_target_remove(client, target);
            }
            if (target != IntPtr.Zero)
                vigem_target_free(target);
            if (client != IntPtr.Zero)
                vigem_free(client);
        }
    }

    private static void Check(uint status, string message)
    {
        if (status != Success)
            throw new InvalidOperationException(message + " (0x" + status.ToString("X8") + ").");
    }
}
