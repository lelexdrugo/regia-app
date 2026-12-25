# Measure the app

`app-measure` measures the whole app against its targets and says how far each number can be trusted. It takes about five minutes. Windows of the app open and close by themselves meanwhile.

| | What it measures |
|---|---|
| T1 | From the launch to the first page, warm: the median of 10 launches |
| T2 | From the launch to the first brief, on a real tracker: the median of 5 |
| T3 | The memory of the app and its webview, 60 s after the brief is whole; with `--rest 3600`, an hour later too, and how much it grew |
| T4 | The size of the packages in a folder |
| T7 | `regia --version`, from start to end: the median of 10 |

The thresholds are in [`crates/regia-conformance/targets.json`](../crates/regia-conformance/targets.json) and nowhere else. The table the command prints shows them.

## What you need

- git, Rust, Node.js and Tauri's system packages, as in the README's [build section](../README.md#build-it-yourself).
- For T2, a [GitHub CLI](https://cli.github.com) signed in to an account that can read the tracker (`gh auth status`), and the folder of the dossier that names it. Without them, leave `--home` out: the app then opens its guided setup, and T2 is not measured.

On Windows with WSL, clone into the Linux home, not under `/mnt/c`. The app's window opens on the Windows desktop.

On Linux, run it from a terminal of the desktop session. Where there is no session bus (`echo $DBUS_SESSION_BUS_ADDRESS` prints nothing), the app waits half a minute for its first page: put `dbus-run-session --` before the command.

## Run it

From the root of the clone, build the app as it ships, with the feature that lets its page say when it is there:

```sh
(cd app/ui && npm ci --ignore-scripts && npm run build)
cargo build --release --locked -p regia-cli
cargo build --release --locked -p regia-app --features measure
cargo build --locked -p regia-cli -p regia-conformance --bins
```

In PowerShell, the first line is `Push-Location app\ui; npm ci --ignore-scripts; npm run build; Pop-Location`.

Close what you can, plug a laptop in, and leave the machine alone until the command ends. With `--rest 3600`, set it not to sleep.

```sh
./target/debug/app-measure --home <folder of the dossier>
```

On Windows it is `.\target\debug\app-measure.exe`. Then check the tool itself, which takes two minutes:

```sh
./target/debug/app-measure --sanity
```

It launches the app as it is and the same app slowed down and made heavier by a known amount, in turn. `PASS` means that the tool saw about that amount. On `FAIL`, the numbers do not count.

For the packages, download them from a run of the `release` workflow (`gh run download <run> --dir <folder>`) and add `--packages <folder>`. `--help` lists the other options.

## Read the result

The table has one row per target. Its verdict is one of these:

- **met** or **MISSED**: the machine was quiet and the method was followed.
- **not a reference**, with the reason: the number is there to read, and nothing is judged. The reasons are a busy machine (more than 20 % of the processor taken by others before or after the series, or a build under way), a CI runner, WSL, a virtual machine, a synthetic tracker, a debug build, or fewer launches than the method's.
- **not measured** or **FAILED**, with what was missing or went wrong.

T4 always has a verdict: a size does not depend on the machine.

## What to send back

The whole output of both commands. It holds times, sizes, the names of the packages, the system's version, the processor's name and the memory. It holds no title of the tracker, no path, no user name and no host name.

## What it does to your machine

- It only reads the tracker. The app runs with a state and a configuration of its own, under `target/`, so its controller is off and your own settings are not touched.
- Each launch of the app asks GitHub for a newer release, as the app always does. Without an account GitHub answers 60 times an hour, so after a few runs that check fails. It changes none of the times.
- A page counts as «there» when it is in the page's document, not when it is painted on the screen. A covered window paints nothing, and its times are still right.
- On Windows, T1 and T2 hold the way the tool starts the app, which keeps its processes together so as to end them all: forty milliseconds at most. They err on the slow side. T7 is started as a shell starts it.
- On T3, the memory is what each system calls the memory of a process alone: Private Bytes on Windows, `phys_footprint` on macOS, PSS on Linux, added over the app and its webview's processes.
- The build for measuring leaves out one thing the app does once a minute, the reading of the host app's finished tabs, since that reading can close them.
- Never give that build to anyone: rebuild without `--features measure`, or install a package. The packages never have the feature.
