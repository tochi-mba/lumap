//! The Windows helper that sets a webcam: `DirectShow`'s `IAMCameraControl` (focus, exposure)
//! and `IAMVideoProcAmp` (white balance, gain, mains frequency), reached from a hidden
//! `PowerShell` the way lumap's input helper is. One line in, one line out; it ends when lumap
//! does, because its input closes then. It can also say which country this computer is set to,
//! which tells the mains frequency.
//!
//! It finds the camera by the name or path ffmpeg opened it by, asks its driver object for the
//! two interfaces and lets go of it after every line. It never runs the camera, so whoever
//! streams from it is not disturbed, and it never opens the driver's settings window.

use super::controls::HelperControls;
use crate::live_input::input_inject::{line_helper, HelperStarter};
use std::sync::Arc;

/// `DirectShow`'s interfaces, as far as they are used, in the order of their methods.
const CS_TYPES: &str = r#"
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
[ComImport, Guid("29840822-5B84-11D0-BD3B-00A0C911CE86"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ILumapDevEnum {
    [PreserveSig] int CreateClassEnumerator(ref Guid type, out IEnumMoniker found, int flags);
}
[ComImport, Guid("55272A00-42CB-11CE-8135-00AA004BB851"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ILumapBag {
    [PreserveSig] int Read([MarshalAs(UnmanagedType.LPWStr)] string name, [In, Out, MarshalAs(UnmanagedType.Struct)] ref object value, IntPtr log);
    [PreserveSig] int Write([MarshalAs(UnmanagedType.LPWStr)] string name, [In, MarshalAs(UnmanagedType.Struct)] ref object value);
}
[ComImport, Guid("C6E13370-30AC-11D0-A18C-00A0C9118956"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ILumapLens {
    [PreserveSig] int GetRange(int what, out int min, out int max, out int step, out int usual, out int can);
    [PreserveSig] int Set(int what, int value, int how);
    [PreserveSig] int Get(int what, out int value, out int how);
}
[ComImport, Guid("C6E13360-30AC-11D0-A18C-00A0C9118956"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ILumapPicture {
    [PreserveSig] int GetRange(int what, out int min, out int max, out int step, out int usual, out int can);
    [PreserveSig] int Set(int what, int value, int how);
    [PreserveSig] int Get(int what, out int value, out int how);
}
"#;

const CS_CODE: &str = r#"
public static class LumapCamera {
    [DllImport("ole32.dll")] static extern int CreateBindCtx(int reserved, out IBindCtx context);
    static readonly string[] Keys = { "focus", "exposure", "gain", "white", "mains" };
    static readonly int[] Numbers = { 6, 4, 9, 7, 13 };
    static bool OnLens(int i) { return i < 2; }

    static string Spelled(string hex) {
        var text = new StringBuilder();
        for (int i = 0; i + 4 <= hex.Length; i += 4) text.Append((char)Convert.ToUInt16(hex.Substring(i, 4), 16));
        return text.ToString();
    }

    static bool Named(IMoniker device, string wanted) {
        IBindCtx context;
        if (CreateBindCtx(0, out context) >= 0) {
            try {
                string path;
                device.GetDisplayName(context, null, out path);
                if (path != null && path.Replace(':', '_') == wanted) return true;
            } catch (Exception) { }
            finally { Marshal.ReleaseComObject(context); }
        }
        object bag = null;
        try {
            Guid id = typeof(ILumapBag).GUID;
            device.BindToStorage(null, null, ref id, out bag);
            object name = null;
            return ((ILumapBag)bag).Read("FriendlyName", ref name, IntPtr.Zero) >= 0 && (name as string) == wanted;
        } catch (Exception) { return false; }
        finally { if (bag != null) Marshal.ReleaseComObject(bag); }
    }

    static object Open(string wanted) {
        object maker = Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("62BE5D10-60EB-11D0-BD3B-00A0C911CE86")));
        IEnumMoniker found = null;
        try {
            Guid cameras = new Guid("860BB310-5D01-11D0-BD3B-00A0C911CE86");
            if (((ILumapDevEnum)maker).CreateClassEnumerator(ref cameras, out found, 0) != 0 || found == null) return null;
            var one = new IMoniker[1];
            while (found.Next(1, one, IntPtr.Zero) == 0) {
                try {
                    if (!Named(one[0], wanted)) continue;
                    Guid filter = new Guid("56A86895-0AD4-11CE-B03A-0020AF0BA770");
                    object camera;
                    one[0].BindToObject(null, null, ref filter, out camera);
                    return camera;
                } finally { Marshal.ReleaseComObject(one[0]); }
            }
            return null;
        } finally {
            if (found != null) Marshal.ReleaseComObject(found);
            Marshal.ReleaseComObject(maker);
        }
    }

    static string Tell(object camera, int i) {
        int min, max, step, usual, can, value, how;
        if (OnLens(i)) {
            var lens = camera as ILumapLens;
            if (lens == null || lens.GetRange(Numbers[i], out min, out max, out step, out usual, out can) != 0) return null;
            if (lens.Get(Numbers[i], out value, out how) != 0) return null;
        } else {
            var picture = camera as ILumapPicture;
            if (picture == null || picture.GetRange(Numbers[i], out min, out max, out step, out usual, out can) != 0) return null;
            if (picture.Get(Numbers[i], out value, out how) != 0) return null;
        }
        return string.Format(CultureInfo.InvariantCulture, "{0},{1},{2},{3},{4},{5},{6},{7}",
            Keys[i], min, max, step, value, how & 1, can & 1, (can >> 1) & 1);
    }

    static int Put(object camera, int i, int value, int how) {
        if (OnLens(i)) {
            var lens = camera as ILumapLens;
            return lens == null ? -1 : lens.Set(Numbers[i], value, how);
        }
        var picture = camera as ILumapPicture;
        return picture == null ? -1 : picture.Set(Numbers[i], value, how);
    }

    static string Answer(string[] p) {
        if (p[0] == "T") return "OK";
        if (p[0] == "W") return "OK " + (Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Control Panel\International\Geo", "Name", "") as string);
        object camera = Open(Spelled(p[1]));
        if (camera == null) return "GONE";
        try {
            var said = new List<string>();
            for (int i = 0; i < Keys.Length; i++) {
                if (p[0] == "S") {
                    if (Keys[i] != p[2]) continue;
                    int code = Put(camera, i, int.Parse(p[3], CultureInfo.InvariantCulture), p[4] == "A" ? 1 : 2);
                    if (code < 0) return "NO " + code.ToString("X8", CultureInfo.InvariantCulture);
                }
                string one = Tell(camera, i);
                if (one != null) said.Add(one);
            }
            return ("OK " + string.Join(" ", said.ToArray())).Trim();
        } finally { Marshal.ReleaseComObject(camera); }
    }

    public static string Handle(string line) {
        try { return Answer(line.Trim().Split(' ')); }
        catch (Exception e) { return "NO " + Marshal.GetHRForException(e).ToString("X8", CultureInfo.InvariantCulture); }
    }
}
"#;

fn script() -> String {
    format!(
        "$ErrorActionPreference = 'Stop';\nAdd-Type -TypeDefinition @'\n{CS_TYPES}{CS_CODE}\n'@;\nwhile ($null -ne ($l = [Console]::In.ReadLine())) {{ [Console]::Out.WriteLine([LumapCamera]::Handle($l)); [Console]::Out.Flush(); }}"
    )
}

/// The controls of the webcam lumap opens by `device`.
pub(super) fn controls(device: &str) -> HelperControls {
    let start: HelperStarter = Arc::new(|| line_helper(&script()));
    HelperControls::new(device, start)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Compiles the helper and asks it for a sign of life. It looks for no camera. One that
    /// hangs is ended after a minute, which makes its line fail.
    #[test]
    fn the_camera_helper_compiles_and_answers() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        let mut helper = line_helper(&script()).unwrap();
        let end = helper.ender().unwrap();
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let limit = std::time::Duration::from_mins(1);
            if waiting.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                end();
            }
        });
        assert_eq!(helper.exchange("T").unwrap().trim(), "OK");
        // A line that makes no sense is answered too, and the helper lives on.
        assert!(helper.exchange("S").unwrap().starts_with("NO "));
        assert_eq!(helper.exchange("T").unwrap().trim(), "OK");
        assert!(helper.exchange("W").unwrap().starts_with("OK"));
        drop(done);
    }
}
