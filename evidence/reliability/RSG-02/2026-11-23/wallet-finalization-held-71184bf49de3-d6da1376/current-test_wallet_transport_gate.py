"""A public CSP check alone must never open an enrollment/creation window."""
import unittest
from unittest.mock import patch
import finalization_session as session


class TransportGate(unittest.TestCase):
    def test_absent_transport_proof_stops_before_any_binding_or_session(self):
        with patch.object(session,'fresh',side_effect=FileNotFoundError), patch.object(session,'binding') as binding:
            with self.assertRaises(FileNotFoundError):session.serve()
            binding.assert_not_called()

    def test_csp_only_permission_cannot_be_promoted_to_transport_acceptance(self):
        with patch.object(session,'fresh',return_value={'status':'CSP_PERMITS_TARGET_OTHER_TRANSPORT_CHECKS_REQUIRED'}), patch.object(session,'binding') as binding:
            with self.assertRaises(AssertionError):session.serve()
            binding.assert_not_called()

    def test_claimed_success_with_browser_security_bypass_is_rejected(self):
        value={'status':'PASS_EXACT_NATIVE_TRANSPORT_LOCALLY_AND_EXTERNALLY_VERIFIED',
               'origin':'https://app.turnkey.com','browser_security_bypassed':True}
        with patch.object(session,'fresh',return_value=value), patch.object(session,'binding') as binding:
            with self.assertRaises(AssertionError):session.serve()
            binding.assert_not_called()


if __name__=='__main__':unittest.main()
