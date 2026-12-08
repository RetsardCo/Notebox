Notebox by RetsardCo — Portable Edition
=======================================

IMPORTANT: Extract before launching
-----------------------------------
Extract the entire ZIP archive into a writable folder (for example,
D:\Apps\Notebox\ or E:\Notebox\ on a USB drive) before launching notebox.exe.
Do NOT double-click notebox.exe directly inside Windows Explorer's ZIP
preview window, because Windows only extracts a single file without
portable.flag.

How Portable Mode works
-----------------------
Because portable.flag sits next to notebox.exe, Notebox automatically:
- Stores your vault in:        <portable_folder>\vault\
- Stores WebView2 cache in:    <portable_folder>\runtime-cache\
- Never reads or modifies any Installed Notebox vault or Windows Registry
  configuration on the host PC.

If the portable folder is read-only or inside a protected system/installed
directory, Notebox refuses to start rather than falling back to local storage.

System Prerequisite
-------------------
Requires Windows 10 (1809+) or Windows 11 (x64) with Microsoft Edge WebView2
Runtime (x64) installed:
https://developer.microsoft.com/en-us/microsoft-edge/webview2/

Backup, Moving, Upgrading & Removal
-----------------------------------
- Backup:  Close Notebox completely, then copy the vault\ folder.
- Move:    Close Notebox completely, then move the whole portable folder.
- Upgrade: Close Notebox, back up vault\, extract the new ZIP overwriting
           notebox.exe and README-PORTABLE.txt while keeping portable.flag
           and vault\ intact.
- Remove:  Close Notebox completely and delete the portable folder.
