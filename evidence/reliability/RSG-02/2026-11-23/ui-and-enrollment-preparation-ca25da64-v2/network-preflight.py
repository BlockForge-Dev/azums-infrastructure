"""Offline-only network preflight for a future reviewed enrollment runner.

This module cannot issue provider, Docker, SSH, database or browser operations.
The frozen failed runner and its authorization manifest remain unchanged.
"""
from copy import deepcopy

PROJECT = "azums-staging"
BACKEND = PROJECT + "_backend"


def watchdog_network(api, postgres, network):
    """Choose the verified internal Postgres network, never provider egress."""
    for container, service in ((api, "api"), (postgres, "postgres")):
        labels = container["Config"].get("Labels", {})
        if (labels.get("com.docker.compose.project") != PROJECT
                or labels.get("com.docker.compose.service") != service):
            raise ValueError("exact staging API and database required")
        if not container["State"]["Running"]:
            raise ValueError("both staging services must be running")
    if (network.get("Name") != BACKEND or network.get("Internal") is not True
            or network.get("Scope") != "local"
            or network.get("Labels", {}).get("com.docker.compose.project") != PROJECT):
        raise ValueError("verified staging internal backend required")
    identity = network.get("Id")
    if not isinstance(identity, str) or not identity:
        raise ValueError("network identity required")
    for container in (api, postgres):
        binding = container["NetworkSettings"]["Networks"].get(BACKEND)
        if not binding or binding.get("NetworkID") != identity:
            raise ValueError("both services must share the verified backend")
    return BACKEND


def before_provider_dispatch(api, postgres, network, prepared_config):
    """Run this BEFORE consuming eligibility or issuing its finite approval.

    Return only a detached preflight result; callers must recheck live state
    before a separately authorized mutation. No approval or expiry is minted.
    """
    selected = watchdog_network(api, postgres, network)
    service = prepared_config["services"]["api"]
    if selected not in service["networks"]:
        raise ValueError("prepared API must retain its internal backend")
    return {"status": "PASS_OFFLINE_NETWORK_PREFLIGHT_ONLY",
            "watchdog_network": selected,
            "api_networks": sorted(deepcopy(service["networks"])),
            "provider_requests": 0, "external_actions_authorized": False}
