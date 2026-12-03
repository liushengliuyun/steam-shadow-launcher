# vendor/

Drop `Sandboxie-Plus-x64-*.exe` here before running `npm run portable`.

The build script copies it into `dist-portable/` next to the launcher, and the
launcher looks for it there at runtime (`download::find_bundled_installer`). If
it is present, installing Sandboxie needs no network access at all — that is the
difference between first run working and failing behind the Great Firewall.

The binaries are gitignored. Get one from:

- https://github.com/sandboxie-plus/Sandboxie/releases — asset `Sandboxie-Plus-x64-v<ver>.exe`
- or let the script fetch it: `npm run portable` with no local copy present
  (it queries the GitHub API, then downloads the asset).
