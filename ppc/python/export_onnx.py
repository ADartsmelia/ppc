import argparse
import torch
from pathlib import Path
from model import ByteTransformer


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--ckpt", required=True)
    p.add_argument("--out", default="models/byte-tx-2l-256h.onnx")
    p.add_argument("--seq-len", type=int, default=512)
    args = p.parse_args()

    model = ByteTransformer()
    sd = torch.load(args.ckpt, map_location="cpu")
    model.load_state_dict(sd, strict=False)
    model.eval()

    dummy = torch.zeros(1, args.seq_len, dtype=torch.uint8)
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)

    torch.onnx.export(
        model,
        (dummy,),
        args.out,
        opset_version=17,
        input_names=["tokens"],
        output_names=["logits"],
        dynamic_axes={"tokens": {0: "batch", 1: "time"}, "logits": {0: "batch", 1: "time"}},
    )
    print(f"Exported ONNX to {args.out}")


if __name__ == "__main__":
    main()
