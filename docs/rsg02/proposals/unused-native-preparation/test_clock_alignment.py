import unittest
from clock_alignment import align


class Clock:
    def __init__(self,epoch,stalled=False):self.epoch=epoch;self.tick=0.;self.stalled=stalled
    def sleep(self,seconds):
        self.tick+=seconds
        if not self.stalled:self.epoch+=seconds


class Tests(unittest.TestCase):
    def test_recorded_seven_second_lag_waits_without_extending_expiry(self):
        c=Clock(1795486835.810756)
        r=align(1795486842,1795487741,clock=lambda:c.epoch,monotonic=lambda:c.tick,sleep=c.sleep)
        self.assertGreaterEqual(r['client_epoch_after'],1795486843)
        self.assertEqual(r['expires_epoch'],1795487741);self.assertFalse(r['expiry_extended'])
        self.assertLess(r['waited_seconds'],9)

    def test_ahead_client_does_not_change_body_or_expiry(self):
        c=Clock(10010)
        r=align(10000,10900,clock=lambda:c.epoch,monotonic=lambda:c.tick,sleep=c.sleep)
        self.assertEqual(r['waited_seconds'],0);self.assertEqual(r['issued_epoch'],10000)

    def test_large_offset_stops_before_waiting(self):
        c=Clock(9000)
        with self.assertRaises(ValueError):align(10000,10900,clock=lambda:c.epoch,monotonic=lambda:c.tick,sleep=c.sleep)
        self.assertEqual(c.tick,0)

    def test_stalled_or_backward_clock_cannot_keep_window_alive(self):
        c=Clock(9995,stalled=True)
        with self.assertRaises(TimeoutError):align(10000,10900,clock=lambda:c.epoch,monotonic=lambda:c.tick,sleep=c.sleep,maximum_wait=10)

    def test_expired_dispatch_margin_is_not_relaxed(self):
        c=Clock(10540)
        with self.assertRaises(ValueError):align(10000,10900,clock=lambda:c.epoch,monotonic=lambda:c.tick,sleep=c.sleep)


if __name__=='__main__':unittest.main(verbosity=2)
