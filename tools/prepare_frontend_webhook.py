"""Add a fresh dead-letter fixture for revision-bound UI replay, using existing APIs."""
from pathlib import Path
import json
import check_v2_m30 as suite
from frontend import ready


def prepare():
    root = Path(__file__).resolve().parents[1]
    ready('http://127.0.0.1:18080/health/ready')
    file = root/'.local/frontend-integration-fixtures.json'
    data = json.loads(file.read_text())
    actor = data['owner']
    c = suite.iam.Client()
    c.call('/v1/auth/login', {'email': actor['email'], 'password': actor['password']})
    c.call('/v1/auth/mfa/verify', {'code': suite.iam.otp(actor['seed'])})
    suite.pay.pace(c)
    f = {**data, 'client': c, 'env': suite.LOCAL}
    hook = suite.checkout.collections.endpoint(c, data['org'], 'React replay fixture')
    suite.checkout.collections.control(c, data['org'], hook['endpoint_id'], 'permanent_error')
    source = suite.outcomes.fresh_collection(f, 'frontend-webhook-replay')
    order = suite.checkout.create(c, data['org'], source)['order']
    suite.checkout.feed(c, data['org'], source, raw='500000')
    def delivery():
        values = c.call(suite.root(data['org'])+'/webhooks/deliveries')['deliveries']
        return next((d for d in values if d['endpoint_id'] == hook['endpoint_id'] and d['state'] == 'dead_letter'), None)
    current = suite.checkout.until(delivery)
    suite.checkout.collections.control(c, data['org'], hook['endpoint_id'], 'accept')
    data['webhook'] = {'endpoint_id': hook['endpoint_id'], 'delivery': current, 'order_id': order['id']}
    file.write_text(json.dumps(data, indent=2)+'\n')
    print('PASS fresh dead-letter webhook prepared for UI replay; credentials omitted.', flush=True)


if __name__ == '__main__':
    prepare()
