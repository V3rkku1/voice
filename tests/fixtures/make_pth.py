# Tiny stand-ins for the .pth converter test: a torch.save() checkpoint, the same in a zip, and a weight-free template.
import sys, zipfile, collections, torch, onnx
from onnx import helper as h, TensorProto as T
out = sys.argv[1]
w = collections.OrderedDict(w=torch.tensor([1.0, 2.0, 3.0]).half(), b=torch.tensor([0.5]).half(),
                            emb_g=None)
w["emb_g.weight"] = torch.tensor([[1.0, 2.0], [10.0, 20.0], [100.0, 200.0]]).half()  # 3 speakers; template keeps 1
del w["emb_g"]
torch.save({"weight": w, "config": [1, 2, 3], "version": "v2", "f0": 1}, f"{out}/tiny.pth")
with zipfile.ZipFile(f"{out}/tiny.zip", "w", zipfile.ZIP_DEFLATED) as z:
    z.write(f"{out}/tiny.pth", "model/tiny.pth")
    z.writestr("model/added.index", b"ignored")
init = lambda n, dims: h.make_tensor(n, T.FLOAT, dims, vals=[0.0] * (dims[0] * (dims[1] if len(dims) > 1 else 1)))
g = h.make_graph([
    h.make_node("Mul", ["x", "w"], ["a"]), h.make_node("Add", ["a", "b"], ["c"]),
    h.make_node("ReduceSum", ["emb_g.weight"], ["s"], keepdims=0), h.make_node("Add", ["c", "s"], ["y"]),
], "tiny", [h.make_tensor_value_info("x", T.FLOAT, [3])], [h.make_tensor_value_info("y", T.FLOAT, [3])],
   [init("w", [3]), init("b", [1]), init("emb_g.weight", [1, 2])])
for t in g.initializer:
    t.ClearField("float_data")  # weight-free, like the real templates
m = h.make_model(g, opset_imports=[h.make_opsetid("", 13)], ir_version=8)
import zlib
open(f"{out}/tiny-template.onnx.z", "wb").write(zlib.compress(m.SerializeToString(), 9))  # compressed like the real templates
