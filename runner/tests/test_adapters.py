"""The LoRAs of every kind, on layers made up here: what a layer computes with them, beside the formula of their authors
written out in 64-bit floats on whole matrices (LyCORIS 1e08077, PEFT ffbece5: see runner/models/adapters). On the
processor, no file of weights but those written here."""

import contextlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import torch
from safetensors.torch import save_file

from runner.models import adapters
from runner.models import pool as weights
from runner.models.residency import open_store
from runner.tests.test_precision import fp8, int8, processor

ROWS, COLUMNS = 32, 256
F64 = torch.float64


def random(*shape, size=0.05):
    return torch.randn(*shape) * size


def cayley(q):
    """(I + q)(I - q)^-1 of each block."""
    one = torch.eye(q.shape[-1], dtype=F64)
    return (one + q) @ torch.linalg.inv(one - q)


def lora():
    down, up = random(4, COLUMNS), random(ROWS, 4)
    held = {'lora_down.weight': down, 'lora_up.weight': up, 'alpha': torch.tensor(2.0)}
    return held, lambda w: w + up.double() @ down.double() * (2 / 4)


def lora_of_peft():
    down, up = random(4, COLUMNS), random(ROWS, 4)
    return {'lora_A.weight': down, 'lora_B.weight': up}, lambda w: w + up.double() @ down.double()


def loha(rank=3):
    a1, b1, a2, b2 = (
        random(ROWS, rank, size=0.3),
        random(rank, COLUMNS),
        random(ROWS, rank),
        random(rank, COLUMNS, size=1),
    )
    held = dict(hada_w1_a=a1, hada_w1_b=b1, hada_w2_a=a2, hada_w2_b=b2, alpha=torch.tensor(1.5))
    return held, lambda w: w + (a1.double() @ b1.double()) * (a2.double() @ b2.double()) * (1.5 / rank)


def loha_wide():
    """Of ranks whose product is more than the matrix is wide."""
    return loha(rank=24)


def lokr():
    w1, a, b = random(4, 8, size=0.5), random(8, 2, size=0.5), random(2, 32, size=0.5)
    held = dict(lokr_w1=w1, lokr_w2_a=a, lokr_w2_b=b, alpha=torch.tensor(1.0))
    return held, lambda w: w + torch.kron(w1.double(), a.double() @ b.double()) * (1 / 2)


def lokr_of_two_products():
    a1, b1, a2, b2 = random(4, 2), random(2, 8, size=1), random(8, 2, size=1), random(2, 32, size=1)
    held = dict(lokr_w1_a=a1, lokr_w1_b=b1, lokr_w2_a=a2, lokr_w2_b=b2, alpha=torch.tensor(2.0))
    return held, lambda w: w + torch.kron(a1.double() @ b1.double(), a2.double() @ b2.double())


def lokr_whole():
    """Both halves whole: the alpha, of no rank, says nothing."""
    w1, w2 = random(4, 8, size=0.5), random(8, 32)
    held = dict(lokr_w1=w1, lokr_w2=w2, alpha=torch.tensor(9999.0))
    return held, lambda w: w + torch.kron(w1.double(), w2.double())


def glora():
    a1, a2, b1, b2 = random(COLUMNS, 4, size=0.2), random(4, COLUMNS, size=0.2), random(ROWS, 4), random(4, COLUMNS)
    held = {'a1.weight': a1, 'a2.weight': a2, 'b1.weight': b1, 'b2.weight': b2, 'alpha': torch.tensor(2.0)}
    a1, a2, b1, b2 = (value.double() for value in (a1, a2, b1, b2))
    return held, lambda w: w + (w @ a1 @ a2 + b1 @ b2) * (2 / 4)


def oft(bound=0.0):
    blocks, factor = random(8, 4, 4, size=0.2), 1 + random(ROWS, 1)
    held = dict(oft_blocks=blocks, rescale=factor, alpha=torch.tensor(bound))
    q = blocks.double() - blocks.double().transpose(1, 2)
    if bound:
        q = q * min(1.0, bound * ROWS / (float(q.norm()) + 1e-8))

    def expected(w):
        turned = torch.einsum('knm,kn...->km...', cayley(q), w.view(8, 4, COLUMNS)).reshape(ROWS, COLUMNS)
        return factor.double() * turned

    return held, expected


def oft_bounded():
    return oft(bound=0.01)


def boft():
    blocks = random(3, 8, 4, 4, size=0.2)
    turns = cayley(blocks.double() - blocks.double().transpose(-1, -2))

    def expected(w):
        for stage in range(3):
            apart = 2**stage * 2
            w = w.unflatten(0, (-1, 2, apart)).transpose(1, 2).flatten(0, 2).unflatten(0, (-1, 4))
            w = torch.einsum('bij,bj...->bi...', turns[stage], w)
            w = w.flatten(0, 1).unflatten(0, (-1, apart, 2)).transpose(1, 2).flatten(0, 2)
        return w

    return dict(oft_blocks=blocks), expected


def triangles(values, size):
    q = torch.zeros(len(values), size, size, dtype=F64)
    rows, columns = torch.triu_indices(size, size, 1)
    q[:, rows, columns] = values.double()
    return q - q.transpose(1, 2)


