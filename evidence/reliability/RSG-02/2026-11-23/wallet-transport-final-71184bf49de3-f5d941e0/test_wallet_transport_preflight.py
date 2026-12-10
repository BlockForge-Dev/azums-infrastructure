import unittest
from wallet_transport_preflight import permits


class TransportPolicy(unittest.TestCase):
    def test_dashboard_self_policy_blocks_cross_origin_api(self):
        self.assertFalse(permits("connect-src 'self' https://api.stripe.com"))

    def test_explicit_target_and_https_scheme(self):
        self.assertTrue(permits('connect-src https://api.turnkey.com'))
        self.assertTrue(permits('connect-src https:'))

    def test_default_policy_applies_if_connect_missing(self):
        self.assertFalse(permits("default-src 'self'"))
        self.assertTrue(permits("default-src https://api.turnkey.com"))

    def test_empty_none_and_other_scheme_block(self):
        for value in ['connect-src', "connect-src 'none'", 'connect-src http://api.turnkey.com']:
            self.assertFalse(permits(value))

    def test_wildcard_and_host_boundaries(self):
        self.assertTrue(permits('connect-src https://*.turnkey.com'))
        for host in ['https://turnkey.com','https://api.turnkey.com.evil.invalid','https://*.evilturnkey.com']:
            self.assertFalse(permits('connect-src '+host))

    def test_ports_paths_and_first_duplicate_are_checked(self):
        self.assertFalse(permits('connect-src https://api.turnkey.com:444'))
        self.assertFalse(permits('connect-src https://api.turnkey.com/other/'))
        self.assertFalse(permits("connect-src 'self'; connect-src https://api.turnkey.com"))

    def test_path_is_exact_unless_source_ends_in_slash(self):
        self.assertFalse(permits('connect-src https://api.turnkey.com/public/v1/submit/create'))
        self.assertTrue(permits('connect-src https://api.turnkey.com/public/v1/submit/'))


if __name__=='__main__':
    unittest.main()
