"""simpanel: the requests the desktop simulator's control panel sends to
duo-wc's control socket, without GTK (scripts/sim/duo-sim-panel is the
window). Postures go the way duo-posed sends them on the phone: the posture
name, then the pose its posture table gives (sensors/duo-posed/posepolicy.py),
or both panels off for a closed phone."""

import importlib.machinery
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(REPO, "sensors", "duo-posed"))
import posepolicy as pp  # noqa: E402

#: Microsoft's posture names, as duo-posed forwards them.
POSTURES = tuple(name for name in pp.POSTURE_POSE if name not in ("unknown", "undetermined"))
#: The simulated panels, left to right.
PANELS = ("DSI-1", "DSI-2")
#: The power key's presses (duo-wc's sim_power_key).
PRESSES = ("short", "long")


def posture(name):
    """`set_posture` for a posture name."""
    if name not in POSTURES:
        raise ValueError("not a posture: %s" % name)
    return {"request": "set_posture", "posture": name}


def rotation(output, degrees):
    """`set_rotation` for a panel."""
    if output not in PANELS:
        raise ValueError("not a panel: %s" % output)
    if degrees not in pp.ROTATIONS:
        raise ValueError("a rotation is one of %s, not %s" % (pp.ROTATIONS, degrees))
    return {"request": "set_rotation", "output": output, "rotation": degrees}


def hinge_gap(on):
    """`set_hinge_gap`."""
    return {"request": "set_hinge_gap", "gap": "on" if on else "off"}


def power(press):
    """`sim_power_key` (simulator builds of duo-wc)."""
    if press not in PRESSES:
        raise ValueError("a press is short or long, not %s" % press)
    return {"request": "sim_power_key", "press": press}


def posture_requests(name, state, was_closed):
    """Everything duo-posed sends for a new posture, given duo-wc's state
    (`get_state`'s pose, active_output, blanked) and whether the phone was
    closed before: the posture, then the pose (or both panels off)."""
    steps = [posture(name)]
    outputs = {"left": PANELS[0], "right": PANELS[1]}
    if state.get("active_output"):
        outputs["active"] = state["active_output"]
    pose = pp.pose_from_posture(name, outputs)
    blanked = bool(state.get("blanked"))
    if pose is None:
        return steps
    if pose == "blank":
        if not blanked:
            steps.append({"request": "set_power", "output": "all", "power": "off"})
        return steps
    if blanked and not was_closed:
        # The screen is dark for another reason: the pose waits for it.
        return steps
    kind, _, out = pose.partition(" ")
    if state.get("pose") != pose:
        step = {"request": "set_pose", "pose": kind}
        if out:
            step["output"] = out
        steps.append(step)
    elif blanked:
        steps.append({"request": "set_power", "output": "all", "power": "on"})
    return steps


def send(sock, request):
    """One request out (one JSON line), one reply in (one JSON line)."""
    sock.sendall((json.dumps(dict(request, id=1)) + "\n").encode())
    buffer = b""
    while b"\n" not in buffer:
        chunk = sock.recv(65536)
        if not chunk:
            break
        buffer += chunk
    return json.loads(buffer.split(b"\n")[0] or b"{}")


def duoctl():
    """duo-wc's own client (compositor/duo-wc/dist/duoctl), for its trusted
    connection: the session's trust factory (DUO_WC_TRUST_FD) when there is
    one, else the control socket."""
    path = os.path.join(REPO, "compositor", "duo-wc", "dist", "duoctl")
    loader = importlib.machinery.SourceFileLoader("duoctl", path)
    spec = importlib.util.spec_from_loader("duoctl", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module
