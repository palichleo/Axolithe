"""A creation made while a chat model stays open: calculated before (runner.placement), kept to its room, and an error
of its own when that room lacks (runner.beside)."""

import json
import os
from pathlib import Path
import random
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from runner import beside, engine, hardware, placement, speeds
from runner.placement import Card, Chat, Piece, Ram, again, choose, lasts, work

GiB = 1024**3


def a_picture(_free=0):
    """What Krea 2 asks at a megapixel, its speeds as measured on 27/12."""
    a_pass = work(4096, 12.1e9, 28, 6144)
    return [Piece('text', 7.5, 1.5), Piece('model', 12.6, 3.4, a_pass, 8, 'denoising'), Piece('vae', 0.24, 3.4)]


BIG = dict(link=22.0, plain=13.0, speed=72.0)


class TimesTests(unittest.TestCase):
    def test_a_pass_lasts_as_the_longest_of_its_computing_its_copies_and_its_reading(self):
        piece = Piece('model', 12.6, 3.4, 72.0, 8)
        card, ram = Card(24, **BIG), Ram(14, 4, 5)
        self.assertEqual(again(piece, card, ram), (1.0, 0.0))
        # Copied while the card computes: nothing more.
        self.assertEqual(again(piece, Card(4, **BIG), ram)[0], 1.0)
        # A slow link: the card waits for it.
        slow = Card(4, link=6.0, plain=5.0, speed=72.0)
        self.assertAlmostEqual(again(piece, slow, ram)[0], (12.6 - 0.6) / 6)
        # What the RAM does not hold is read again at every pass, after the rest.
        self.assertAlmostEqual(again(piece, Card(4, **BIG), Ram(5, 1, 2))[0], 5 / 22 + 1 / 13 + 6 / 2)
        # LTX 2.5 in 8 GiB, as measured on 27/12: 2.2 s.
        video = Piece('model', 18.1, 5.8, 120.4, 8)
        seen = again(video, Card(8, link=21.3, plain=7.0, speed=89.2), Ram(6.8, 0, 5))[0]
        self.assertAlmostEqual(seen, 2.2, delta=0.1)
        self.assertIsNone(lasts([piece], Card(3, **BIG), ram))

    def test_more_room_never_makes_a_creation_longer(self):
        draw = random.Random(3)
        for _ in range(2000):
            pieces = []
            for number in range(draw.randint(1, 5)):
                weights, working, passes = draw.uniform(0.2, 25), draw.uniform(1, 8), draw.choice((1, 3, 8, 30))
                pieces.append(Piece(str(number // 2), weights, working, draw.uniform(0, 300), passes))
            link = draw.choice((0.8, 6, 12, 22, 45))
            card = Card(draw.uniform(1, 30), link, link * 0.6, draw.uniform(20, 200))
            ram = Ram(draw.uniform(0, 30), draw.uniform(0, 20), draw.choice((0.15, 2, 5, 7)))
            time = lasts(pieces, card, ram)
            more = lasts(pieces, placement.replace(card, free=card.free + draw.uniform(0, 9)), ram)
            if time is not None:
                self.assertLessEqual(more, time * (1 + 1e-9))
                roomier = Ram(ram.locked + 3, ram.beside + 3, ram.disk)
                self.assertLessEqual(lasts(pieces, card, roomier), time * (1 + 1e-9))


class ChoiceTests(unittest.TestCase):
    """One card first: most computers have one."""

    def asked(self, free, chat=None, cards=None, ram=Ram(14, 4, 5), **more):
        cards = cards or [Card(free, **BIG)]
        chat = chat or Chat((22 - free,), 0, 0, 3, 30)
        return choose(a_picture, cards, ram, chat, **more)

    def test_a_chat_model_that_fills_its_card_leaves_and_one_that_leaves_room_stays(self):
        stays = {free: self.asked(free)[0] for free in (0.5, 3.3, 3.5, 10)}
        self.assertEqual(stays, {0.5: None, 3.3: None, 3.5: 0, 10: 0})

    def test_the_shortest_is_taken_whatever_the_sizes(self):
        # A slow link: beside the model every pass waits. Then what the model costs to come back decides.
        slow = [Card(4, link=1.6, plain=1.5, speed=72.0)]
        self.assertIsNone(self.asked(4, Chat((18,), 0, 0, 2, 6), slow)[0])
        self.assertEqual(self.asked(4, Chat((18,), 0, 0, 2, 600), slow)[0], 0)

    def test_the_ram_the_chat_model_holds_counts(self):
        chat = Chat((18,), 13.5, 3.5, 3, 10)
        self.assertEqual(self.asked(4, Chat((18,), 0, 0, 3, 10))[0], 0)
        self.assertIsNone(self.asked(4, chat, ram=Ram(0.5, 0.5, 2))[0])

    def test_another_card_is_taken_when_it_is_the_shortest_and_never_one_that_is_not_known(self):
        other = Card(11, link=6.2, plain=6.0, speed=80.0)
        chat = Chat((21, 0), 0, 0, 3, 30)
        self.assertEqual(self.asked(1, chat, [Card(1, **BIG), other])[0], 1)
        self.assertIsNone(self.asked(1, chat, [Card(1, **BIG), None])[0])
        self.assertIsNone(self.asked(1, chat, [None, other]), 'the usual card is not known: nothing to compare with')

    def test_a_gain_smaller_than_what_the_calculation_is_wrong_by_changes_nothing(self):
        chat = Chat((18,), 0, 0, 0.5, 1.0)
        self.assertEqual(self.asked(4, chat)[0], 0)
        self.assertIsNone(self.asked(4, chat, doubt=0.3)[0])

    def test_never_longer_than_closing_the_model_and_never_where_it_does_not_fit(self):
        draw, stayed = random.Random(7), {1: 0, 2: 0}
        for number in range(3000):
            count = 1 + number % 2
            cards = []
            for _ in range(count):
                link = draw.choice((0.8, 3, 6, 12, 22))
                cards.append(Card(draw.uniform(0, 24), link, link * 0.6, draw.uniform(20, 150), draw.uniform(0.8, 1.5)))
            ram = Ram(draw.uniform(0, 30), draw.uniform(0, 20), draw.choice((0.15, 2, 5, 7)))
            held = tuple(draw.uniform(0, 24) for _ in cards)
            chat = Chat(held, draw.uniform(0, 15), 0, draw.uniform(1, 5), draw.uniform(3, 60))
            found = choose(a_picture, cards, ram, chat)
            if found is None:
                continue
            place, seconds, away = found
            self.assertLessEqual(seconds, away)
            if place is not None:
                stayed[count] += 1
                self.assertGreaterEqual(cards[place].free, 3.4)
        self.assertTrue(all(200 < times < 1400 for times in stayed.values()), stayed)


    def test_a_text_model_that_passes_at_every_word_makes_the_chat_model_leave(self):
        def written(free):
            passes = 1 if free >= 8.5 else 321
            return [Piece('text', 4.9, 1.5, passes=passes, stays=False), *a_picture()[1:]]

        found = {}
        for free in (5, 7, 9, 13):
            card, chat = Card(free, **BIG), Chat((22 - free,), 0, 0, 0.3, 9)
            found[free] = choose(written, [card], Ram(10, 0, 5), chat)[0]
        self.assertEqual(found, {5: None, 7: None, 9: 0, 13: 0})


class LearningTests(unittest.TestCase):
    def test_the_first_creation_teaches_the_speed_of_its_card_and_the_next_one_is_told_right(self):
        found, ram, marks, moment = {'cards': {}}, Ram(14, 4, 0), [], 9.0
        for step in range(1, 9):
            moment += 2.5 if step == 1 else 0.87
            marks.append(('denoising', step, moment))
        marks.append(('decoding', 1, moment + 1))
        pieces = a_picture()
        speeds.learn(found, 'GPU-1', 'krea2', pieces, marks, 17.2, 22.0, ram, [22.35, 13.05], 5.0)
        # Taught, and not checked yet: the next one is made as it always was too.
        self.assertIsNone(speeds.known(found, 'GPU-1', 'krea2'))
        here = found['cards']['GPU-1']
        seen = here['families']['krea2']
        self.assertAlmostEqual(pieces[1].work / seen['speed'], 0.87, places=2)
        card = Card(22, here['link'], here['plain'], seen['speed'], seen['ratio'])
        self.assertAlmostEqual(lasts(pieces, card, Ram(14, 4, found['disk'])), 17.2, places=1)
        # A second one that lasted a tenth more: that is what the calculation may be wrong by.
        speeds.learn(found, 'GPU-1', 'krea2', pieces, marks, 17.2 * 1.1, 22.0, ram, [22.35, 13.05])
        self.assertAlmostEqual(speeds.known(found, 'GPU-1', 'krea2')[1]['doubt'], 0.1, places=2)
        # An error is not wiped out by a creation that went as calculated: it is forgotten little by little.
        speeds.learn(found, 'GPU-1', 'krea2', pieces, marks, 17.2 * 1.1, 22.0, ram, [22.35, 13.05])
        self.assertAlmostEqual(seen['doubt'], 0.075, places=2)
        # (27/12) The first picture of a session, 37 s, reads its files; the next one, 24, was then told a third too
        # long. That is not a danger, and does not keep the chat model from staying.
        shorter = {'cards': {}}
        for seconds in (37.3, 24.1):
            speeds.learn(shorter, 'GPU-1', 'krea2', pieces, marks, seconds, 22.0, ram, [22.35, 13.05], 5.0)
        self.assertEqual(speeds.known(shorter, 'GPU-1', 'krea2')[1]['doubt'], 0.0)
        # A link timed while the computer was busy is not the link.
        speeds.learn(found, 'GPU-1', 'krea2', pieces, marks, 17.2, 22.0, ram, [6.1, 5.8])
        self.assertEqual(speeds.known(found, 'GPU-1', 'krea2')[0]['link'], 22.35)
        for unknown in (('GPU-2', 'krea2'), ('GPU-1', 'ltx25')):
            self.assertIsNone(speeds.known(found, *unknown))

    def test_a_creation_beside_that_lasted_longer_is_remembered_then_forgotten_little_by_little(self):
        seen = dict(speed=72.0, ratio=1.5, doubt=0.0)
        found = dict(disk=5.0, cards={'GPU-1': dict(link=22.0, plain=13.0, families=dict(krea2=seen))})
        card, ram = Card(5, **BIG, ratio=1.5), Ram(14, 4, 5)
        told = lasts(a_picture(), card, ram)
        speeds.learn_beside(found, 'GPU-1', 'krea2', a_picture(), 1.6 * told, 5, ram)
        self.assertAlmostEqual(seen['beside'], 1.6, places=2)
        self.assertAlmostEqual(seen['doubt'], 0.6, places=2)
        # What it is chosen by: where it was the shorter, it no longer is.
        chat, away = Chat((17,), 0, 0, 1, 5), placement.replace(card, beside=seen['beside'])
        self.assertEqual(choose(a_picture, [card], ram, chat)[0], 0)
        self.assertIsNone(choose(a_picture, [away], ram, chat)[0])
        marks = [('denoising', step, 0.9 * step) for step in range(1, 9)]
        for _ in range(4):
            speeds.learn(found, 'GPU-1', 'krea2', a_picture(), marks, 17, 22, ram, [22, 13])
        self.assertLess(seen['beside'], 1.2)
        speeds.learn_beside(found, 'GPU-2', 'krea2', a_picture(), 9, 5, ram)
        self.assertEqual(list(found['cards']), ['GPU-1'])

    def test_a_creation_beside_that_was_shorter_than_calculated_is_no_reason_to_doubt(self):
        seen = dict(speed=72.0, ratio=1.5, doubt=0.04)
        found = dict(disk=5.0, cards={'GPU-1': dict(link=22.0, plain=13.0, families=dict(krea2=seen))})
        told = lasts(a_picture(), Card(5, **BIG, ratio=1.5), Ram(14, 4, 5))
        speeds.learn_beside(found, 'GPU-1', 'krea2', a_picture(), 0.9 * told, 5, Ram(14, 4, 5))
        self.assertAlmostEqual(seen['doubt'], 0.03, places=3)

    def test_the_way_that_was_longer_than_told_waits_for_a_gain_larger_than_its_error(self):
        """(27/12) A video in 8 GiB: 73.6 s calculated, 98 real, for 81 with the chat model closed."""
        seen = dict(speed=72.0, ratio=1.5, doubt=0.02)
        found = dict(disk=5.0, cards={'GPU-1': dict(link=22.0, plain=13.0, families=dict(ltx25=seen))})
        ram, plain = Ram(14, 4, 5), Card(5, **BIG, ratio=1.5)
        told, alone = lasts(a_picture(), plain, ram), lasts(a_picture(), placement.replace(plain, free=22), ram)
        chat = Chat((17,), 0, 0, 0, 81 / 73.6 * told - alone)
        asked = lambda doubt: choose(  # noqa: E731
            a_picture, [placement.replace(plain, beside=seen.get('beside', 1.0))], ram, chat, doubt
        )[0]
        self.assertEqual(asked(seen['doubt']), 0)
        speeds.learn_beside(found, 'GPU-1', 'ltx25', a_picture(), 98 / 73.6 * told, 5, ram)
        self.assertAlmostEqual(seen['doubt'], 0.33, places=2)
        waited = {}
        for corrected_only in (True, False):
            seen.update(beside=98 / 73.6, doubt=0.33)
            waited[corrected_only] = 0
            while asked(0.0 if corrected_only else seen['doubt']) is None:
                waited[corrected_only] += 1
                seen['beside'] = 1 + (seen['beside'] - 1) * (1 - speeds.FORGOTTEN)
                speeds._doubt(seen, 0.0)
        self.assertGreater(waited[False], waited[True])
        # It is not ruled out for ever.
        self.assertLess(waited[False], 12)

    def test_a_pass_that_waited_for_its_copies_says_nothing_of_the_card(self):
        found, marks = {'cards': {}}, [('denoising', step, 2.1 * step) for step in range(1, 9)]
        speeds.learn(found, 'GPU-1', 'krea2', a_picture(), marks, 30, 4.0, Ram(14, 4, 0), [6.0, 5.0], 5.0)
        self.assertIsNone(speeds.known(found, 'GPU-1', 'krea2'))

    def test_a_model_that_runs_twice_is_timed_over_each_of_its_passes(self):
        piece = Piece('model', 18, 5, 100, 3, 'generating video', after=8)
        marks = [('generating video', step, step * 1.3) for step in range(1, 9)]
        marks += [('generating video', 8 + step, 30 + step * 8.0) for step in range(1, 4)]
        self.assertAlmostEqual(speeds.passes(piece, marks), 8.0)

    def test_what_is_learnt_is_kept_and_a_file_that_is_not_readable_is_nothing_known(self):
        with tempfile.TemporaryDirectory() as folder:
            config = dict(cacheRoot=os.path.join(folder, 'cache'))
            self.assertEqual(speeds.load(config), {'cards': {}})
            speeds.save(config, {'cards': {'GPU-1': {'link': 22}}, 'disk': 5})
            self.assertEqual(speeds.load(config)['disk'], 5)
            for broken in ('{', '[]', '{"cards": 3}'):
                with open(speeds.path(config), 'w', encoding='utf8') as handle:
                    handle.write(broken)
                self.assertEqual(speeds.load(config), {'cards': {}})


class LessonTests(unittest.TestCase):
    """A creation of the engine itself, whatever way its files were read: whole, or piece by piece when the RAM is
    short (27/12: nothing was learnt then, and the chat model left for every picture)."""

    def test_the_disk_is_timed_by_all_that_was_read(self):
        from runner.models import residency

        with tempfile.TemporaryDirectory() as folder:
            path = one_file(os.path.join(folder, 'm.safetensors'), 1000)
            before = tuple(residency.READ)
            residency._fill(path, memoryview(bytearray(9000)), [(0, 0, 4000), (4000, 4000, 5000)])
            self.assertEqual(residency.READ[0] - before[0], 9000)
            self.assertGreater(residency.READ[1], before[1])

    def test_it_teaches_the_next_one(self):
        from runner.models import residency

        with tempfile.TemporaryDirectory() as folder:
            config = dict(cacheRoot=os.path.join(folder, 'cache'))
            module = SimpleNamespace(pieces=lambda _job, _free: a_picture(), RAM_RESERVE_GIB=4)
            cuda = SimpleNamespace(
                is_available=lambda: True,
                is_initialized=lambda: True,
                mem_get_info=lambda: (22 * GiB, 24 * GiB),
                memory_reserved=lambda: 0,
                get_device_properties=lambda _card: SimpleNamespace(uuid='1'),
            )
            torch, clock = SimpleNamespace(cuda=cuda), iter(range(10**6))
            memory = SimpleNamespace(available=9 * GiB, total=32 * GiB)
            job = dict(pipeline='krea2', components=dict(model='model'))
            with (
                patch.dict(sys.modules, torch=torch),
                patch.object(speeds, 'link', lambda _torch: [22.0, 13.0]),
                patch.object(residency, 'READ', [0, 0.0]),
                patch.object(beside.time, 'perf_counter', lambda: next(clock) * 0.9),
                patch('psutil.virtual_memory', lambda: memory),
            ):
                for _creation in range(2):
                    self.assertIsNone(speeds.known(speeds.load(config), 'GPU-1', 'krea2'))
                    residency.READ[:] = 0, 0.0
                    lesson = beside.Lesson(module, job, config)
                    lesson.begin(torch)
                    for step in range(1, 9):
                        lesson.told(dict(stage='denoising', step=step))
                    residency.READ[:] = 12 * GiB, 3.0
                    lesson.end(torch)
                here, seen = speeds.known(speeds.load(config), 'GPU-1', 'krea2')
                self.assertEqual((here['link'], speeds.load(config)['disk']), (22.0, 4.0))
                self.assertAlmostEqual(a_picture()[1].work / seen['speed'], 0.9, places=2)
                self.assertEqual((seen['doubt'], seen['beside']), (0.0, 1.0))
                # Begun beside the chat model for nothing: the time it took, and the usual way after it.
                limits = dict(vramGiB=5.0, lockedGiB=3.0, ramGiB=8.0, awaySeconds=40.0)
                room_left = Card(5, 22.0, 13.0, seen['speed'], seen['ratio'])
                told = lasts(a_picture(), room_left, Ram(3, 5, 4))
                lesson = beside.Lesson(module, job, config, limits)
                lesson.begin(torch)
                lesson.end(torch, given_up=True)
                seen = speeds.known(speeds.load(config), 'GPU-1', 'krea2')[1]
                self.assertAlmostEqual(seen['beside'], (0.9 + 40) / told, places=2)
                self.assertAlmostEqual(seen['doubt'], (0.9 + 40) / told - 1, places=2)


class PlaceTests(unittest.TestCase):
    """The request of the application, answered without a card."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.config = dict(cacheRoot=os.path.join(folder.name, 'cache'), outputRoot=folder.name)
        self.module = SimpleNamespace(pieces=lambda _job, _free: a_picture(), RAM_RESERVE_GIB=4)
        memory = SimpleNamespace(available=22 * GiB, total=32 * GiB)
        for patched in (
            patch.object(beside, 'pipeline', lambda _name: self.module),
            patch.object(beside, 'validate_job', lambda _job: None),
            patch.object(hardware, 'given_card', lambda: self.given),
            patch.dict(sys.modules, torch=SimpleNamespace(cuda=SimpleNamespace(is_initialized=lambda: False))),
            patch('psutil.virtual_memory', lambda: memory),
        ):
            patched.start()
            self.addCleanup(patched.stop)
        self.given = None
        self.job = dict(pipeline='krea2', components=dict(model='model'))
        seen = dict(speed=72.0, ratio=1.0, doubt=0.0)
        self.card = dict(link=22.0, plain=13.0, context=0.4, families=dict(krea2=seen))
        speeds.save(self.config, dict(disk=5.0, cards={'GPU-1': self.card, 'GPU-2': self.card}))

    def ask(self, *cards, **chat):
        cards = [dict(id=name, freeGiB=free, heldGiB=held) for name, free, held in cards]
        usual = dict(lockedGiB=0, mappedGiB=0, leavesSeconds=3, returnsSeconds=30, answered=False)
        chat = {**usual, **chat}
        return beside.place(dict(job=self.job, cards=cards, chat=chat), self.config)

    def test_it_says_which_way_on_which_card_and_within_what(self):
        found = self.ask(('GPU-1', 6.0, 16.0))
        self.assertEqual((found['way'], found['card']), ('beside', 'GPU-1'))
        self.assertLess(found['seconds'], found['awaySeconds'])
        # Less what the libraries take of the card; the RAM above what is left to the others, locked up to its share.
        self.assertAlmostEqual(found['needs']['vramGiB'], 5.6)
        self.assertAlmostEqual(found['needs']['lockedGiB'], 32 * 0.45)
        self.assertAlmostEqual(found['needs']['ramGiB'], 18)
        self.assertEqual(self.ask(('GPU-1', 1.0, 21.0))['way'], 'away')
        # What the chat model reads in its own file is left to it.
        self.assertAlmostEqual(self.ask(('GPU-1', 6.0, 16.0), mappedGiB=6)['needs']['ramGiB'], 12)
        self.given = ('uuid', 'GPU-1')
        self.assertEqual(self.ask(('GPU-1', 1.0, 21.0), ('GPU-2', 11.0, 0.0))['card'], 'GPU-2')

    def test_what_a_creation_lasted_while_the_chat_model_answered_is_forgotten(self):
        """(27/12) It answered during a picture, made in 29 s for 23: the next pictures closed it, for whoever uses it
        most."""
        before = speeds.load(self.config)
        learnt = speeds.load(self.config)
        speeds.learn_beside(learnt, 'GPU-1', 'krea2', a_picture(), 900, 5.6, Ram(14, 4, 5))
        speeds.save(self.config, learnt)
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0))['way'], 'away')
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0), answered=True)['way'], 'beside')
        seen = speeds.load(self.config)['cards']['GPU-1']['families']['krea2']
        self.assertEqual((seen['beside'], seen['doubt']), (1.0, 0.0))
        # Once: the one before it was not disturbed.
        speeds.save(self.config, {**before, 'last': dict(card='GPU-9', family='krea2', beside=1, doubt=0)})
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0), answered=True)['way'], 'beside')
        self.assertEqual(speeds.load(self.config), before)

    def test_it_does_not_answer_what_it_never_saw(self):
        for unknown in (('GPU-3', 6.0, 16.0),):
            self.assertEqual(self.ask(unknown), dict(way=None))
        # The engine waits on a card it does not know: the application decides as it did, and it will know.
        self.given = ('uuid', 'GPU-3')
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0), ('GPU-3', 11.0, 0.0)), dict(way=None))
        self.given = None
        self.module.pieces = lambda _job, _free: None
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0)), dict(way=None))
        del self.module.pieces
        self.assertEqual(self.ask(('GPU-1', 6.0, 16.0)), dict(way=None))

    def test_a_request_that_is_not_one_is_refused(self):
        for broken in (dict(leavesSeconds=-1), dict(leavesSeconds='3'), dict(answered=1), dict(other=1)):
            with self.assertRaises(ValueError):
                self.ask(('GPU-1', 6.0, 16.0), **broken)
        with self.assertRaises(ValueError):
            beside.place(dict(job=self.job, cards=[], chat={}), self.config)


class RoomTests(unittest.TestCase):
    """The room it said is the room it keeps to."""

    def test_the_card_is_seen_as_large_as_the_room_and_as_it_was_after(self):
        torch = SimpleNamespace(
            cuda=SimpleNamespace(mem_get_info=lambda: (9 * GiB, 24 * GiB), memory_reserved=lambda: self.reserved)
        )
        self.reserved = 0
        limits = dict(vramGiB=5.0, lockedGiB=3.0, ramGiB=8.0, awaySeconds=30)
        self.assertEqual(hardware.free_bytes(torch), 9 * GiB)
        with beside.room(limits):
            self.assertEqual(hardware.free_bytes(torch), 5 * GiB)
            self.reserved = 4 * GiB
            self.assertEqual(hardware.free_bytes(torch), 1 * GiB)
            self.reserved = 6 * GiB
            self.assertEqual(hardware.free_bytes(torch), 0)
        self.assertEqual(hardware.free_bytes(torch), 9 * GiB)
        with self.assertRaises(KeyError), beside.room(limits):
            raise KeyError
        self.assertIsNone(hardware.limit)

    def test_the_ram_is_not_taken_beyond_the_room_nor_from_the_chat_model(self):
        from runner.models import residency

        table = residency.Residency()
        memory = SimpleNamespace(available=20 * GiB, total=32 * GiB)
        with patch('psutil.virtual_memory', lambda: memory), patch.object(residency, 'RESIDENCY', table):
            self.assertTrue(table._make_room(13 * GiB, 4 * GiB))
            with beside.room(dict(vramGiB=5, lockedGiB=3, ramGiB=8, awaySeconds=30)):
                self.assertFalse(table._make_room(13 * GiB, 4 * GiB))
                self.assertTrue(table._hopeless(13 * GiB, 4 * GiB))
                self.assertEqual(table._claim(13 * GiB, 4 * GiB), 8 * GiB)
                table.arenas['kept'] = SimpleNamespace(size=5 * GiB, pinned=0, users=1)
                self.assertEqual(table._claim(13 * GiB, 4 * GiB), 3 * GiB)
                # (Beyond the room, the other programs gave way: the chat model is one of them.)
                memory.available = 5 * GiB
                self.assertEqual(table._claim(13 * GiB, 4 * GiB), 1 * GiB)
            self.assertIsNone(table.limits)


class ShortTests(unittest.TestCase):
    """What lacks is said in one way, everything given back, and never sought beyond the room."""

    def make(self, error=None, free=6):
        class OutOfMemoryError(RuntimeError):
            pass

        self.ceilings, self.made, self.released = [], 0, 0
        cuda = SimpleNamespace(
            is_available=lambda: True,
            mem_get_info=lambda: (free * GiB, 24 * GiB),
            memory_reserved=lambda: 0,
            set_per_process_memory_fraction=self.ceilings.append,
        )

        def make():
            self.made += 1
            if error is not None:
                raise OutOfMemoryError('CUDA') if error == 'card' else error
            return 'made'

        def release():
            self.released += 1

        limits = dict(vramGiB=5, lockedGiB=3, ramGiB=8, awaySeconds=30)
        with patch.object(engine, 'release', release), beside.room(limits):
            return engine._made_beside(SimpleNamespace(cuda=cuda, OutOfMemoryError=OutOfMemoryError), make)

    def test_it_is_made_under_a_ceiling_that_leaves_after(self):
        self.assertEqual(self.make(), 'made')
        # (A gigabyte under the room, as under what is free when the card is its own.)
        self.assertEqual([round(ceiling * 24, 6) for ceiling in self.ceilings], [4.0, 24.0])

    def test_what_lacks_is_said_once_and_everything_is_given_back(self):
        from runner.models.pool import NoRoom

        lacking = ('card', NoRoom('demande environ'), MemoryError(), RuntimeError('not enough memory: you tried'))
        for error in lacking:
            with self.subTest(error=error), self.assertRaises(beside.Short):
                self.make(error)
            self.assertEqual((self.made, self.released, self.ceilings[-1]), (1, 1, 1.0))
        with self.assertRaises(beside.Short):
            self.make(beside.Short('longer than without it'))
        self.assertEqual((self.made, self.released), (1, 1))
        with self.assertRaises(beside.Short):
            self.make(free=0.5)
        self.assertEqual(self.made, 0)

    def test_another_failure_stays_what_it_is(self):
        for error in (RuntimeError('Non-finite decoded video'), ValueError('no')):
            with self.assertRaisesRegex(type(error), str(error)):
                self.make(error)

    def test_one_given_up_teaches_and_another_failure_does_not(self):
        """(27/12) It taught nothing: every picture after it would have been begun, and given up, the same way."""
        ended = []
        lesson = SimpleNamespace(
            begin=lambda _torch: None,
            told=lambda _data: None,
            end=lambda _torch, given_up=False: ended.append(given_up),
        )
        journal = SimpleNamespace(write=lambda **_data: None)
        limits = dict(vramGiB=5, lockedGiB=3, ramGiB=8, awaySeconds=30)
        for failure in (beside.Short('late'), ValueError('other')):
            with (
                patch.object(engine, 'preflight', lambda *_asked: None),
                patch.object(engine, 'pipeline', lambda _name: SimpleNamespace(generate=None)),
                patch.object(engine, 'validate_config', lambda config: config),
                patch.object(engine, 'Lesson', lambda *_asked: lesson),
                patch.object(engine, 'Journal', lambda *_asked: journal),
                patch.object(engine, 'sweep', lambda _config: None),
                patch.object(engine, '_kept', lambda: None),
                patch.object(engine, '_made_beside', side_effect=failure),
                self.assertRaises(type(failure)),
            ):
                engine._generate(dict(pipeline='krea2', beside=limits), {}, lambda **_data: None)
        self.assertEqual(ended, [True])

    def test_the_application_knows_it_by_its_code(self):
        from runner import protocol

        self.assertEqual(protocol._code(beside.Short('x')), 'BESIDE_SHORT')
        self.assertEqual(protocol._code(RuntimeError('x')), 'GENERATION_FAILED')


class WatchTests(unittest.TestCase):
    """The choice is made again while the creation is: beside the chat model only for as long as it is the shorter."""

    def watch(self, away=30):
        self.now = 0.0
        patched = patch.object(beside.time, 'perf_counter', lambda: self.now)
        patched.start()
        self.addCleanup(patched.stop)
        return beside.Watch(away)

    def pass_after(self, watch, step, seconds, total=8):
        self.now += seconds
        watch.told(dict(stage='denoising', step=step, total=total))

    def test_passes_as_calculated_are_left_alone(self):
        watch = self.watch()
        for step in range(1, 9):
            self.pass_after(watch, step, 1.1)
            watch()

    def test_what_is_left_longer_than_the_usual_way_ends_it_at_once(self):
        watch = self.watch()
        self.pass_after(watch, 1, 6.0)
        # (The first pass lays the weights: it says nothing of the others.)
        with self.assertRaisesRegex(beside.Short, '31 s left'):
            self.pass_after(watch, 2, 5.2)
        # The same slowness with two passes left: it is shorter to finish.
        watch = self.watch()
        self.pass_after(watch, 5, 5.0)
        self.pass_after(watch, 6, 5.2)

    def test_a_picture_made_late_is_not_thrown_away_before_its_end(self):
        """(27/12) The chat model had answered meanwhile: 26.8 s, one pass of a second left, 26 s without it. All of it
        was made again, for 14 s."""
        watch = self.watch(26.0)
        for stage, moment in (('expanding prompt', 1.0), ('prompt encoded', 16.2), ('denoising ready', 19.3)):
            self.now = moment
            watch()
            watch.told(dict(stage=stage))
        for step in range(1, 9):
            self.pass_after(watch, step, 1.05)
            watch()
        watch.told(dict(stage='decoding image'))
        self.now += 1.3
        watch()
        self.assertGreater(self.now, 26.0)

    def test_a_pass_slower_and_slower_is_left_before_its_end(self):
        watch = self.watch(26.0)
        self.pass_after(watch, 1, 2.0)
        self.pass_after(watch, 2, 1.0)
        self.now += 4
        watch()
        # (Six passes left, this one lasting more than four seconds already.)
        self.now += 0.5
        with self.assertRaises(beside.Short):
            watch()

    def test_a_stage_that_does_not_count_its_passes_is_left_once_it_is_as_long_as_the_usual_way(self):
        """(27/12) A prompt written on a card that did not hold the text model: minutes."""
        watch = self.watch(26.0)
        self.now = 5.0
        watch.told(dict(stage='expanding prompt'))
        self.now = 20.0
        watch.told(dict(stage='expanding prompt'))
        self.now = 30.9
        watch()
        self.now = 31.1
        with self.assertRaises(beside.Short):
            watch()

    def test_a_pass_that_never_ends_is_left_at_its_next_layer(self):
        from runner.models import pool

        given = SimpleNamespace(gpu={'layer': 'weights'})
        self.watch()
        with beside.room(dict(vramGiB=5, lockedGiB=3, ramGiB=8, awaySeconds=30)):
            self.assertEqual(pool.WeightPool.bundle(given, 'layer'), 'weights')
            self.now = 31.0
            with self.assertRaises(beside.Short):
                pool.WeightPool.bundle(given, 'layer')
        self.assertEqual(pool.WeightPool.bundle(given, 'layer'), 'weights')

    def test_a_text_model_that_passes_layer_by_layer_is_watched_too(self):
        from runner.models import krea2_text, pool

        module, hooks = SimpleNamespace(_parameters={}), []
        module.named_parameters = lambda recurse: [('weight', None)]
        module.register_forward_pre_hook = hooks.append
        module.register_forward_hook = lambda *_args, **_named: None
        model = SimpleNamespace(named_modules=lambda: [('layer', module)], named_buffers=lambda: [])
        placed = SimpleNamespace(set_module_tensor_to_device=lambda *_args, **_named: None)
        layers = SimpleNamespace(Parameter=lambda value, requires_grad: value)
        fakes = {'accelerate': SimpleNamespace(), 'accelerate.utils': placed, 'torch': SimpleNamespace(nn=layers)}
        with patch.dict(sys.modules, {**fakes, 'torch.nn': layers}):
            krea2_text.stream_weights(model, lambda _key: 'weights', 'cuda')
        hooks[0](module, ())
        with patch.object(pool, 'watch', side_effect=beside.Short('late')), self.assertRaises(beside.Short):
            hooks[0](module, ())

    def test_a_stage_that_counts_something_else_is_not_mixed_with_the_passes(self):
        watch = self.watch()
        self.pass_after(watch, 7, 1.0)
        self.now += 20
        watch.told(dict(stage='decoding', step=8, total=40))
        watch.told(dict(stage='decoding', tile=1, tiles=12))


class FamiliesTests(unittest.TestCase):
    """What the pipelines say of a creation is what they do of it."""

    def files(self, *roles):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        named = {role: os.path.join(folder.name, role + '.safetensors') for role in roles}
        return {role: one_file(path, 100 * (place + 1)) for place, (role, path) in enumerate(named.items())}

    def test_krea_2(self):
        from runner.pipelines import krea2

        parts = self.files('model', 'textEncoder', 'vae')
        job = dict(components=parts, parameters=dict(width=1024, height=1024, steps=8))
        text, model, _vae = krea2.pieces(job, 24)
        self.assertEqual((model.passes, model.stage, text.passes), (8, 'denoising', 1))
        self.assertAlmostEqual(model.working, krea2.RESERVE_GIB + krea2.RESERVE_PER_MEGAPIXEL_GIB + krea2.AHEAD_GIB)
        self.assertGreater(model.weights, 0)
        self.assertAlmostEqual(model.work, work(4096, 1000, 28, 6144))
        # A prompt it writes itself: the encoder passes at every token where the card does not hold it whole.
        written = dict(job, parameters=dict(job['parameters'], expandPrompt=True), promptExpansion=dict(maxTokens=320))
        self.assertEqual([krea2.pieces(written, free)[0].passes for free in (24, 0.5)], [1, 321])
        self.assertEqual(krea2.pieces(job, 0.5)[0].passes, 1)
        wider = krea2.pieces(dict(job, parameters=dict(width=2048, height=1024, steps=8)), 24)[1]
        self.assertGreater(wider.work, 2 * model.work)
        self.assertIn(f"progress('{model.stage}', step=", Path(krea2.__file__).read_text(encoding='utf8'))

    def test_ltx_in_one_pass_and_in_two_and_never_a_video_that_reads_clips(self):
        from runner.pipelines import ltx25

        parts = self.files('model', 'textEncoder', 'vae', 'upscaler')
        asked = dict(width=1344, height=768, frames=145)
        job = dict(components=parts, parameters=asked, references=[dict(role='start_image')])
        text, small, large, vae = ltx25.pieces(job, 24)
        self.assertEqual((small.passes, small.after, large.passes, large.after), (8, 0, 3, 8))
        self.assertEqual(small.file, large.file)
        self.assertGreater(large.work, 4 * small.work)
        self.assertAlmostEqual(large.working, ltx25.working_gib(asked, 1344, 768, 0) + ltx25.AHEAD_GIB)
        self.assertGreater(vae.working, 3)
        self.assertEqual(len(ltx25.pieces(dict(job, parameters=dict(asked, width=512, height=288)), 24)), 3)
        self.assertIsNone(ltx25.pieces(dict(job, references=[dict(role='source_video')]), 24))
        self.assertIn(f"stage='{small.stage}', step=", Path(ltx25.__file__).read_text(encoding='utf8'))


def one_file(path, count):
    entries = {'w': {'dtype': 'I8', 'shape': [count, 10], 'data_offsets': [0, count * 10]}}
    header = json.dumps({'__metadata__': {'format': 'pt'}, **entries}).encode()
    with open(path, 'wb') as handle:
        handle.write(len(header).to_bytes(8, 'little') + header + bytes(count * 10))
    return path


if __name__ == '__main__':
    unittest.main()
