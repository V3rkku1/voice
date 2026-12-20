# Tiny stand-ins with the RVC ONNX interface, for tests only.
import onnx, sys
from onnx import helper as h, TensorProto as T, numpy_helper
import numpy as np
out = sys.argv[1]
# Encoder: source [1,1,N] -> [1,N/320,768] (mean of each 320-sample hop, copied to 768 channels)
g = h.make_graph([
    h.make_node("Reshape", ["source", "shape"], ["frames"]),
    h.make_node("ReduceMean", ["frames", "axes"], ["m"], keepdims=1),
    h.make_node("Mul", ["m", "ones"], ["feats"]),
], "vec", [h.make_tensor_value_info("source", T.FLOAT, [1, 1, "n"])],
   [h.make_tensor_value_info("feats", T.FLOAT, [1, "t", 768])],
   [numpy_helper.from_array(np.array([1, -1, 320], np.int64), "shape"),
    numpy_helper.from_array(np.array([2], np.int64), "axes"),
    numpy_helper.from_array(np.ones(768, np.float32), "ones")])
onnx.save(h.make_model(g, opset_imports=[h.make_opsetid("", 18)], ir_version=8), f"{out}/vec-768-layer-12.onnx")
# Voice: RVC export inputs -> audio [1,1,T*400] (40 kHz); each frame's samples = that frame's pitchf.
f = lambda n, t, s: h.make_tensor_value_info(n, t, s)
g = h.make_graph([
    h.make_node("Unsqueeze", ["pitchf", "ax"], ["p3"]),
    h.make_node("Mul", ["p3", "ones"], ["rep"]),
    h.make_node("Reshape", ["rep", "shape"], ["audio"]),
], "rvc", [f("phone", T.FLOAT, [1, "t", 768]), f("phone_lengths", T.INT64, [1]), f("pitch", T.INT64, [1, "t"]),
           f("pitchf", T.FLOAT, [1, "t"]), f("ds", T.INT64, [1]), f("rnd", T.FLOAT, [1, 192, "t"])],
   [f("audio", T.FLOAT, [1, 1, "s"])],
   [numpy_helper.from_array(np.array([2], np.int64), "ax"),
    numpy_helper.from_array(np.ones(400, np.float32), "ones"),
    numpy_helper.from_array(np.array([1, 1, -1], np.int64), "shape")])
onnx.save(h.make_model(g, opset_imports=[h.make_opsetid("", 18)], ir_version=8), f"{out}/test-voice.onnx")
