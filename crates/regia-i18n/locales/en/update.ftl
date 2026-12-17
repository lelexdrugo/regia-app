# The CLI's `self-update`, then the app's notice of an update.

update-current = { -product } { $version } is the latest version.
update-available = Version { $version } is available: run `self-update` without `--check` to install it.
update-installed = Installed version { $version }: the next command runs it.
update-with-the-app = This copy of the command line came with the app: the app installs its updates.

## The app's notice of an update, in the window's corner (#834).

update-ready = { -product } { $version } is ready
update-restart = Restart to update
update-later = Later
update-installing = Installing the update…
update-install-failed = Couldn't install the update. Try again later.
update-close = Close
