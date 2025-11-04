import argparse
import os
from pathlib import Path
import random
import torch
import torch.nn as nn
from torch.utils.data import Dataset, DataLoader
from model import ByteTransformer


class ByteStreamDataset(Dataset):
    def __init__(self, files, seq_len=512):
        self.files = files
        self.seq_len = seq_len
        self.buffers = []
        for f in files:
            try:
                self.buffers.append(Path(f).read_bytes())
            except Exception:
                pass
        self.total = sum(max(0, len(b) - 1) for b in self.buffers)

    def __len__(self):
        return max(1, self.total // self.seq_len)

    def __getitem__(self, idx):
        buf = random.choice(self.buffers)
        if len(buf) < self.seq_len + 1:
            pad = self.seq_len + 1 - len(buf)
            buf = buf + bytes([0]) * pad
        start = random.randint(0, len(buf) - self.seq_len - 1)
        x = torch.tensor(list(buf[start:start + self.seq_len]), dtype=torch.uint8)
        y = torch.tensor(list(buf[start + 1:start + 1 + self.seq_len]), dtype=torch.long)
        return x, y


def main():
    p = argparse.ArgumentParser()
    p.add_argument("data", nargs="+", help="Files or directories for training")
    p.add_argument("--seq-len", type=int, default=512)
    p.add_argument("--batch", type=int, default=32)
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--steps", type=int, default=2000)
    p.add_argument("--device", default="cuda" if torch.cuda.is_available() else "cpu")
    p.add_argument("--out", default="models/byte-tx-2l-256h.pt")
    args = p.parse_args()

    files = []
    for ip in args.data:
        pth = Path(ip)
        if pth.is_dir():
            for r, _, ns in os.walk(pth):
                for n in ns:
                    files.append(str(Path(r) / n))
        elif pth.is_file():
            files.append(str(pth))

    ds = ByteStreamDataset(files, seq_len=args.seq_len)
    dl = DataLoader(ds, batch_size=args.batch, shuffle=True, drop_last=True)

    model = ByteTransformer().to(args.device)
    opt = torch.optim.AdamW(model.parameters(), lr=args.lr)
    loss_fn = nn.CrossEntropyLoss()

    model.train()
    step = 0
    while step < args.steps:
        for xb, yb in dl:
            xb = xb.to(args.device)
            yb = yb.to(args.device)
            logits = model(xb)
            loss = loss_fn(logits.view(-1, 256), yb.view(-1))
            opt.zero_grad(set_to_none=True)
            loss.backward()
            opt.step()
            step += 1
            if step % 100 == 0:
                print(f"step {step} loss {loss.item():.4f}")
            if step >= args.steps:
                break

    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    torch.save(model.state_dict(), args.out)
    print(f"Saved checkpoint to {args.out}")


if __name__ == "__main__":
    main()
