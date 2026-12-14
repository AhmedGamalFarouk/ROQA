using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Cap {
    [DllImport("gdi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr CreateDC(string lpszDriver, string lpszDevice, string lpszOutput, IntPtr lpInitData);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern bool DeleteDC(IntPtr hdc);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern IntPtr CreateCompatibleDC(IntPtr hdc);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern IntPtr CreateCompatibleBitmap(IntPtr hdc, int w, int h);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern IntPtr SelectObject(IntPtr hdc, IntPtr obj);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern bool BitBlt(IntPtr hdcDest, int nXDest, int nYDest, int w, int h, IntPtr hdcSrc, int nXSrc, int nYSrc, uint dwRop);

    [DllImport("gdi32.dll", SetLastError = true)]
    static extern bool DeleteObject(IntPtr obj);

    // The test monitor, in the same virtual-desktop pixels the probe and the mouse use. Still() refuses anything outside it.
    static int mx, my, mw, mh;
    static bool ready;
    public static void UseMonitor(int x, int y, int w, int h) { mx = x; my = y; mw = w; mh = h; ready = true; }

    // Copies a rectangle of the virtual desktop (the "DISPLAY" DC, so a monitor left of the primary has negative x).
    static Bitmap Grab(int x, int y, int w, int h) {
        if (!ready) throw new InvalidOperationException("Cap.UseMonitor was not called.");
        if (w <= 0 || h <= 0 || x < mx || y < my || x + w > mx + mw || y + h > my + mh)
            throw new ArgumentException(String.Format("Capture rectangle {0},{1} {2}x{3} is outside the test monitor {4},{5} {6}x{7}.", x, y, w, h, mx, my, mw, mh));
        IntPtr hdcSrc = CreateDC("DISPLAY", null, null, IntPtr.Zero);
        if (hdcSrc == IntPtr.Zero) throw new InvalidOperationException("Cannot open the display DC.");
        IntPtr hdcDest = CreateCompatibleDC(hdcSrc);
        IntPtr hBitmap = CreateCompatibleBitmap(hdcSrc, w, h);
        IntPtr hOld = SelectObject(hdcDest, hBitmap);
        bool copied = BitBlt(hdcDest, 0, 0, w, h, hdcSrc, x, y, 0x00CC0020);
        SelectObject(hdcDest, hOld);
        DeleteDC(hdcDest);
        DeleteDC(hdcSrc);
        if (!copied) { DeleteObject(hBitmap); throw new InvalidOperationException("The screen copy failed."); }
        Bitmap bmp = Image.FromHbitmap(hBitmap);
        DeleteObject(hBitmap);
        return bmp;
    }

    static byte[] Pixels(Bitmap bmp) {
        BitmapData d = bmp.LockBits(new Rectangle(0, 0, bmp.Width, bmp.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
        try {
            // A bitmap from an HBITMAP is bottom-up (negative stride): copy row by row from the signed stride.
            int row = bmp.Width * 4;
            byte[] raw = new byte[row * bmp.Height];
            for (int y = 0; y < bmp.Height; y++) Marshal.Copy(IntPtr.Add(d.Scan0, y * d.Stride), raw, y * row, row);
            return raw;
        } finally { bmp.UnlockBits(d); }
    }

    // True when every pixel is the backdrop gray (#696969) or every pixel is black: ROQA was not on screen or the copy failed.
    static bool Blank(byte[] raw) {
        bool gray = true, black = true;
        for (int i = 0; i < raw.Length && (gray || black); i += 4) {
            byte b = raw[i], g = raw[i + 1], r = raw[i + 2];
            if (r != 105 || g != 105 || b != 105) gray = false;
            if (r != 0 || g != 0 || b != 0) black = false;
        }
        return gray || black;
    }

    // mask: x,y,w,h quads (local to the still) that may change between the two copies, like the Media clock.
    static bool Same(byte[] a, byte[] b, int w, int h, int[] mask) {
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) {
                bool skip = false;
                if (mask != null)
                    for (int m = 0; m + 3 < mask.Length; m += 4)
                        if (x >= mask[m] && x < mask[m] + mask[m + 2] && y >= mask[m + 1] && y < mask[m + 1] + mask[m + 3]) { skip = true; break; }
                if (skip) continue;
                int i = (y * w + x) * 4;
                if (a[i] != b[i] || a[i + 1] != b[i + 1] || a[i + 2] != b[i + 2]) return false;
            }
        return true;
    }

    // One copy, validated before it is saved (animation frames, where settling would be wrong).
    public static void Raw(int x, int y, int w, int h, string path) {
        using (Bitmap bmp = Grab(x, y, w, h)) {
            if (Blank(Pixels(bmp))) throw new InvalidOperationException("Still is blank (backdrop or black): " + path);
            bmp.Save(path, ImageFormat.Png);
        }
    }

    // Two copies gapMs apart must match (outside the mask) before the still is validated and saved; ROQA has no ready
    // signal, so this is the settled check. It fails the still when the content still moves after timeoutMs.
    public static void Still(int x, int y, int w, int h, string path, int[] mask, int gapMs, int timeoutMs) {
        DateTime end = DateTime.UtcNow.AddMilliseconds(timeoutMs);
        Bitmap prev = Grab(x, y, w, h);
        while (true) {
            Thread.Sleep(gapMs);
            Bitmap cur = Grab(x, y, w, h);
            byte[] a = Pixels(prev), b = Pixels(cur);
            prev.Dispose();
            if (Same(a, b, w, h, mask)) {
                using (cur) {
                    // A still that is only the gray backdrop (#696969) or only black means ROQA was not on screen: fail, never keep it as evidence (r17).
                    if (Blank(b)) throw new InvalidOperationException("Still is blank (backdrop or black): " + path);
                    cur.Save(path, ImageFormat.Png);
                }
                return;
            }
            prev = cur;
            if (DateTime.UtcNow > end) { prev.Dispose(); throw new TimeoutException("Content still changing after " + timeoutMs + " ms: " + path); }
        }
    }

    // Region of a saved still as a SHA-256 hex string (the title-crop identity).
    public static string RegionHash(string path, int x, int y, int w, int h) {
        using (Bitmap bmp = new Bitmap(path)) {
            x = Math.Max(0, x); y = Math.Max(0, y);
            w = Math.Min(w, bmp.Width - x); h = Math.Min(h, bmp.Height - y);
            using (Bitmap part = bmp.Clone(new Rectangle(x, y, w, h), PixelFormat.Format32bppRgb)) {
                using (var sha = System.Security.Cryptography.SHA256.Create())
                    return BitConverter.ToString(sha.ComputeHash(Pixels(part))).Replace("-", "");
            }
        }
    }

    // Warm (accent-like: red well above blue) pixels per rail cell: the selected glyph is the only warm one at rest.
    // The Light theme marks it with its darkest ink instead: dark=true counts near-black pixels.
    // centres are cell x centres in the still, half the cell half-width, y/h the rail band.
    public static int[] WarmCells(string path, int y, int h, int[] centres, int half, bool dark) {
        int[] counts = new int[centres.Length];
        using (Bitmap bmp = new Bitmap(path)) {
            for (int i = 0; i < centres.Length; i++)
                for (int yy = Math.Max(0, y); yy < Math.Min(bmp.Height, y + h); yy++)
                    for (int xx = Math.Max(0, centres[i] - half); xx < Math.Min(bmp.Width, centres[i] + half); xx++) {
                        Color c = bmp.GetPixel(xx, yy);
                        if (dark) { if (0.2126 * c.R + 0.7152 * c.G + 0.0722 * c.B < 45) counts[i]++; }
                        else if (c.R - c.B >= 70 && c.R > c.G + 10) counts[i]++;
                    }
        }
        return counts;
    }

    // Mean x, count and mean y of the pixels within tol (per channel) of a colour in a band of a saved still: where a
    // solid-coloured icon sits. The centres are -1 when none match.
    public static int[] ColorCentre(string path, int y, int h, int r, int g, int b, int tol) {
        long sx = 0, sy = 0; int n = 0;
        using (Bitmap bmp = new Bitmap(path))
            for (int yy = Math.Max(0, y); yy < Math.Min(bmp.Height, y + h); yy++)
                for (int xx = 0; xx < bmp.Width; xx++) {
                    Color c = bmp.GetPixel(xx, yy);
                    if (Math.Abs(c.R - r) <= tol && Math.Abs(c.G - g) <= tol && Math.Abs(c.B - b) <= tol) { sx += xx; sy += yy; n++; }
                }
        return n == 0 ? new int[] { -1, 0, -1 } : new int[] { (int)(sx / n), n, (int)(sy / n) };
    }

    // Pixels that differ (any channel by more than thr) between two stills of equal size inside a box: count, then the
    // bounding box left, top, right, bottom (all -1 when none): what a hover painted.
    public static int[] DiffBox(string a, string b, int x, int y, int w, int h, int thr) {
        int n = 0, l = int.MaxValue, t = int.MaxValue, rr = -1, bb = -1;
        using (Bitmap p = new Bitmap(a)) using (Bitmap q = new Bitmap(b)) {
            if (p.Width != q.Width || p.Height != q.Height) throw new ArgumentException("Stills differ in size: " + a + " and " + b);
            for (int yy = Math.Max(0, y); yy < Math.Min(p.Height, y + h); yy++)
                for (int xx = Math.Max(0, x); xx < Math.Min(p.Width, x + w); xx++) {
                    Color c = p.GetPixel(xx, yy), d = q.GetPixel(xx, yy);
                    if (Math.Abs(c.R - d.R) > thr || Math.Abs(c.G - d.G) > thr || Math.Abs(c.B - d.B) > thr) {
                        n++; l = Math.Min(l, xx); t = Math.Min(t, yy); rr = Math.Max(rr, xx); bb = Math.Max(bb, yy);
                    }
                }
        }
        return n == 0 ? new int[] { 0, -1, -1, -1, -1 } : new int[] { n, l, t, rr, bb };
    }

    // Mean luma (0..255) of a region of a saved still: tells a light theme from a dark one.
    public static double MeanLuma(string path, int x, int y, int w, int h) {
        using (Bitmap bmp = new Bitmap(path)) {
            double sum = 0; long n = 0;
            for (int yy = y; yy < Math.Min(bmp.Height, y + h); yy++)
                for (int xx = x; xx < Math.Min(bmp.Width, x + w); xx++) {
                    Color c = bmp.GetPixel(xx, yy);
                    sum += 0.2126 * c.R + 0.7152 * c.G + 0.0722 * c.B; n++;
                }
            return n == 0 ? 0 : sum / n;
        }
    }
}

// Reads real Settings controls: the rail is a list box and the compact picker a combo box, so which page is open is a
// question to Windows, not a guess from pixels.
public static class Win {
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr data);
    delegate bool EnumProc(IntPtr h, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, ref RECT l);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(POINT p, uint flags);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int type, out uint x, out uint y);
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }

    // One line per descendant: handle|class|visible|id|left,top,right,bottom (screen)|text
    public static string[] Children(IntPtr parent) {
        var lines = new List<string>();
        EnumChildWindows(parent, (h, d) => {
            var cls = new StringBuilder(64); GetClassName(h, cls, 64);
            var txt = new StringBuilder(256); GetWindowText(h, txt, 256);
            RECT r; GetWindowRect(h, out r);
            lines.Add(String.Format("{0}|{1}|{2}|{3}|{4},{5},{6},{7}|{8}", h.ToInt64(), cls, IsWindowVisible(h) ? 1 : 0, GetDlgCtrlID(h), r.Left, r.Top, r.Right, r.Bottom, txt));
            return true;
        }, IntPtr.Zero);
        return lines.ToArray();
    }

    // Screen position of a window's client origin, "x,y,width,height" of the client area.
    public static string Client(IntPtr h) {
        POINT p; p.X = 0; p.Y = 0; ClientToScreen(h, ref p);
        RECT c; GetClientRect(h, out c);
        return String.Format("{0},{1},{2},{3}", p.X, p.Y, c.Right, c.Bottom);
    }

    public static uint MonitorDpi(int x, int y) {
        POINT p; p.X = x; p.Y = y;
        uint dx, dy;
        if (GetDpiForMonitor(MonitorFromPoint(p, 2), 0, out dx, out dy) != 0) return 0;
        return dx;
    }

    // List box (the rail): LB_GETCOUNT, LB_GETCURSEL, LB_GETTEXT, LB_GETITEMRECT (client coordinates of the list).
    public static int ListCount(IntPtr h) { return (int)SendMessage(h, 0x18B, IntPtr.Zero, IntPtr.Zero); }
    public static int ListSel(IntPtr h) { return (int)SendMessage(h, 0x188, IntPtr.Zero, IntPtr.Zero); }
    public static string ListText(IntPtr h, int i) {
        var s = new StringBuilder(256);
        int n = (int)SendMessage(h, 0x189, (IntPtr)i, s);
        return n < 0 ? null : s.ToString();
    }
    public static string ListItemRect(IntPtr h, int i) {
        RECT r = new RECT();
        if ((int)SendMessage(h, 0x198, (IntPtr)i, ref r) < 0) return null;
        return String.Format("{0},{1},{2},{3}", r.Left, r.Top, r.Right, r.Bottom);
    }
    // Combo box (the compact picker): CB_GETCOUNT, CB_GETCURSEL, CB_GETLBTEXT.
    public static bool ComboDropped(IntPtr h) { return (int)SendMessage(h, 0x157, IntPtr.Zero, IntPtr.Zero) != 0; }
    public static void ComboShow(IntPtr h, bool open) { SendMessage(h, 0x14F, open ? (IntPtr)1 : IntPtr.Zero, IntPtr.Zero); }
    public static int ComboCount(IntPtr h) { return (int)SendMessage(h, 0x146, IntPtr.Zero, IntPtr.Zero); }
    public static int ComboSel(IntPtr h) { return (int)SendMessage(h, 0x147, IntPtr.Zero, IntPtr.Zero); }
    public static string ComboText(IntPtr h, int i) {
        var s = new StringBuilder(256);
        int n = (int)SendMessage(h, 0x148, (IntPtr)i, s);
        return n < 0 ? null : s.ToString();
    }
}

