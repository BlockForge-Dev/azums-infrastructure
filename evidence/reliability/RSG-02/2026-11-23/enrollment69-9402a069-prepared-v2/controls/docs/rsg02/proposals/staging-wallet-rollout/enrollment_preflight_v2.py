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


def replacement_preflight(*, now, api, postgres, network, prepared_config,
                          runtime, frontend, watchdog, browser, foreground,
                          workers_paused):
    """Validate sanitized live-read metadata before a future scope is minted.

    The future separately reviewed executor must collect these observations;
    this pure function itself has no external authority or live data collector.
    """
    result = before_provider_dispatch(api, postgres, network, prepared_config)
    if workers_paused is not True:
        raise ValueError("financial workers must remain paused")
    if (runtime.get("current_user") != "azums_staging_runtime"
            or runtime.get("session_user") != "azums_staging_runtime"
            or runtime.get("schema_version") != 69
            or runtime.get("superuser") is not False
            or runtime.get("operator_writes") is not False):
        raise ValueError("verified schema69 restricted runtime required")
    if (frontend.get("source_sha256") != "c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03"
            or frontend.get("origin") != "https://staging.getazums.com"
            or frontend.get("handoff_checked") is not True):
        raise ValueError("reviewed frontend handoff required")
    if (watchdog.get("ready") is not True or watchdog.get("network") != BACKEND
            or watchdog.get("runtime_only") is not True
            or watchdog.get("provider_settings_mounted") is not False):
        raise ValueError("ready runtime-only internal watchdog required")
    if (browser.get("owner_id") != "163af4f1-ed18-4aad-ba8f-a791e2464c2e"
            or browser.get("organization_id") != "ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8"
            or any(browser.get(k) is not True for k in ("founder_authenticated", "mfa_verified", "workspace_member"))
            or foreground.get("foreground_matches_controlled_chrome") is not True
            or type(browser.get("browser_pid")) is not int or browser["browser_pid"] <= 0
            or foreground.get("controlled_browser_pid") != browser["browser_pid"]):
        raise ValueError("exact visible founder MFA session required")
    for observation, ttl in ((runtime, 30), (frontend, 30), (watchdog, 10),
                             (browser, 10), (foreground, 5)):
        sampled = observation.get("observed_epoch")
        if type(sampled) is not int or not 0 <= now - sampled <= ttl:
            raise ValueError("fresh local preflight observations required")
    result["status"] = "PASS_PURE_REPLACEMENT_PREFLIGHT_NOT_AUTHORIZATION"
    result["scope_issued"] = False
    return result
