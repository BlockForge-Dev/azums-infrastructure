"""Retain the network and authority regression checks for the corrected flow."""
import copy
import unittest
from enrollment_clientfix_preflight import BACKEND, before_provider_dispatch, watchdog_network, replacement_preflight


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

    def complete(self):
        api, postgres, network, config = self.fixture()
        return dict(now=1000,api=api,postgres=postgres,network=network,prepared_config=config,
            runtime=dict(current_user="azums_staging_runtime",session_user="azums_staging_runtime",
                         schema_version=69,superuser=False,operator_writes=False,observed_epoch=1000),
            frontend=dict(source_sha256="c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03",
                          origin="https://staging.getazums.com",handoff_checked=True,observed_epoch=1000),
            watchdog=dict(ready=True,network=BACKEND,runtime_only=True,provider_settings_mounted=False,observed_epoch=1000),
            browser=dict(owner_id="163af4f1-ed18-4aad-ba8f-a791e2464c2e",organization_id="ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8",
                         founder_authenticated=True,mfa_verified=True,workspace_member=True,browser_pid=42,observed_epoch=1000),
            foreground=dict(controlled_browser_pid=42,foreground_matches_controlled_chrome=True,observed_epoch=1000),workers_paused=True)

    def test_complete_preflight_never_mints_scope_or_external_authority(self):
        values=self.complete();saved=copy.deepcopy(values)
        result=replacement_preflight(**values)
        self.assertEqual(values,saved);self.assertFalse(result['scope_issued'])
        self.assertFalse(result['external_actions_authorized'])

    def test_incomplete_or_stale_observations_fail_before_issuance(self):
        for key in ('runtime','frontend','watchdog','browser','foreground'):
            for change in ({}, {'observed_epoch':0}):
                values=self.complete();values[key]=change
                with self.subTest(key=key,change=change),self.assertRaises(ValueError):replacement_preflight(**values)

    def test_unsafe_role_owner_watchdog_or_foreground_rejected(self):
        cases=[('runtime','operator_writes',True),('runtime','superuser',True),
               ('runtime','schema_version',68),('frontend','handoff_checked',False),
               ('watchdog','provider_settings_mounted',True),('watchdog','ready',False),
               ('browser','mfa_verified',False),('browser','owner_id','foreign'),
               ('foreground','controlled_browser_pid',43),('foreground','observed_epoch',1001)]
        for key,field,value in cases:
            values=self.complete();values[key][field]=value
            with self.subTest(key=key,field=field),self.assertRaises(ValueError):replacement_preflight(**values)


if __name__ == "__main__": unittest.main()