public static class Mouse07 {
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr parent, int id);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
    public static IntPtr Backdrop() { return FindWindow(null, "ROQA evaluation gray backdrop"); }
    [StructLayout(LayoutKind.Sequential)] public struct Input { public uint type; public Mouse data; }
    [StructLayout(LayoutKind.Sequential)] public struct Mouse { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr extra; }
    [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    static void Send(uint flags, uint data) {
        var input = new Input { type = 0, data = new Mouse { dwFlags = flags, mouseData = data } };
        if (SendInput(1, new[] { input }, Marshal.SizeOf(typeof(Input))) != 1) {
            mouse_event(flags, 0, 0, data, UIntPtr.Zero);
        }
    }
    static void Send(uint flags) { Send(flags, 0); }
    // Origin of the test monitor: callers pass monitor-local coordinates.
    public static int Ox, Oy;
    public static void Move(int x, int y) { SetCursorPos(x + Ox, y + Oy); Send(1); }
    public static void Click(int x, int y) { Move(x, y); Thread.Sleep(60); Send(2); Thread.Sleep(35); Send(4); }
    // A held press and its release, for drags; Moving() moves with the button down.
    public static void Down(int x, int y) { Move(x, y); Thread.Sleep(60); Send(2); }
    public static void Up() { Send(4); }
    [StructLayout(LayoutKind.Sequential)] struct CursorInfo { public int size, flags; public IntPtr cursor; public int x, y; }
    [DllImport("user32.dll")] static extern bool GetCursorInfo(ref CursorInfo info);
    [DllImport("user32.dll")] static extern IntPtr LoadCursor(IntPtr instance, IntPtr name);
    // True while the system shows the plain arrow: a drag loop shows its own cursor instead.
    public static bool Arrow() { var c = new CursorInfo { size = Marshal.SizeOf(typeof(CursorInfo)) }; return GetCursorInfo(ref c) && c.cursor == LoadCursor(IntPtr.Zero, (IntPtr)32512); }
    public static void Right(int x, int y) { Move(x, y); Thread.Sleep(60); Send(8); Thread.Sleep(35); Send(16); }
    // One wheel turn of `notches` (negative scrolls down) with the pointer at the given monitor-local point.
    public static void Wheel(int x, int y, int notches) { Move(x, y); Thread.Sleep(60); Send(0x800, unchecked((uint)(notches * 120))); }
}
