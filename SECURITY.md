# Security policy

WinTune changes per-user Windows settings and runs as administrator, so a
flaw in it can matter. Please report one privately.

## Reporting a vulnerability

Use GitHub's private reporting: the **Security** tab of this repository, then
**Report a vulnerability**. Do not open a public issue for a security problem.

Say what you found, the WinTune version (or commit) and the Windows version,
and how to reproduce it. The report stays private until a fix is out.

## Supported versions

Only the latest release, and `main`, get fixes.

## What counts

For example: a change WinTune makes outside the settings it shows, a write
that cannot be undone, a `.reg` backup or a store file that can be used to
run code, or a way to make WinTune act on another user's settings.
