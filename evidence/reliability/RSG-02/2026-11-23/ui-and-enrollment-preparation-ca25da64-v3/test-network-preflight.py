"""Reproduce the multiple-network failure and test an internal-only selector."""
import copy
import unittest
from enrollment_preflight_v2 import BACKEND, before_provider_dispatch, watchdog_network


class EnrollmentPreflight(unittest.TestCase):
    def fixture(self):
        def container(service, networks):
            return {"Config": {"Labels": {"com.docker.compose.project": "azums-staging",
                     "com.docker.compose.service": service}}, "State": {"Running": True},
                    "NetworkSettings": {"Networks": networks}}
        backend = {"NetworkID": "backend-id"}
        api = container("api", {BACKEND: backend.copy(),
              "azums-staging_provider-egress": {"NetworkID": "egress-id"},
              "azums_hosted_ingress": {"NetworkID": "ingress-id"}})
        postgres = container("postgres", {BACKEND: backend.copy()})
        network = {"Name": BACKEND, "Id": "backend-id", "Internal": True,
                   "Scope": "local", "Labels": {"com.docker.compose.project": "azums-staging"}}
        config = {"services": {"api": {"networks": copy.deepcopy(api["NetworkSettings"]["Networks"])}}}
        return api, postgres, network, config

    def test_reproduces_old_prefix_assertion_with_two_staging_networks(self):
        api, postgres, network, config = self.fixture()
        legacy = [n for n in config["services"]["api"]["networks"] if n.startswith("azums-staging_")]
        self.assertEqual(len(legacy), 2)
        self.assertEqual(watchdog_network(api, postgres, network), BACKEND)

    def test_preflight_does_not_mutate_inputs_or_grant_authority(self):
        inputs = self.fixture(); saved = copy.deepcopy(inputs)
        result = before_provider_dispatch(*inputs)
        self.assertEqual(inputs, saved)
        self.assertEqual(result["provider_requests"], 0)
        self.assertFalse(result["external_actions_authorized"])
        self.assertEqual(result["watchdog_network"], BACKEND)

    def test_foreign_containers_and_stopped_services_rejected(self):
        for index in (0, 1):
            for field in ("project", "service", "running"):
                values = list(self.fixture()); obj = values[index]
                if field == "running": obj["State"]["Running"] = False
                else: obj["Config"]["Labels"]["com.docker.compose." + field] = "wrong"
                with self.subTest(index=index, field=field), self.assertRaises(ValueError):
                    before_provider_dispatch(*values)

    def test_egress_or_unverified_network_rejected(self):
        for changes in ({"Name": "azums-staging_provider-egress"}, {"Internal": False},
                        {"Internal": "true"}, {"Scope": "swarm"}, {"Id": ""},
                        {"Labels": {"com.docker.compose.project": "production"}}):
            values = list(self.fixture()); values[2].update(changes)
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                before_provider_dispatch(*values)

    def test_missing_or_different_database_network_rejected(self):
        for index in (0, 1):
            values = list(self.fixture()); values[index]["NetworkSettings"]["Networks"][BACKEND]["NetworkID"] = "other"
            with self.subTest(index=index), self.assertRaises(ValueError): before_provider_dispatch(*values)
        values = list(self.fixture()); values[1]["NetworkSettings"]["Networks"].pop(BACKEND)
        with self.assertRaises(ValueError): before_provider_dispatch(*values)

    def test_prepared_api_missing_backend_rejected(self):
        values = list(self.fixture()); values[3]["services"]["api"]["networks"].pop(BACKEND)
        with self.assertRaises(ValueError): before_provider_dispatch(*values)


if __name__ == "__main__": unittest.main()
