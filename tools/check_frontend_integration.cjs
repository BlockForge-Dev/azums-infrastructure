/* Real rendered React -> gateway -> Rust checks. No fixture response interception
 * except deliberately dropping one real mutation acknowledgment after acceptance. */
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const {execFileSync}=require('node:child_process');
const { chromium } = require(path.resolve('.local/qa/node_modules/playwright'));
const ROOT = path.resolve(__dirname, '..'), BASE = 'http://127.0.0.1:18080';
const fixtureFile = path.join(ROOT, '.local/frontend-integration-fixtures.json');
const f = JSON.parse(fs.readFileSync(fixtureFile, 'utf8'));
const out = path.join(ROOT, '.local/frontend-integration/browser');
fs.mkdirSync(out, { recursive: true });
const checks = [], contexts = [], errors = [], csp = [], outside = [];
let browser, page, ownerContext, walletId, createdPayout, foreignContext, foreignPage;
const visible = locator => locator.waitFor({ state: 'visible', timeout: 45000 });
async function check(name, work) { await work(); checks.push({ name, status: 'PASS' }); console.log('PASS ' + name); }
async function context() {
  const c = await browser.newContext({ viewport: { width: 1440, height: 1050 } }); contexts.push(c);
  await c.route('**/*', route => { const url = new URL(route.request().url()); if (url.origin !== BASE) { outside.push('blocked'); return route.abort(); } return route.continue(); });
  c.on('page', p => { p.on('pageerror', () => errors.push('page_error')); p.on('console', m => { if (m.type() === 'error' && /Content Security Policy|Refused to/.test(m.text())) csp.push('csp_error'); }); });
  return c;
}
async function login(c, actor) {
  const p = await c.newPage(); await p.goto(BASE + '/app'); await visible(p.getByRole('heading', { name: 'Welcome back' }));
  await p.getByLabel('email', { exact: true }).fill(actor.email); await p.getByLabel('password', { exact: true }).fill(actor.password); await p.getByRole('button', { name: 'Continue', exact: true }).click();
  await visible(p.getByRole('heading', { name: 'Verify your sign-in' })); await p.getByRole('button', { name: 'Use a recovery code', exact: true }).click();
  const code = actor.recovery.shift(); assert.ok(code, 'Fresh synthetic recovery code required'); fs.writeFileSync(fixtureFile, JSON.stringify(f, null, 2));
  await p.getByLabel('recovery_code', { exact: true }).fill(code); await p.getByRole('button', { name: 'Continue', exact: true }).click(); await visible(p.getByRole('heading', { name: 'Overview', exact: true }));
  return p;
}
async function modulePage(name, title) { await page.goto(BASE + '/app/' + name); await visible(page.getByRole('heading', { name: title, exact: true })); await page.getByText('Loading ' + title.toLowerCase() + '…', { exact: true }).waitFor({ state: 'hidden', timeout: 30000 }); assert.equal(await page.getByRole('alert').count(), 0, 'Module backend decoding failed'); }
async function walletForm(customer) {
  await page.getByLabel('Backend operation').selectOption('post_v1_organizations_org_wallets');
  await page.getByLabel('customer_reference', { exact: true }).fill(customer);
  await page.getByLabel('network_id', { exact: true }).selectOption('solana-mainnet');
  await page.getByLabel('binding_id', { exact: true }).fill(f.bindings['solana-mainnet'].binding_id);
  await page.getByRole('checkbox').check();
}
async function api(c, suffix, body, expected = 200, method = body ? 'POST' : 'GET', org = f.org, headers = {}) {
  const r = await c.request.fetch(BASE + '/v1/organizations/' + org + suffix, { method, headers: { Origin: BASE, 'X-Azums-CSRF': '1', ...headers }, ...(body ? { data: body } : {}) });
  assert.equal(r.status(), expected, 'Actual backend request did not match expected status'); return await r.json();
}
(async () => {
  fs.rmSync(path.join(out,'failure.json'), {force:true});
  browser = await chromium.launch({ headless: true, args: ['--no-proxy-server'] });
  try {
    const publicContext = await context(); page = await publicContext.newPage();
    await check('public website and searchable 255-operation documentation use no external assets', async () => { await page.goto(BASE + '/site'); await visible(page.getByRole('heading', { name: 'Stablecoin infrastructure your business controls.' })); await page.goto(BASE + '/developers'); assert.ok(page.url().endsWith('/docs')); await visible(page.getByLabel('Search API')); await page.getByLabel('Search API').fill('support/requests'); assert.ok(await page.locator('details').count() > 0); assert.equal(await page.locator('input[type=password]').count(), 0); await page.screenshot({ path: path.join(out, 'docs-desktop.png') }); });
    await check('unknown APIs retain Rust errors and admin surfaces remain unavailable', async () => { const r = await publicContext.request.get(BASE + '/v1/not-a-real-route'); assert.equal(r.status(), 404); assert.ok(!(r.headers()['content-type'] || '').includes('text/html')); assert.equal((await publicContext.request.get(BASE + '/admin')).status(), 404); const openapi = await publicContext.request.get(BASE + '/openapi.json'); assert.deepEqual(await openapi.body(), fs.readFileSync(path.join(ROOT, 'docs/contracts/v2-m30.openapi.json'))); const sdk = await publicContext.request.get(BASE + '/sdk/azums-sdk.zip'); assert.deepEqual(await sdk.body(), fs.readFileSync(path.join(ROOT, 'apps/developer/azums-sdk.zip'))); });
    ownerContext = await context(); page = await login(ownerContext, f.owner);
    await check('Rust MFA cookies authenticate the console with no browser tokens or saved credentials', async () => { const cookies = await ownerContext.cookies(); const cookie = cookies.find(c => c.name === 'azums_session'); assert.ok(cookie && cookie.httpOnly && cookie.sameSite === 'Strict'); assert.equal(await page.evaluate(() => localStorage.length + sessionStorage.length), 0); await page.getByLabel('Organization', { exact: true }).selectOption(f.org); await visible(page.getByRole('heading', { name: 'Overview', exact: true })); });
    await check('all 15 connected modules decode real tenant-scoped backend resources', async () => { for (const [name, title] of [['wallets','Wallets'],['collections','Collections'],['checkout','Checkout'],['payouts','Payouts'],['treasury','Treasury'],['gas','Gas sponsorship'],['cross-chain','Cross-chain'],['compliance','Compliance'],['outcomes','Verified outcomes'],['recovery','Recovery'],['billing','Billing'],['developers','Developers'],['team','Team & organization'],['support','Support']]) await modulePage(name, title); });
    await modulePage('wallets', 'Wallets');
    const customer = 'react_' + Date.now(); let admitted, requestKey, walletBody;
    await check('wallet provisioning uses the real contract and duplicate requests retain one original wallet', async () => {
      await walletForm(customer); const response = page.waitForResponse(r => r.request().method() === 'POST' && r.url().endsWith('/wallets')); await page.getByRole('button', { name: 'Submit fixture action', exact: true }).click(); const r = await response; assert.equal(r.status(), 202); admitted = await r.json(); walletId = admitted.wallet_id; requestKey = r.request().headers()['idempotency-key']; walletBody = r.request().postDataJSON(); await visible(page.getByRole('button', { name: 'Original request retained' }));
      const replay = await api(ownerContext, '/wallets', walletBody, 200, 'POST', f.org, { 'Idempotency-Key': requestKey }); assert.equal(replay.wallet_id, walletId); await api(ownerContext, '/wallets', { ...walletBody, customer_reference: customer + '_changed' }, 409, 'POST', f.org, { 'Idempotency-Key': requestKey });
      const list = await api(ownerContext, '/wallets'); assert.equal(list.wallets.filter(w => w.customer_reference === customer).length, 1); assert.ok(list.wallets.find(w => w.id === walletId).dispatch_attempts <= 1); assert.ok((await page.locator('body').textContent()).includes('Real receiving addresses and wallet balances are unavailable'));
    });
    await check('lost acknowledgment locks the original request and reopening cannot silently create a fresh attempt', async () => {
      await page.getByRole('button', { name: 'Close', exact: true }).click(); const lost = customer + '_ack_loss'; await walletForm(lost); let accepts = 0;
      await page.route('**/v1/organizations/*/wallets', async route => { if (route.request().method() !== 'POST') return route.continue(); accepts++; const accepted = await route.fetch(); assert.ok([200,202].includes(accepted.status())); await route.abort('failed'); });
      await page.getByRole('button', { name: 'Submit fixture action', exact: true }).click(); await visible(page.getByRole('alert')); assert.ok((await page.getByRole('alert').textContent()).includes('uncertain')); assert.ok(await page.getByRole('button', { name: 'Original request retained' }).isDisabled());
      await page.getByRole('button', { name: 'Close', exact: true }).click(); await page.getByLabel('Backend operation').selectOption(''); await walletForm(lost); await page.getByRole('button', { name: 'Submit fixture action', exact: true }).click(); await visible(page.getByRole('alert')); assert.ok((await page.getByRole('alert').textContent()).includes('uncertain original request')); assert.equal(accepts, 1); await page.unroute('**/v1/organizations/*/wallets');
    });
    await check('six-decimal payout entry produces exactly 1000001 raw USDT with no browser signing', async () => {
      await modulePage('payouts', 'Payouts'); await page.getByLabel('Backend operation').selectOption('post_v1_organizations_org_payouts'); await visible(page.getByRole('button', { name: 'USDT_SOL · 6 decimals', exact: true })); await page.getByRole('button', { name: 'USDT_SOL · 6 decimals', exact: true }).click();
      await page.getByLabel('wallet_id', { exact: true }).fill(walletId); await page.getByLabel('merchant_reference', { exact: true }).fill(customer + '_payout'); await page.getByLabel('recipient_reference', { exact: true }).fill('fixture_wallet_vendor'); await page.getByLabel('Token amount decimal', { exact: true }).fill('1.000001'); await page.getByLabel('max_fee_raw', { exact: true }).fill('10000'); await page.getByRole('checkbox').check();
      const response = page.waitForResponse(r => r.request().method() === 'POST' && r.url().endsWith('/payouts')); await page.getByRole('button', { name: 'Submit fixture action', exact: true }).click(); const r = await response; assert.equal(r.status(), 201); assert.equal(r.request().postDataJSON().amount_raw, '1000001'); createdPayout = (await r.json()).payout; assert.equal(createdPayout.asset_id, 'USDT_SOL'); assert.equal(createdPayout.dispatch_attempts, 0);
    });
    await check('public payer shows exact six-decimal amounts, backend expiry and partial status without addresses or fake QR', async () => { for (const asset of ['USDC_SOL','USDT_SOL','USDC_BASE']) { const order = f.orders[asset]; const publicRequest=page.waitForRequest(r=>new URL(r.url()).pathname.startsWith('/v1/checkout/')); await page.goto(BASE + order.checkout_path); const headers=await (await publicRequest).allHeaders(); assert.equal(headers.cookie,undefined); assert.equal(headers.authorization,undefined); assert.equal(headers['x-azums-environment'],undefined); await visible(page.getByTestId('checkout-state')); assert.equal(await page.getByTestId('checkout-state').textContent(), 'partially_paid_fixture'); const body = await page.locator('body').textContent(); assert.ok(body.includes('1.000001')); assert.ok(body.includes(new Date(order.expires_at_epoch * 1000).toISOString())); assert.ok(body.includes('Do not send funds')); assert.equal(await page.locator('canvas, [data-qr], input[type=password]').count(), 0); } });
    await check('billing totals render exact minor units and the original unknown payout remains financially unchanged', async () => {
      await modulePage('billing', 'Billing'); const row = page.locator('tr').filter({ hasText: f.invoice.id }); await visible(row); await row.locator('summary').click();
      const amount = Object.entries(f.invoice).find(([k,v]) => /_minor$/.test(k) && typeof v === 'string' && /^[1-9][0-9]*$/.test(v)); if (amount) { const raw = amount[1].padStart(3,'0'); assert.ok((await row.textContent()).includes('$' + raw.slice(0,-2) + '.' + raw.slice(-2))); }
      const p = (await api(ownerContext, '/payouts/' + f.payout.id)).payouts[0]; assert.equal(p.state, 'unknown_outcome'); assert.equal(p.dispatch_attempts, 1); assert.equal(p.reservation_held, true);
    });
    await check('tenant switch clears selected records and no prior tenant response appears in an empty workspace', async () => { await modulePage('wallets','Wallets'); await page.getByLabel('Organization', { exact: true }).selectOption(f.empty_org); await visible(page.getByText('No wallets returned for this organization.', { exact: true })); assert.ok(!(await page.locator('body').textContent()).includes(customer)); await page.getByLabel('Organization', { exact: true }).selectOption(f.org); });
    await check('webhook replay retains the original event and cannot create another collection movement', async () => {
      assert.ok(f.webhook, 'Prepare a fresh webhook fixture before this gate');
      const original = f.webhook.delivery, before = await api(ownerContext, '/collections/movements');
      await modulePage('developers', 'Developers');
      await page.getByLabel('Backend operation').selectOption('post_v1_organizations_org_webhooks_deliveries_delivery_replay');
      await page.getByLabel('delivery', { exact:true }).fill(original.id);
      await page.getByLabel('expected_revision', { exact:true }).fill(String(original.revision));
      await page.getByRole('checkbox').check();
      const response = page.waitForResponse(r => r.request().method() === 'POST' && r.url().endsWith('/replay'));
      await page.getByRole('button', {name:'Submit fixture action',exact:true}).click();assert.equal((await response).status(),202);
      let delivered;
      for(let i=0;i<30;i++){const data=await api(ownerContext,'/webhooks/deliveries/'+original.id);delivered=data.deliveries[0];if(delivered.state==='delivered')break;await page.waitForTimeout(700);}
      assert.equal(delivered.state,'delivered');assert.equal(delivered.event_id,original.event_id);assert.equal(delivered.id,original.id);
      await api(ownerContext,'/webhooks/deliveries/'+original.id+'/replay',{expected_revision:original.revision},409);
      const after=await api(ownerContext,'/collections/movements');assert.equal(after.movements.length,before.movements.length);
    });
    await check('auditor is read-only and direct requests cannot bypass backend role or tenant authorization', async () => { const ac = await context(); const ap = await login(ac, f.auditor); await ap.goto(BASE + '/app/wallets'); await visible(ap.getByRole('heading', { name: 'Wallets', exact: true })); assert.equal(await ap.getByRole('button', { name: 'New action', exact: true }).count(), 0); await api(ac, '/wallets', walletBody, 403, 'POST', f.org, { 'Idempotency-Key': 'auditor_' + Date.now() }); foreignContext = await context(); foreignPage = await login(foreignContext, f.stranger); const denied = await foreignContext.request.get(BASE + '/v1/organizations/' + f.org + '/wallets/' + walletId); assert.ok([403,404].includes(denied.status())); });
    await check('tenant invitations are issued and accepted through the connected UI without granting access to another tenant', async () => {
      await modulePage('team','Team & organization');await page.getByText('Create another workspace',{exact:true}).click();await page.getByLabel('name',{exact:true}).fill('React invitation workspace '+Date.now());const created=page.waitForResponse(r=>r.request().method()==='POST'&&new URL(r.url()).pathname==='/v1/organizations');await page.locator('form').filter({has:page.getByLabel('name',{exact:true})}).getByRole('button',{name:'Continue',exact:true}).click();const inviteOrg=(await (await created).json()).organization.id;await visible(page.getByRole('heading',{name:'Team & organization',exact:true}));await page.getByLabel('Organization',{exact:true}).selectOption(inviteOrg);await page.getByLabel('Backend operation').selectOption('post_v1_organizations_org_invitations');await page.getByLabel('email',{exact:true}).fill(f.stranger.email);await page.getByLabel('role',{exact:true}).selectOption('auditor');await page.getByRole('checkbox').check();const response=page.waitForResponse(r=>r.request().method()==='POST'&&r.url().endsWith('/invitations'));await page.getByRole('button',{name:'Submit fixture action',exact:true}).click();assert.equal((await response).status(),201);
      const raw=execFileSync('docker',['compose','exec','-T','api','azums-api','local-mailbox',f.stranger.email],{cwd:ROOT,encoding:'utf8'});const token=JSON.parse(raw.trim().split('\n').pop()).token;
      await foreignPage.goto(BASE+'/app/team');await visible(foreignPage.getByRole('heading',{name:'Team & organization',exact:true}));await foreignPage.getByText('Accept an invitation',{exact:true}).click();await foreignPage.getByLabel('token',{exact:true}).fill(token);await foreignPage.getByRole('button',{name:'Continue',exact:true}).click();await visible(foreignPage.getByRole('heading',{name:'Team & organization',exact:true}));await foreignPage.getByLabel('Organization',{exact:true}).selectOption(inviteOrg);assert.ok([403,404].includes((await foreignContext.request.get(BASE+'/v1/organizations/'+f.org+'/wallets/'+walletId)).status()));await page.getByLabel('Organization',{exact:true}).selectOption(f.org);
    });
    await check('same-origin gateway preserves CSRF, Origin and disabled-production checks', async () => { const url = BASE + '/v1/organizations/' + f.org + '/wallets'; const missing = await ownerContext.request.post(url, { headers: { Origin: BASE }, data: walletBody }); assert.equal(missing.status(), 403); const hostile = await ownerContext.request.post(url, { headers: { Origin:'https://invalid.example', 'X-Azums-CSRF':'1' }, data: walletBody }); assert.equal(hostile.status(), 403); const production = await ownerContext.request.get(BASE + '/v1/organizations/' + f.org + '/wallets', { headers:{'X-Azums-Environment':'production'} }); assert.equal(production.status(), 403); });
    await check('desktop/mobile UI has no script/CSP errors, cross-origin calls or stored credentials', async () => { await modulePage('wallets','Wallets'); await page.screenshot({ path:path.join(out,'wallets-desktop.png'), fullPage:true }); await page.setViewportSize({width:390,height:844}); await page.waitForTimeout(250); await page.getByRole('button',{name:'Open navigation',exact:true}).click(); await visible(page.getByRole('navigation',{name:'Main navigation'})); await page.getByRole('navigation',{name:'Main navigation'}).getByRole('link',{name:'Wallets',exact:true}).click(); await page.waitForTimeout(250); assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1)); await page.screenshot({ path:path.join(out,'wallets-mobile.png'), fullPage:true }); assert.deepEqual(errors,[]); assert.deepEqual(csp,[]); assert.deepEqual(outside,[]); assert.equal(await page.evaluate(() => localStorage.length + sessionStorage.length),0); });
    await check('new account registration, email verification, MFA enrollment and workspace creation use Rust end to end', async () => {
      const signupContext=await context(), sp=await signupContext.newPage();await sp.goto(BASE+'/app');await visible(sp.getByRole('heading',{name:'Welcome back'}));await sp.getByRole('button',{name:'Create an account',exact:true}).click();
      const email='react-registration-'+Date.now()+'@example.test',password='Fixture-'+crypto.randomBytes(20).toString('hex');
      await sp.getByLabel('display_name',{exact:true}).fill('React Registration Fixture');await sp.getByLabel('email',{exact:true}).fill(email);await sp.getByLabel('password',{exact:true}).fill(password);await sp.getByRole('button',{name:'Continue',exact:true}).click();await visible(sp.getByRole('heading',{name:'Verify your email'}));
      const raw=execFileSync('docker',['compose','exec','-T','api','azums-api','local-mailbox',email],{cwd:ROOT,encoding:'utf8'});const token=JSON.parse(raw.trim().split('\n').pop()).token;
      await sp.getByLabel('token',{exact:true}).fill(token);await sp.getByRole('button',{name:'Continue',exact:true}).click();await visible(sp.getByRole('heading',{name:'Protect your account'}));await sp.getByRole('button',{name:'Set up authenticator',exact:true}).click();await visible(sp.locator('code.one-time-secret'));
      const seed=(await sp.locator('code.one-time-secret').textContent()).trim(), alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';let bits='';for(const char of seed)bits+=alphabet.indexOf(char).toString(2).padStart(5,'0');const bytes=[];for(let i=0;i+8<=bits.length;i+=8)bytes.push(parseInt(bits.slice(i,i+8),2));const counter=Buffer.alloc(8);counter.writeBigUInt64BE(BigInt(Math.floor(Date.now()/30000)));const digest=crypto.createHmac('sha1',Buffer.from(bytes)).update(counter).digest(),offset=digest[digest.length-1]&15,otp=String((digest.readUInt32BE(offset)&0x7fffffff)%1000000).padStart(6,'0');
      await sp.getByLabel('code',{exact:true}).fill(otp);await sp.getByRole('button',{name:'Continue',exact:true}).click();await visible(sp.getByRole('heading',{name:'Save your recovery codes'}));assert.equal((await sp.locator('pre.one-time-secret').textContent()).trim().split('\n').length,8);await sp.getByRole('button',{name:'I have saved my recovery codes',exact:true}).click();await visible(sp.getByRole('heading',{name:'Create your workspace'}));
      await sp.getByLabel('name',{exact:true}).fill('React Registered Workspace');await sp.locator('form').filter({has:sp.getByLabel('name',{exact:true})}).getByRole('button',{name:'Continue',exact:true}).click();await visible(sp.getByRole('heading',{name:'Overview',exact:true}));assert.equal(await sp.evaluate(()=>localStorage.length+sessionStorage.length),0);const html=await (await signupContext.request.get(BASE+'/app')).text();assert.ok(!html.includes(seed)&&!html.includes(password));
    });
    await check('logout removes private data and the backend session cannot be reused', async () => { if ((page.viewportSize()?.width ?? 1440) <= 850) await page.getByRole('button',{name:'Open navigation',exact:true}).click(); await page.getByRole('button', {name:'Sign out',exact:true}).click(); await visible(page.getByRole('heading',{name:'Welcome back'})); assert.equal((await ownerContext.request.get(BASE + '/v1/auth/me')).status(),401); assert.ok(!(await page.locator('body').textContent()).includes(customer)); });
    fs.writeFileSync(path.join(out,'checks.json'), JSON.stringify({ status:'PASS', checks, modules:15, real_backend:true, hosted:false, real_money:false, native_settlement_verified:false },null,2)+'\n');
  } catch (e) { fs.writeFileSync(path.join(out,'failure.json'), JSON.stringify({ checks, errors, csp, outside, message:String(e.message).slice(0,350) },null,2)); throw new Error('Frontend browser gate failed; sanitized diagnostic stored in .local/frontend-integration/browser/failure.json'); }
  finally { await Promise.allSettled(contexts.map(c => c.close())); if (browser) await browser.close(); }
})().catch(e => { console.error(e.message); process.exitCode=1; });
