"""nxaiTick for Python: the chart core and the simulator through their C ABI, with ctypes.

    from nxaitick import Engine, Commands

The native libraries (libnxt_abi, libnxt_sim_abi) are found through NXAITICK_LIB_DIR, or the
target/release folder of a checkout. See README.md.
"""

from .engine import Engine, Frame, NxtError, abi_version
from .protocol import (
    Commands,
    Props,
    ProtocolError,
    Signal,
    Template,
    conformance_width,
    decode_display_list,
    decode_events,
)
from .sim import SimBar, SimConfig, Simulator, fixed, read_csv_bars

__all__ = [
    "Engine", "Frame", "NxtError", "abi_version", "Commands", "Props", "ProtocolError", "Signal", "Template",
    "conformance_width", "decode_display_list", "decode_events", "SimBar", "SimConfig", "Simulator", "fixed",
    "read_csv_bars",
]
