# Repository Branch Policy

This repository uses three long-lived RailDesk branches:

- `main` is the stable branch. Do not push directly to `main`, except for urgent hotfixes.
- `develop` is the working stabilization branch for fixes, bug hunting, and code hardening. Merge `develop` into `main` only after the code has stabilized.
- `unstable` tracks upstream server changes and is used to bring in new upstream features. Merge `unstable` into `develop` when the codebase enters a freeze and upstream updates are no longer being applied. Never merge `unstable` directly into `main`.

Prefer merge requests for branch promotion and keep protocol-facing compatibility changes explicit.
