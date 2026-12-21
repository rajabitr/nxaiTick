import ctypes, os, struct

lib = ctypes.CDLL(os.environ["NXAITICK_LIB"])  # the path of libnxt_abi
lib.nxt_input_reserve.restype = lib.nxt_display_ptr.restype = lib.nxt_events_ptr.restype = ctypes.c_void_p
def submit(engine, data):  # write the commands into the core's input buffer, then apply them
    ctypes.memmove(lib.nxt_input_reserve(engine, len(data)), data, len(data))
    return lib.nxt_input_submit(engine, len(data))
engine = lib.nxt_engine_new()
assert submit(engine, struct.pack("<HHI3fI", 0x0001, 0, 16, 800, 400, 1, 0)) == 0  # Resize
assert lib.nxt_render(engine) == 0
display = ctypes.string_at(lib.nxt_display_ptr(engine), lib.nxt_display_len(engine))
events = ctypes.string_at(lib.nxt_events_ptr(engine), lib.nxt_events_len(engine))
print(len(display), "bytes of display list,", len(events), "bytes of events")
lib.nxt_engine_free(engine)
