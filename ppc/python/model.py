import torch
import torch.nn as nn


class ByteTransformer(nn.Module):
    def __init__(self, d_model: int = 256, n_layer: int = 2, n_head: int = 4, d_ff: int = 512, vocab_size: int = 256, dropout: float = 0.1):
        super().__init__()
        self.token_emb = nn.Embedding(vocab_size, d_model)
        self.pos_emb = nn.Embedding(4096, d_model)
        encoder_layer = nn.TransformerEncoderLayer(d_model=d_model, nhead=n_head, dim_feedforward=d_ff, batch_first=True, dropout=dropout, activation="gelu")
        self.encoder = nn.TransformerEncoder(encoder_layer, num_layers=n_layer)
        self.norm = nn.LayerNorm(d_model)
        self.lm_head = nn.Linear(d_model, vocab_size)

    def forward(self, x: torch.Tensor):
        # x: (B, T) uint8
        x = x.long()
        b, t = x.shape
        pos = torch.arange(t, device=x.device).unsqueeze(0)
        h = self.token_emb(x) + self.pos_emb(pos)
        h = self.encoder(h)
        h = self.norm(h)
        logits = self.lm_head(h)
        return logits  # (B, T, 256)
