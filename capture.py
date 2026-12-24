"""Renode capture sequence for Life.

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app life --script ../precursor-life/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_patterns.png")
    ctl.inject_line("")  # Enter: watch the film closely
    ctl.sleep(2.0)
    shot("02_running.png")
    ctl.timed_key("BackSpace", after=1.0)  # back to the opening page
    for _ in range(3):
        ctl.timed_key("Right", after=1.0)
    ctl.inject_line("")  # Enter: Gosper Gun
    ctl.sleep(2.0)
    shot("03_gosper_gun.png")
    return failures