def oft_of_peft(series=True, count=COLUMNS // 4):
    values = random(count, 6, size=0.1)
    q = triangles(values, 4).repeat(COLUMNS // 4 // count, 1, 1)
    if series:
        turns = torch.eye(4, dtype=F64) + 2 * q + 2 * q @ q + 2 * q @ q @ q + q @ q @ q @ q
    else:
        turns = cayley(-q)
    said = dict(use_cayley_neumann=series, num_cayley_neumann_terms=5, coft=False)
    note = {'lora_adapter_metadata': json.dumps({'transformer.' + key: value for key, value in said.items()})}
    return {'oft_R.weight': values}, lambda w: w @ torch.block_diag(*turns).t(), note


def oft_of_peft_exact():
    return oft_of_peft(series=False)


def boft_of_peft():
    """The rotations of PEFT, its permutations written as matrices the way it does (block_butterfly_perm)."""
    size, count, stages = 4, COLUMNS // 4, 3
    blocks, factor = random(stages, count, size, size, size=0.2), 1 + random(ROWS, 1)
    turned = torch.eye(COLUMNS, dtype=F64)
    for stage in range(stages):
        within, half = COLUMNS // (count // 2**stage), size // 2
        pieces = torch.arange(within).view(-1, half)
        moved = torch.cat([pieces[0::2], pieces[1::2]]).flatten()
        order = torch.cat([moved + first for first in range(0, COLUMNS, within)])
        order = torch.eye(COLUMNS, dtype=F64)[order]
        skew = (blocks[stage].double() - blocks[stage].double().transpose(1, 2)) / 2
        turned = order @ torch.block_diag(*cayley(-skew)) @ order.t() @ turned
    return dict(boft_R=blocks, boft_s=factor), lambda w: w @ turned.t() * factor.double()


def ia3():
    more = random(ROWS)
    held = {'weight': more, 'on_input': torch.tensor(0)}
    return held, lambda w: w * (1 + more.double()[:, None])


def ia3_of_inputs():
    factor = 1 + random(1, COLUMNS)
    return dict(ia3_l=factor), lambda w: w * factor.double()


def difference():
    diff = random(ROWS, COLUMNS, size=0.01)
    return dict(diff=diff), lambda w: w + diff.double()


def lengthened(kind, length, axis):
    """DoRA over another kind, its lengths under the name `length`."""

    def made():
        held, plain = kind()
        lengths = 1.6 + random(*((ROWS, 1) if axis == 1 else (1, COLUMNS)))
        lengths = lengths if axis == 1 else lengths / 3
        held = {**held, length: lengths.flatten() if length != 'dora_scale' else lengths}

        def expected(w):
            moved = plain(w)
            return moved * lengths.double() / moved.norm(dim=axis, keepdim=True)

        return held, expected

    return made


KINDS = {
    'LoRA': lora,
    'LoRA of PEFT': lora_of_peft,
    'LoHa': loha,
    'LoHa, wide': loha_wide,
    'LoKr': lokr,
    'LoKr of two products': lokr_of_two_products,
    'LoKr, whole': lokr_whole,
    'GLoRA': glora,
    'OFT': oft,
    'OFT, bounded': oft_bounded,
    'BOFT': boft,
    'OFT of PEFT, one block': lambda: oft_of_peft(count=1),
    'OFT of PEFT': oft_of_peft,
    'OFT of PEFT, exact': oft_of_peft_exact,
    'BOFT of PEFT': boft_of_peft,
    'IA3': ia3,
    'IA3 of the inputs': ia3_of_inputs,
    'difference': difference,
    'DoRA': lengthened(lora, 'dora_scale', 1),
    'DoRA of the inputs': lengthened(lora, 'dora_scale', 0),
    'DoRA of PEFT': lengthened(lora_of_peft, 'lora_magnitude_vector', 1),
    'DoRA of ai-toolkit': lengthened(lora_of_peft, 'magnitude', 1),
    'LoHa and DoRA': lengthened(loha, 'dora_scale', 1),
    'LoKr and DoRA': lengthened(lokr, 'dora_scale', 1),
    'LoKr and DoRA of the inputs': lengthened(lokr, 'dora_scale', 0),
}
# Those whose strength brings each turn or factor nearer to none, not the whole matrix in a straight line.
BY_PARTS = ('BOFT', 'OFT', 'OFT, bounded', 'BOFT of PEFT')


class Layers(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(11)
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.count = 0

    def store(self, tensors, note=None):
        self.count += 1
        path = Path(self.folder.name) / f'{self.count}.safetensors'
        save_file({key: value.contiguous().clone() for key, value in tensors.items()}, str(path), metadata=note)
        store = open_store(str(path), resident=False)
        self.addCleanup(store.close)
        return store

    @contextlib.contextmanager
    def model(self, held, loras, called=None, dtype=torch.float32, share=0):
        """The layers of a model whose file holds `held`, with these LoRAs: [(tensors, strength, note)]."""
        stores = {'model': self.store(held)}
        for index, (tensors, _strength, note) in enumerate(loras):
            stores[f'lora-{index}'] = self.store(tensors, note)
        strengths = [(f'lora-{index}', strength) for index, (_tensors, strength, _note) in enumerate(loras)]
        pool = weights.WeightPool(stores, share, adapters=strengths, called=called)
        pool.device = 'cpu'
        for index in range(len(loras)):
            files = [adapters.described(stores[name]) for name in (f'lora-{index}', 'model')]
            adapters.check(*files, called)
        layers = {}
        with torch.device('meta'):
            for key, value in held.items():
                if key.endswith('.weight') and value.ndim == 2:
                    stem = key.removesuffix('.weight')
                    layers[stem.replace('.', '-')] = torch.nn.Linear(
                        value.shape[1], value.shape[0], stem + '.bias' in held
                    )
            model = torch.nn.ModuleDict(layers)
        names = {}
        for stem in layers:
            for leaf in ('weight', 'bias'):
                key = stem.replace('-', '.') + '.' + leaf
                names[f'{stem}.{leaf}'] = ('model', key, None)
        with processor(pool):
            yield weights.load_streamed(model, names, pool), pool

    def matrix(self, layer, columns=COLUMNS, **given):
        """What a layer computes, as its matrix."""
        return layer(torch.eye(columns), **given).t().double()

    def close(self, got, expected, within):
        self.assertEqual(got.shape, expected.shape)
        self.assertLess(float((got - expected).norm() / expected.norm()), within)


class KindTest(Layers):
    def test_every_kind_is_the_formula_of_its_authors_at_any_strength(self):
        for name, kind in KINDS.items():
            torch.manual_seed(5)
            weight = random(ROWS, COLUMNS, size=0.1)
            held, expected, *note = kind()
            held = {'diffusion_model.blocks.0.proj.' + key: value for key, value in held.items()}
            whole = expected(weight.double())
            self.assertGreater(float((whole - weight).norm() / weight.norm()), 1e-3, name + ' changes something')
            for strength in (1.0, 0.0, 0.6, -0.8):
                if name in BY_PARTS and strength not in (0.0, 1.0):
                    continue
                with self.subTest(name, strength=strength):
                    loras = [(held, strength, *(note or [None]))]
                    with self.model({'blocks.0.proj.weight': weight}, loras) as (model, pool):
                        got = self.matrix(model['blocks-0-proj'])
                        self.assertEqual(pool.applied(), {'lora-0': 1})
                    wanted = weight.double() + (whole - weight.double()) * strength
                    self.close(got - weight, wanted - weight, 2e-4) if strength else self.close(got, wanted, 1e-6)

    def test_a_turn_at_half_strength_is_brought_half_way_to_none(self):
        # As LyCORIS does for BOFT, stage by stage; a factor of each output goes the same way.
        torch.manual_seed(5)
        weight = random(ROWS, COLUMNS, size=0.1)
        blocks, factor = random(8, 4, 4, size=0.2), 1 + random(ROWS, 1)
        turns = cayley(blocks.double() - blocks.double().transpose(1, 2))
        half = 0.5 * turns + 0.5 * torch.eye(4, dtype=F64)
        turned = torch.einsum('knm,kn...->km...', half, weight.double().view(8, 4, COLUMNS)).reshape(ROWS, COLUMNS)
        loras = [({'a.oft_blocks': blocks, 'a.rescale': factor}, 0.5, None)]
        with self.model({'a.weight': weight}, loras) as (model, _pool):
            self.close(self.matrix(model['a']), turned * (0.5 + 0.5 * factor.double()), 1e-5)

    def test_every_kind_is_the_same_beside_weights_of_16_and_8_bits(self):
        # What a LoRA adds, told from what the layer computes with and without it, beside each way a file keeps the
        # weight. (The rows are small and many: 8-bit integers round what they read as well.)
        torch.manual_seed(5)
        weight = random(ROWS, COLUMNS, size=0.1)
        rows = random(512, COLUMNS, size=1.0)
        scaled, scale = fp8(weight)
        integers, steps = int8(weight, 0)
        kept = {
            'BF16': {'weight': weight.to(torch.bfloat16)},
            'FP8': {'weight': scaled, 'weight_scale': scale},
            'INT8': {'weight': integers, 'weight_scale': steps},
        }
        for form, file in kept.items():
            file = {'a.' + key: value for key, value in file.items()}
            for name, kind in KINDS.items():
                torch.manual_seed(6)
                held, expected, *note = kind()
                with self.subTest(name, form=form):
                    loras = [({'a.' + key: value for key, value in held.items()}, 1.0, *(note or [None]))]
                    with self.model(file, loras) as (model, pool):
                        own = pool._plain('a.weight').double()
                        got = model['a'](rows.to(torch.bfloat16)).double()
                    wanted = rows.double() @ expected(own).t()
                    self.close(got, wanted, 0.02)

    def test_melted_in_8_bits_a_lora_would_lose_what_it_keeps_beside_the_weight(self):
        torch.manual_seed(5)
        weight, up, down = random(256, COLUMNS), random(256, 8), random(8, COLUMNS)
        added = up @ down
        added = added * (0.03 * weight.norm() / added.norm())
        plain = lambda matrix: (lambda whole, scale: whole.float() * scale)(*int8(matrix, 0))  # noqa: E731
        melted = plain(plain(weight) + added) - plain(weight)
        pair = {'a.lora_A.weight': down, 'a.lora_B.weight': up * (added.norm() / (up @ down).norm())}
        with self.model({'a.weight': torch.zeros(256, COLUMNS)}, [(pair, 1.0, None)]) as (model, _pool):
            beside = model['a'](torch.eye(COLUMNS, dtype=torch.bfloat16)).t().float()
        lost = [float((one - added).norm() / added.norm()) for one in (melted, beside)]
        self.assertGreater(lost[0], 0.2)
        self.assertLess(lost[1], 0.01)

    def test_the_kinds_of_several_files_add_up_whatever_their_order(self):
        torch.manual_seed(5)
        weight, bias = random(ROWS, COLUMNS, size=0.1), random(ROWS)
        made = [(name, *KINDS[name]()[:2]) for name in ('LoRA', 'LoKr', 'DoRA', 'LoHa', 'difference', 'IA3')]
        strengths = (1.0, 0.5, 0.7, -0.4, 0.3, 0.9)
        loras = [
            ({'a.' + key: value for key, value in held.items()}, one, None)
            for (_, held, _), one in zip(made, strengths)
        ]
        whole = weight.double()
        for (_, _, expected), strength in zip(made, strengths):
            whole = whole + (expected(weight.double()) - weight.double()) * strength
        file = {'a.weight': weight, 'a.bias': bias}
        for order in (loras, loras[::-1]):
            with self.model(file, order) as (model, _pool):
                rows, residual, gate = random(7, COLUMNS), random(7, ROWS), torch.rand(ROWS)
                wanted = rows.double() @ whole.t() + bias.double()
                self.close(model['a'](rows).double(), wanted, 1e-5)
                # At the end of a branch, summed into the stream.
                summed = model['a'](rows, residual=residual, gate=gate).double()
                self.close(summed, residual.double() + gate.double() * wanted, 1e-5)

    def test_what_goes_with_the_product_goes_with_every_kind(self):
        # An activation on the way in, a gate and a stream on the way out: in the kernel of 8-bit integers or apart.
        torch.manual_seed(5)
        weight, bias = random(ROWS, COLUMNS, size=0.1), random(ROWS)
        integers, steps = int8(weight, 0)
        file = {'a.weight': integers, 'a.weight_scale': steps, 'a.bias': bias}
        rows = random(256, COLUMNS, size=1.0)
        residual, gate = random(256, ROWS, size=1.0), torch.rand(ROWS)
        read = torch.nn.functional.gelu(rows, approximate='tanh')
        for name in ('LoRA', 'LoKr', 'DoRA', 'DoRA of the inputs', 'OFT', 'BOFT of PEFT', 'IA3 of the inputs'):
            held, expected, *_ = KINDS[name]()
            with self.subTest(name):
                with self.model(file, [({'a.' + key: value for key, value in held.items()}, 1.0, None)]) as (
                    model,
                    pool,
                ):
                    whole = expected(pool._plain('a.weight').double())
                    got = model['a'](rows, act='gelu_tanh', residual=residual, gate=gate).double()
                wanted = residual.double() + gate.double() * (read.double() @ whole.t() + bias.double())
                self.close(got, wanted, 0.02)

    def test_a_bias_goes_with_its_layer(self):
        torch.manual_seed(5)
        weight, bias, more = random(ROWS, COLUMNS), random(ROWS), random(ROWS)
        down, up, factor = random(4, COLUMNS), random(ROWS, 4), 1 + random(ROWS, 1)
        rows = torch.zeros(1, COLUMNS)
        for tensors, wanted in (
            ({'a.diff_b': more}, bias + 0.5 * more),
            ({'a.lora_A.weight': down, 'a.lora_B.weight': up, 'a.lora_B.bias': more}, bias + 0.5 * more),
            # The factors of PEFT multiply the bias too, those of LyCORIS do not.
            ({'a.ia3_l': factor}, bias * (0.5 + 0.5 * factor[:, 0])),
            ({'a.weight': more, 'a.on_input': torch.tensor(0)}, bias),
        ):
            with self.model({'a.weight': weight, 'a.bias': bias}, [(tensors, 0.5, None)]) as (model, _pool):
                self.close(model['a'](rows)[0].double(), wanted.double(), 1e-6)

    def test_the_scale_of_an_adapter_is_the_one_its_configuration_says(self):
        torch.manual_seed(5)
        weight, down, up = random(ROWS, COLUMNS), random(4, COLUMNS), random(ROWS, 4)
        held = {'transformer.a.lora_A.weight': down, 'transformer.a.lora_B.weight': up}
        for said, scale in (
            ({}, 1),
            ({'transformer.lora_alpha': 8, 'transformer.r': 4}, 2),
            # rsLoRA: alpha over the root of the rank.
            ({'lora_alpha': 8, 'use_rslora': True}, 4),
            ({'lora_alpha': 8, 'alpha_pattern': {'a': 2}}, 0.5),
            ({'lora_alpha': 8, 'alpha_pattern': {'b': 2}}, 2),
        ):
            with (
                self.subTest(said),
                self.model({'a.weight': weight}, [(held, 1.0, {'lora_adapter_metadata': json.dumps(said)})]) as (
                    model,
                    _pool,
                ),
            ):
                self.close(self.matrix(model['a']), (weight + up @ down * scale).double(), 1e-6)

    def test_an_oft_of_peft_that_does_not_say_how_it_turns_is_refused_before_anything_is_computed(self):
        held, _expected, _note = oft_of_peft()
        entries = {'a.' + key: {'shape': list(value.shape)} for key, value in held.items()}
        with self.assertRaisesRegex(ValueError, r'LoRA kind \(OFT\)'):
            adapters.check(entries, {'a.weight': {'shape': [ROWS, COLUMNS]}})

    def test_a_whole_difference_stays_on_the_card_only_where_there_is_room(self):
        weight, diff = random(ROWS, COLUMNS), random(ROWS, COLUMNS)
        for share, laid in ((0, 0), (1, 2 * ROWS * COLUMNS)):
            with self.model({'a.weight': weight}, [({'a.diff': diff}, 1.0, None)], share=share) as (_model, pool):
                location = ('model', 'a.weight', None)
                self.assertEqual(pool._unmerged(), laid)
                pool.change(location, pool.adapted[location])
                self.assertEqual((pool.merged_bytes, pool.bytes, pool._unmerged()), (laid, laid, 0))


class ArchitectureTest(Layers):
    """Models made up here: their own names say which layer a LoRA is for."""

    PAIR = {'lora_down.weight': (4, COLUMNS), 'lora_up.weight': (ROWS, 4)}

    def pair(self, stem, rows=ROWS):
        return {stem + '.lora_down.weight': random(4, COLUMNS), stem + '.lora_up.weight': random(rows, 4)}

    def product(self, held, stem):
        return (held[stem + '.lora_up.weight'] @ held[stem + '.lora_down.weight']).double()

    def test_a_plain_model_under_every_way_of_writing_its_layers(self):
        layer = 'tower.3.mix_in.gate_up'
        weight, other = random(ROWS, COLUMNS), random(ROWS, COLUMNS)
        flat = layer.replace('.', '_')
        beginnings = (
            '',
            'diffusion_model.',
            'model.diffusion_model.',
            'transformer.',
            'base_model.model.',
            'any.thing.',
        )
        stems = [one + layer for one in beginnings] + [
            one + flat for one in ('lora_unet_', 'lycoris_', 'lora_transformer_')
        ]
        for own in ('', 'model.diffusion_model.'):
            for stem in stems:
                with self.subTest(stem, own=own):
                    held = self.pair(stem)
                    with self.model(
                        {own + layer + '.weight': weight, own + 'tower.4.weight': other}, [(held, 1.0, None)]
                    ) as (
                        model,
                        _pool,
                    ):
                        got = self.matrix(model[(own + layer).replace('.', '-')])
                        self.close(got, weight.double() + self.product(held, stem), 1e-6)

    def test_a_model_whose_layers_have_two_names(self):
        def called(name):
            layer = name.replace('deep.', 'transformer_blocks.')
            return layer if layer == name else layer.replace('.ask', '.attn.to_q').replace('.levels', '.attn.levels')

        weight = random(ROWS, COLUMNS)
        table, moved = random(6), {'up': random(6, 1), 'down': random(1, 1)}
        for own, theirs in (
            ('deep.0.ask', 'transformer_blocks.0.attn.to_q'),
            ('transformer_blocks.0.attn.to_q', 'deep.0.ask'),
        ):
            for stem in (own, theirs, 'lora_unet_' + theirs.replace('.', '_')):
                with self.subTest(stem, own=own):
                    held = self.pair(stem)
                    if not stem.startswith('lora'):
                        # A tensor that is no layer, changed by a product of its size.
                        held |= {stem.rpartition('.')[0] + '.levels.lora_up.weight': moved['up']}
                        held |= {stem.rpartition('.')[0] + '.levels.lora_down.weight': moved['down']}
                    names = {own + '.weight': weight, own.rpartition('.')[0] + '.levels': table}
                    with self.model(names, [(held, 1.0, None)], called) as (model, pool):
                        self.close(
                            self.matrix(model[own.replace('.', '-')]), weight.double() + self.product(held, stem), 1e-6
                        )
                        got = pool.moved(own.rpartition('.')[0] + '.levels', table)
                        wanted = table if stem.startswith('lora') else table + (moved['up'] @ moved['down'])[:, 0]
                        torch.testing.assert_close(got, wanted)

    def test_three_matrices_kept_as_one_in_one_file_and_apart_in_the_other(self):
        letters = 'qkv'
        apart = {letter: random(ROWS, COLUMNS) for letter in letters}
        fused = torch.cat(list(apart.values()))
        for name in ('LoRA', 'LoKr', 'DoRA', 'DoRA of the inputs', 'LoHa', 'IA3', 'OFT', 'difference'):
            with self.subTest(name, model='one matrix'):
                # (Of two of them only: the third stays.)
                made = {letter: KINDS[name]() for letter in 'qv'}
                held = {
                    f'b.0.{letter}.{key}': value
                    for letter, (tensors, _) in made.items()
                    for key, value in tensors.items()
                }
                wanted = [made[one][1](apart[one].double()) if one in made else apart[one].double() for one in letters]
                with self.model({'b.0.qkv.weight': fused}, [(held, 1.0, None)]) as (model, _pool):
                    self.close(self.matrix(model['b-0-qkv']), torch.cat(wanted), 1e-5)
        files = {f'b.0.to_{letter}.weight': value for letter, value in apart.items()}
        up, down, w1, w2 = random(3 * ROWS, 4), random(4, COLUMNS), random(4, 8), random(24, 32)
        moved = (fused + up @ down).double()
        lengths = 1 + random(3 * ROWS, 1)
        for label, held, wanted in (
            ('LoRA', {'lora_up.weight': up, 'lora_down.weight': down}, moved),
            ('LoKr', {'lokr_w1': w1, 'lokr_w2': w2}, (fused + torch.kron(w1, w2)).double()),
            (
                'DoRA',
                {'lora_up.weight': up, 'lora_down.weight': down, 'dora_scale': lengths},
                moved * lengths.double() / moved.norm(dim=1, keepdim=True),
            ),
        ):
            with self.subTest(label, model='three matrices'):
                held = {'lora_unet_b_0_to_qkv.' + key: value for key, value in held.items()}
                with self.model(files, [(held, 1.0, None)]) as (model, _pool):
                    got = [self.matrix(model[f'b-0-to_{letter}']) for letter in letters]
                    self.close(torch.cat(got), wanted, 1e-5)

    def test_the_other_tensors_of_a_model_are_moved_once(self):
        norm, bias, table = random(8), random(8), random(1, 6, 8)
        kernel, up, down = random(8, 4, 1, 2, 2), random(8, 2, 1, 1, 1), random(2, 4, 1, 2, 2)
        model = {'n.weight': norm, 'n.bias': bias, 'b.0.modulation': table, 'patch.weight': kernel}
        model |= {'b.0.q.weight': random(ROWS, COLUMNS)}
        held = {
            'n.diff': norm,
            'n.diff_b': bias,
            'b.0.diff_m': table,
            'patch.lora_up.weight': up,
            'patch.lora_down.weight': down,
        }
        with self.model(model, [(held, 0.5, None)]) as (_model, pool):
            torch.testing.assert_close(pool.moved('n.weight', norm), norm * 1.5)
            torch.testing.assert_close(pool.moved('n.bias', bias), bias * 1.5)
            torch.testing.assert_close(pool.moved('b.0.modulation', table), table * 1.5)
            whole = kernel + 0.5 * (up.flatten(1) @ down.flatten(1)).reshape(kernel.shape)
            torch.testing.assert_close(pool.moved('patch.weight', kernel), whole)
            self.assertEqual(pool.applied(), {'lora-0': 4})

    def test_the_kernel_of_a_convolution_may_be_in_a_tensor_apart(self):
        kernel = random(8, 4, 3, 3)
        up, down, mid = random(8, 2, 1, 1), random(2, 4, 1, 1), random(2, 2, 3, 3)
        whole = torch.einsum('mn...,im,nj->ij...', mid, up.flatten(1), down.flatten(1))
        a1, b1, t1, a2, b2, t2 = random(2, 8), random(2, 4), mid, random(2, 8), random(2, 4), random(2, 2, 3, 3)
        half = lambda t, b, a: torch.einsum('ij...,jr,ip->pr...', t, b, a)  # noqa: E731
        w1, w2_a, w2_b, inner = random(2, 2), random(2, 4), random(2, 2), random(2, 2, 3, 3)
        kron = torch.einsum('ab,cdkl->acbdkl', w1, half(inner, w2_b, w2_a)).reshape(8, 4, 3, 3)
        for held, wanted in (
            ({'lora_up.weight': up, 'lora_down.weight': down, 'lora_mid.weight': mid}, whole),
            (
                dict(hada_w1_a=a1, hada_w1_b=b1, hada_t1=t1, hada_w2_a=a2, hada_w2_b=b2, hada_t2=t2),
                half(t1, b1, a1) * half(t2, b2, a2),
            ),
            (dict(lokr_w1=w1, lokr_w2_a=w2_a, lokr_w2_b=w2_b, lokr_t2=inner), kron),
        ):
            held = {'c.' + key: value for key, value in held.items()}
            with self.model({'c.weight': kernel}, [(held, 1.0, None)]) as (_model, pool):
                torch.testing.assert_close(pool.moved('c.weight', kernel) - kernel, wanted, atol=1e-6, rtol=1e-4)

    def test_a_family_of_two_models_gives_each_lora_to_its_own(self):
        from runner.models import wan22
        from runner.models.adapters.shared import part_of, shared
        from runner.registry import families
        from runner.tests.test_wan22 import NAMED

        several = {name: said['loras'] for name, said in families().items() if said.get('loras', {}).get('parts')}
        self.assertGreaterEqual(len(several), 3)
        for name, loras in several.items():
            self.assertLessEqual(
                {part['component'] for part in loras['parts'].values()}, {*families()[name]['components']}
            )
            # What says which of the two models a file is says it of a LoRA as well.
            for file, own in NAMED:
                self.assertEqual((part_of('D:/loras/' + file, loras), wan22.expert({}, file)), (own, own), file)
            self.assertEqual(part_of('style_HN_75.safetensors', loras), 'high')
            self.assertIsNone(part_of('style_high_and_low.safetensors', loras))
            items = [
                dict(path=path)
                for path in ('C:/style_high.safetensors', 'C:/light.safetensors', 'C:/style_LN.safetensors')
            ]
            self.assertEqual(shared(items, loras), {'high': items[:2], 'low': items[1:]})
            self.assertEqual(shared([], loras), {'high': [], 'low': []})


class LibraryTest(Layers):
    """What the Studio is told of a folder of LoRAs, for one family."""

    def file(self, name, tensors, **metadata):
        path = str(Path(self.folder.name) / (name + '.safetensors'))
        save_file({key: value.contiguous() for key, value in tensors.items()}, path, metadata=metadata or None)
        return path

    def told(self, components, loras, **manifest):
        from types import SimpleNamespace

        from runner.models.adapters import library
        from runner.video.ic_reference import reads_a_guide

        manifest = dict(components={role: {} for role in components}, loras=manifest)
        with (
            patch('runner.registry.family', lambda _name: manifest),
            patch(
                'runner.registry.pipeline',
                lambda _name: SimpleNamespace(check_lora=adapters.check, guides=reads_a_guide),
            ),
        ):
            found = library.told(dict(pipeline='made up', components=components, loras=loras))
        return {Path(path).stem: said for path, said in found.items()}

    def test_each_file_is_told_as_the_creation_would_take_it(self):
        model = self.file('model', {'b.0.q.weight': random(ROWS, COLUMNS)})
        up, down = random(ROWS, 4), random(4, COLUMNS)
        pair = {'b.0.q.lora_up.weight': up, 'b.0.q.lora_down.weight': down}
        broken = str(Path(self.folder.name) / 'broken.safetensors')
        Path(broken).write_bytes(b'nothing')
        files = [
            self.file('good', pair),
            self.file('same', pair, **{'ss_base_model_version': 'made_up_1.5'}),
            self.file('close', pair, **{'modelspec.architecture': 'other-2/lora'}),
            self.file('guide', pair, reference_downscale_factor='1'),
            self.file('foreign', {key.replace('b.0', 'x.0'): value for key, value in pair.items()}),
            self.file('half', {'b.0.q.lora_up.weight': up}),
            self.file('kind', {'b.0.q.set_weight': up}),
            self.file('part', pair | {'projector.0.weight': up.clone()}),
            self.file('plain', {'b.0.q.weight': up}),
            broken,
        ]
        self.assertEqual(
            self.told({'model': model}, files, says=['made[-_ ]up']),
            {
                'good': {},
                'same': {},
                'close': dict(madeFor='other-2'),
                'guide': dict(reason='guide', about=''),
                'foreign': dict(reason='other', about=''),
                'half': dict(reason='cut', about=''),
                'kind': dict(reason='kind', about='set_weight'),
                'part': dict(reason='part', about='projector.0'),
                'plain': dict(reason='file', about=''),
                'broken': dict(reason='cut', about=''),
            },
        )
        # A family that does not say how its LoRAs name it: nothing is told of a close one.
        self.assertEqual(self.told({'model': model}, files[2:3]), {'close': {}})

    def test_a_half_is_told_of_its_own_model_alone(self):
        high = self.file('high', {'b.0.q.weight': random(ROWS, COLUMNS)})
        low = self.file('low', {'b.0.q.weight': random(ROWS + 1, COLUMNS)})
        pair = {'b.0.q.lora_up.weight': random(ROWS, 4), 'b.0.q.lora_down.weight': random(4, COLUMNS)}
        files = [self.file(name, pair) for name in ('style-high', 'style-low', 'style')]
        parts = {part: dict(component=role, match=part) for part, role in (('high', 'one'), ('low', 'two'))}
        found = self.told({'one': high, 'two': low}, files, parts=parts)
        self.assertEqual(
            {name: said.get('reason') for name, said in found.items()},
            dict(zip(('style-high', 'style-low', 'style'), (None, 'other', 'other'))),
        )

    def test_the_words_of_a_family_are_those_its_real_loras_say(self):
        from runner.models.adapters.library import made_for
        from runner.registry import family

        for name, said, other in (
            ('moss', 'moss_image', None),
            ('moss', 'krea2', 'krea2'),
            ('krea2', 'krea/Krea-2-Raw', None),
            ('krea2', 'krea2', None),
            ('qwen_image_edit', 'qwen_image', None),
            ('ltx25', 'Lightricks/LTX-2.5 (distilled)', None),
            ('ltx25', 'ltx2', None),
            ('ltx25', 'ltx2.3', 'ltx2.3'),
            ('wan22', 'wan_2.2_14b', None),
            ('wan22_text', 'wan', None),
            ('wan22_camera', 'wan_2.1', 'wan_2.1'),
            ('wan_scail2', 'wan_2.1', None),
        ):
            with self.subTest(name, said=said):
                self.assertEqual(
                    made_for({'__metadata__': {'ss_base_model_version': said}}, family(name)['loras']), other
                )
        self.assertIsNone(made_for({}, family('moss')['loras']))


def real_models():
    """{name: (header, called)} of the models the real LoRAs are for: the headers of public files, MOSS Image as ComfyUI keeps
    it too, its three matrices in one."""
    from runner.models import wan_scail2
    from runner.models.krea2_headers import called as krea2
    from runner.models.ltx25 import called as ltx25
    from runner.tests import model_files, test_wan22

    moss, fused = model_files.header('moss_officiel'), {}
    for key, entry in moss.items():
        if '.proj.q.' in key:
            rows, columns = entry['shape']
            fused[key.replace('.q.', '.qkv.')] = dict(entry, shape=[3 * rows, columns])
        elif '.proj.k.' not in key and '.proj.v.' not in key:
            fused[key] = entry
    return {
        'moss': (fused, None),
        'moss apart': (moss, None),
        'krea2': (model_files.header('krea2_officiel'), krea2()),
        'krea2 diffusers': (model_files.header('krea2_diffusers'), krea2()),
        'qwen': (model_files.header('qwen_2511_int8'), None),
        'ltx25': (model_files.header('ltx25_distille_bf16'), ltx25()),
        'wan t2v': (test_wan22.header(channels=16), wan_scail2.called),
        'wan i2v': (test_wan22.header(), wan_scail2.called),
    }


class RealFilesTest(unittest.TestCase):
    """The headers of public LoRAs, of varied tools, read on 30/12/2026: fixtures/loras.json holds their names, types and
    sizes (no weight), what each is and the models that take it."""

    def test_every_one_is_taken_by_its_model_alone_or_refused_for_what_it_is(self):
        from runner.tests.model_files import FOLDER, spread

        held = json.loads((FOLDER.parent / 'loras.json').read_text(encoding='utf-8'))
        models = real_models()
        for name, said in held.items():
            entries = {key: dict(dtype=dtype, shape=shape) for key, (dtype, shape) in spread(said['tensors']).items()}
            entries |= {'__metadata__': said['metadata']} if 'metadata' in said else {}
            reasons = {}
            for model, (header, called) in models.items():
                try:
                    adapters.check(entries, header, called)
                except ValueError as error:
                    reasons[model] = str(error)
            with self.subTest(name):
                self.assertEqual([model for model in models if model not in reasons], said['models'])
                if not said['models']:
                    self.assertIn(said['refused'], reasons.values())
                    continue
                found = adapters.find(entries, *models[said['models'][0]])[0]
                ones = [one for held in found.values() for one in held]
                kinds = {kind.NAME for one in ones for kind in one.kinds} | {
                    'DoRA' for one in ones if 'length' in one.keys
                }
                self.assertEqual(sorted(kinds), said['kinds'])


class RefusalTest(unittest.TestCase):
    MODEL = {'b.0.q.weight': {'shape': [ROWS, COLUMNS]}, 'b.0.norm.weight': {'shape': [ROWS]}}

    def refused(self, held, reason):
        with self.assertRaisesRegex(ValueError, reason):
            adapters.check({key: {'shape': list(shape)} for key, shape in held.items()}, self.MODEL)

    def test_a_refusal_says_why(self):
        up, down = (ROWS, 4), (4, COLUMNS)
        whole = {'b.0.q.lora_up.weight': up, 'b.0.q.lora_down.weight': down}
        self.refused({'x.0.q.lora_up.weight': up, 'x.0.q.lora_down.weight': down}, 'none of its layers')
        self.refused(
            whole | {'b.9.q.lora_up.weight': up, 'b.9.q.lora_down.weight': down}, r'not all of this model \(b\.9'
        )
        self.refused({'b.0.q.lora_up.weight': up}, 'Incomplete LoRA')
        self.refused({'b.0.q.lokr_w1': (4, 8), 'b.0.q.lokr_w2_b': (2, 32)}, 'Incomplete LoRA.*lokr_w2_a')
        self.refused({'b.0.q.dora_scale': up}, 'none of its layers|Incomplete')
        self.refused(whole | {'b.0.q.dora_scale': (7, 1)}, 'target/pair')
        self.refused(whole | {'b.0.q.alpha': (2,)}, 'alpha')
        self.refused(whole | {'projector.0.weight': (4, 4)}, r'LoRA part \(projector\.0\)')
        self.refused({'b.0.q.weight': (ROWS, COLUMNS), 'other.table': (4,)}, 'Not a LoRA')
        # Of another model, whatever else it holds.
        self.refused(
            {'x.0.q.lora_up.weight': up, 'x.0.q.lora_down.weight': down, 'slots.frequencies': (4,)},
            'none of its layers',
        )
        self.refused({'b.0.q.active_indices': (9,), 'b.0.q.A': (4, 9)}, r'LoRA kind \(active_indices\)')
        # Every kind, of a size that is not its layer's.
        for name, kind in KINDS.items():
            with self.subTest(name):
                torch.manual_seed(0)
                tensors, _expected, *note = kind()
                held = {'b.0.q.' + key: {'shape': list(value.shape)} for key, value in tensors.items()}
                held |= {'__metadata__': note[0]} if note else {}
                adapters.check(held, self.MODEL)
                wider = {'b.0.q.weight': {'shape': [ROWS + 1, COLUMNS + 1]}}
                with self.assertRaisesRegex(ValueError, 'target/pair'):
                    adapters.check(held, wider)

    def test_the_kind_is_named_as_the_file_names_it(self):
        held = {'b.0.q.strange': {'shape': [4]}, '__metadata__': {'ss_network_args': json.dumps({'algo': 'newkind'})}}
        with self.assertRaisesRegex(ValueError, r'LoRA kind \(newkind\)'):
            adapters.check(held, self.MODEL)


if __name__ == '__main__':
    unittest.main()
