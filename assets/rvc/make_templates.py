# Exports weight-free RVC generator templates with RVC 2.2's own ONNX wrapper (run with sys.path at the RVC checkout).
import json, sys, torch, onnx
rvc, out = sys.argv[1], sys.argv[2]
sys.path.insert(0, rvc)
torch.jit.script = getattr(torch.jit, "script", lambda f: f)  # gone in new PyTorch; RVC only uses it as a decorator
from infer.lib.infer_pack.models_onnx import SynthesizerTrnMsNSFsidM
import infer.lib.infer_pack.models_onnx as mo
def _flow(self, x, x_mask, g=None, reverse=False):  # RVC 2.2 bug: Flip returns a tuple in reverse too
    for flow in (reversed(self.flows) if reverse else self.flows):
        r = flow(x, x_mask, g=g, reverse=reverse)
        x = r[0] if isinstance(r, tuple) else r
    return x
mo.ResidualCouplingBlock.forward = _flow
# Same math as RVC's relative attention, without int()/max() so the frame count stays symbolic (frames >= 16 > window + 1).
import torch.nn.functional as F
from infer.lib.infer_pack import attentions as at
def _rel_emb(self, rel, length):
    pad = length - (self.window_size + 1)
    return F.pad(rel, [0, 0, pad, pad, 0, 0])[:, : 2 * length - 1]
def _rel2abs(self, x):
    b, h, l, _ = x.size()
    x = F.pad(x, [0, 1, 0, 0, 0, 0, 0, 0]).reshape([b, h, l * 2 * l])
    return F.pad(x, [0, l - 1, 0, 0, 0, 0]).reshape([b, h, l + 1, 2 * l - 1])[:, :, :l, l - 1:]
def _abs2rel(self, x):
    b, h, l, _ = x.size()
    x = F.pad(x, [0, l - 1, 0, 0, 0, 0, 0, 0]).reshape([b, h, l * l + l * (l - 1)])
    return F.pad(x, [l, 0, 0, 0, 0, 0]).reshape([b, h, l, 2 * l])[:, :, :, 1:]
at.MultiHeadAttention._get_relative_embeddings = _rel_emb
at.MultiHeadAttention._relative_position_to_absolute_position = _rel2abs
at.MultiHeadAttention._absolute_position_to_relative_position = _abs2rel
for version, sr in [tuple(x.split("-")) for x in (sys.argv[3].split(",") if len(sys.argv) > 3 else ["v1-32k", "v1-40k", "v1-48k", "v2-32k", "v2-40k", "v2-48k"])]:
    path = f"{rvc}/configs/{version}/{sr}.json"
    try:
        c = json.load(open(path))
    except (FileNotFoundError, json.JSONDecodeError):
        c = json.load(open(f"{rvc}/configs/v1/{sr}.json"))  # RVC trains v2 40k with the v1 40k layout
    d, m = c["data"], c["model"]
    config = [d["filter_length"] // 2 + 1, c["train"]["segment_size"] // d["hop_length"], m["inter_channels"], m["hidden_channels"],
              m["filter_channels"], m["n_heads"], m["n_layers"], m["kernel_size"], m["p_dropout"], m["resblock"],
              m["resblock_kernel_sizes"], m["resblock_dilation_sizes"], m["upsample_rates"], m["upsample_initial_channel"],
              m["upsample_kernel_sizes"], 1, m["gin_channels"], d["sampling_rate"]]  # 1 speaker: the app always uses speaker 0
    net = SynthesizerTrnMsNSFsidM(*config, is_half=False, version=version).eval()
    ch = 256 if version == "v1" else 768
    args = (torch.rand(1, 200, ch), torch.tensor([200]).long(), torch.randint(5, 255, (1, 200)), torch.rand(1, 200) * 200, torch.LongTensor([0]), torch.rand(1, 192, 200))
    f = f"{out}/rvc-{version}-{sr}.onnx"
    t = torch.export.Dim("frames", min=16, max=4096)  # sizes stay symbolic: RVC's int()/max() calls froze them with the old exporter
    torch.onnx.export(net, args, f, dynamo=True, optimize=False, opset_version=18, external_data=False,
                      input_names=["phone", "phone_lengths", "pitch", "pitchf", "ds", "rnd"], output_names=["audio"],
                      dynamic_shapes=({1: t}, None, {1: t}, {1: t}, None, {2: t}))
    model = onnx.load(f)
    keys = set(net.state_dict())
    names = [i.name for i in model.graph.initializer]
    print(f, len(names), "inits;", sum(n in keys for n in names), "match state_dict;", [n for n in names if n not in keys][:5])
    # Drop the weights: the app fills them in from the user's .pth. Keep names, shapes and types.
    for t in model.graph.initializer:
        t.ClearField("raw_data"); t.ClearField("float_data"); t.ClearField("int64_data")
    import zlib, os
    open(f + ".z", "wb").write(zlib.compress(model.SerializeToString(), 9))  # the app stores templates compressed
    os.remove(f)
