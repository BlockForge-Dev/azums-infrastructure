"""Inject an explicit local-only retained fixture conflict after case resolution."""
from pathlib import Path
import json,uuid
from check_v2_m09 import sql
f=json.loads(Path('.local/m28-browser-fixtures.json').read_text());o=str(uuid.UUID(f['org']));id=str(uuid.UUID(f['source_id']))
sql(f"UPDATE payouts SET state='action_required_fixture',result_code='m28_browser_modeled_conflict',revision=revision+1,reservation_held=true WHERE organization_id='{o}' AND id='{id}' AND state='chain_finalized_fixture'")
assert sql(f"SELECT state FROM payouts WHERE organization_id='{o}' AND id='{id}'")=='action_required_fixture';print('PASS local browser fixture conflict injected; no network action or customer funds.')
