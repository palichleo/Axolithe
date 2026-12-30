"""A branch's last product added to the stream, inside the product itself where the layer can."""

import torch
import torch.nn.functional as F


def _joined(linear, value, residual, gate, act=None, own=True):
    """residual + gate * linear(act(value)).

    Inside the product when the layer is streamed and the gate is one value per channel (one
    timestep for the whole sequence). A gate per token (frames held by an image have their own
    timestep) is applied after it, in place when `own` says the stream is this block's."""
    streamed = hasattr(linear, 'location')
    if streamed and gate.numel() == residual.shape[-1]:
        return linear(value, act=act, residual=residual, gate=gate.reshape(-1))
    if act is not None and not streamed:
        value, act = F.gelu(value, approximate='tanh'), None
    result = linear(value, act=act) if streamed else linear(value)
    return residual.addcmul_(result, gate) if own else torch.addcmul(residual, result, gate)
