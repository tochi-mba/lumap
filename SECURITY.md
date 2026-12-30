# Security Policy

Thank you for helping keep lumap and its users safe.

## Reporting a Vulnerability

Please do not open a public issue for security vulnerabilities.

Instead, report vulnerabilities privately through GitHub Security Advisories:
https://github.com/tochi-mba/lumap/security/advisories/new

Include a short description, steps to reproduce, the lumap version and OS, and any relevant
sanitized logs. Please remove API keys, camera passwords, and personal file paths before sharing.

## Trust Boundaries

- **Localhost IPC and lab API:** the Kinect depth helper (`lumap-kinect-bridge.exe`), optional
  assistant process, and `--lab` control server bind to loopback (`127.0.0.1`). The lab API
  requires a per-session token stored under the user's local app data folder.
- **Local network (LAN):** the optional phone remote and OSC endpoints are designed for a trusted
  private network. The Windows installer leaves the firewall rule unchecked by default and scopes
  it to the Private profile when selected.
- **Untrusted show files:** shows sent by others require explicit local user approval before
  opening network cameras, sending game OSC to localhost, reading widget files from disk, or
  fetching outside URLs. Credentials such as camera passwords and Home Assistant tokens stay on
  this computer and are never saved inside show files.

## Telemetry and Cloud Storage

lumap sends no telemetry and uploads no room scans, camera frames, or shows to any cloud
service. External requests occur only when you explicitly opt in (for example, checking for
updates, weather lookups, or using the optional AI Companion with your own API key).
