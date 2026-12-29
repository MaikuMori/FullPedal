# Security

FullPedal sends keystrokes and mouse input to other apps, runs commands you configure, and installs its own updates. Problems in any of those are in scope, as is anything that lets another program or a network attacker make FullPedal do something you didn't set up.

Only the latest release gets security fixes.

## Reporting

Report privately through [GitHub's private vulnerability reporting](https://github.com/MaikuMori/FullPedal/security/advisories/new). Please don't open a public issue.

## Updates

The app downloads `latest.json` and its minisign signature from the latest GitHub release, checks the signature against the key built into the app, and only then reads it. The manifest lists each package's SHA-256, which the app checks after downloading. On macOS it also checks that the new app is signed by the same developer team as the running one.
