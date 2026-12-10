"""Apply additive SDK and Lovable-content improvements only to the isolated copy."""
from pathlib import Path
import hashlib,json,sys
ROOT=Path(__file__).resolve().parents[4];sys.path.insert(0,str(ROOT/'tools'))
from generate_frontend_contract import wire
W=ROOT/'.local/strategy/2026-11-22-correctness'
def edit(name,old,new):
    p=W/name;s=p.read_text(encoding='utf-8');assert old in s,name;s=s.replace(old,new,1);p.write_text(s,encoding='utf-8')
def main():
    metadata=json.loads((ROOT/'apps/web/src/api/native-contract.json').read_text())
    ids=['get_v1_organizations_org_native_'+s for s in ['collections','orders','payouts','treasury','records','outcomes','billing']]
    selected={k:metadata[k] for k in ids}
    assert all(v['method']=='GET' and list(__import__('re').findall(r'\{([^}]+)\}',v['path']))==['org'] for v in selected.values())
    def no_refs(v):
        if isinstance(v,dict):assert '$ref' not in v;[no_refs(x) for x in v.values()]
        elif isinstance(v,list):[no_refs(x) for x in v]
    no_refs(selected)
    lines=['// Generated from the unchanged native-contract.json. Read-only, staging only.','export interface NativeReadOperations {']
    for k,v in selected.items():lines.append(json.dumps(k)+': { input: Record<string, never>; output: '+wire(v['response'])+' };')
    lines+=['}','export type NativeReadName=keyof NativeReadOperations;','export const nativeReads = '+json.dumps({k:{'method':'GET','path':v['path'],'idempotency':False,'hasBody':False} for k,v in selected.items()},indent=2)+' as const;','export const nativeReadSchemas = '+json.dumps({k:v['response'] for k,v in selected.items()},indent=2)+' as const;']
    (W/'sdk/typescript/src/native-readonly.ts').write_text('\n'.join(lines)+'\n',encoding='utf-8')
    original=(ROOT/'apps/web/src/api/contract.ts').read_text(encoding='utf-8')
    validator='// Reuses the existing browser contract validator, without browser imports.\n// Original SHA256: '+hashlib.sha256(original.encode()).hexdigest()+'\n'
    validator+=original[original.index('export type Schema'):original.index('export type Parameter')]
    validator+='export function resolve(schema: Schema): Schema { if(schema.$ref)throw Error("Inline schema required");return schema; }\n'
    validator+=original[original.index('export function validate'):]
    (W/'sdk/typescript/src/native-validation.ts').write_text(validator,encoding='utf-8')
    sdk='sdk/typescript/src/index.ts'
    edit(sdk,"import { operations } from './operations.js';","import { operations } from './operations.js';\nimport {nativeReads,nativeReadSchemas,type NativeReadOperations,type NativeReadName} from './native-readonly.js';\nimport {validate,type Schema} from './native-validation.js';\nexport type {NativeReadOperations,NativeReadName} from './native-readonly.js';\nexport class AzumsContractError extends Error { constructor(){super('Response did not match the authorized workspace contract.');this.name='AzumsContractError';} }")
    edit(sdk,'apiKey: string; timeoutMs?',"apiKey: string; environment?: 'sandbox'|'staging'; timeoutMs?")
    edit(sdk,'#timeout: number;','#timeout: number; #environment: \'sandbox\'|\'staging\';')
    edit(sdk,"if(!/^azums_test_[a-f0-9]{64}$/.test(options.apiKey))throw new TypeError('A scoped sandbox API credential is required.');","const environment=options.environment??'sandbox';\n    if(!['sandbox','staging'].includes(environment))throw new TypeError('Sandbox or explicit read-only staging only.');\n    const pattern=environment==='sandbox'?/^azums_test_[a-f0-9]{64}$/:/^azums_staging_[a-f0-9]{64}$/;\n    if(!pattern.test(options.apiKey))throw new TypeError('A scoped environment-matched API credential is required.');\n    this.#environment=environment;")
    edit(sdk,"namespace:'sandbox'","namespace:this.#environment==='sandbox'?'sandbox':'staging-readonly'")
    edit(sdk,"    const op=operations[operation];if(!op)throw new TypeError('Known SDK operation required.');", """    if(this.#environment!=='sandbox')throw new TypeError('Historical operations are sandbox only. Use nativeRead for staging.');
    return this.#send(operation,operations[operation],input) as Promise<Operations[K]['output']>;
  }
  async nativeRead<K extends NativeReadName>(operation:K,input:NativeReadOperations[K]['input']):Promise<NativeReadOperations[K]['output']>{
    if(this.#environment!=='staging')throw new TypeError('Native reads require an explicit staging credential.');
    return this.#send(operation,nativeReads[operation],input,operation) as Promise<NativeReadOperations[K]['output']>;
  }
  async #send(operation:string,op:{method:string;path:string;idempotency:boolean;hasBody:boolean}|undefined,input:unknown,native?:NativeReadName):Promise<unknown>{
    if(!op)throw new TypeError('Known SDK operation required.');""")
    edit(sdk,"    return value as Operations[K]['output'];", """    if(native){
      try{validate(nativeReadSchemas[native] as unknown as Schema,value);}
      catch{throw new AzumsContractError();}
      const context=value as {organization_id?:unknown;environment?:unknown};
      if(context.organization_id!==this.#org||context.environment!=='staging')throw new AzumsContractError();
    }
    return value;""")
    edit('apps/web/src/components/site/home.tsx','<Words text="Build the future of money." />','<Words text="Stablecoin infrastructure." />')
    edit('apps/web/src/components/site/home.tsx','<Words text="On infrastructure you can trust." start={350} />','<Words text="Built for financial correctness." start={350} />')
    edit('apps/web/src/components/site/home.tsx','One unified platform for wallets, stablecoin payments, checkout,\n                payouts, treasury and financial operations — built with\n                programmable controls and verifiable outcomes.','Customer-controlled wallets, collections, checkout, payouts and treasury\n                work together with risk controls, financial evidence and safe recovery.\n                Built for marketplaces and stablecoin-native fintechs.')
    edit('apps/web/src/routes/site.index.tsx','Stablecoin infrastructure you can trust','Stablecoin Infrastructure Built for Financial Correctness')
    edit('apps/web/src/routes/site.index.tsx','One unified platform for wallets, stablecoin payments, checkout, payouts, treasury and financial operations — with programmable controls and verifiable outcomes.','Customer-controlled wallets, collections, checkout, payouts, treasury, risk, financial evidence and recovery for marketplaces and stablecoin-native fintechs.')
    content='apps/web/src/components/site/content.ts'
    edit(content,'"Provider-agnostic signing integrations"','"Supported signing integrations with explicit capabilities"')
    edit(content,'points: ["Two-person approval", "Batch payouts", "Idempotent requests"],','points: ["Customer-authorized execution", "Batches of up to 20 items", "Stable request identities"],')
    edit(content,'A marketplace pays 400 sellers weekly with a single approved batch.','A marketplace prepares seller payouts in batches of up to 20, with customer authorization and evidence for each item.')
    edit(content,'name: "Fintech Platforms",','name: "Stablecoin Fintech Infrastructure Kit",')
    edit(content,'headline: "Stablecoin accounts inside your app.",','headline: "Connect wallets, deposits and payments with financial controls.",')
    p=W/content;s=p.read_text(encoding='utf-8');start=s.index('    body:',s.index('slug: "fintech"'));end=s.index('\n  },',start)
    s=s[:start]+'''    body: "Coordinate customer-controlled wallets, attributed deposits, payments and treasury with authorization, risk review, reconciliation and operational monitoring. Availability depends on accepted provider coverage.",
    flow: ["Verify wallet control", "Attribute deposits", "Authorize payments", "Reconcile and recover"],
    products: ["wallets", "collections", "payouts", "treasury", "risk", "verified-outcomes", "recovery"],'''+s[end:];p.write_text(s,encoding='utf-8')
    edit(content,'name: "Marketplaces",','name: "Marketplace Payments Kit",')
    edit(content,'body: "Collect payments, attribute customer transactions, coordinate supported merchant payouts, and verify outcomes.",','body: "Connect customer wallets, stablecoin checkout, attributed collections and seller payouts. Keep settlement evidence distinct from order fulfillment, and reconcile uncertain results before retrying.",')
    edit(content,'products: ["checkout", "collections", "payouts", "verified-outcomes"],','products: ["wallets", "checkout", "collections", "payouts", "verified-outcomes", "recovery"],')
    edit(content,'Screening and compliance workflows are under development. No KYT provider is currently connected. Your business remains responsible for its own regulatory obligations.','Screening requires accepted provider coverage for the specific network and asset. A configured account does not establish clearance. Your business remains responsible for its regulatory obligations.')
    edit(content,'Production access follows a go-live review. Private beta is targeted for May 2027.','Production access requires provider, security, regulatory and operational acceptance. Beta applications are reviewed individually; access is not automatic.')
    edit('apps/web/src/routes/site.solutions.index.tsx','Five ways businesses use Azums. Each scenario is illustrative.','Start with Marketplace Payments or Stablecoin Fintech Infrastructure. These integration guides describe workflows, not production availability.')
    component='''import { Link } from "@tanstack/react-router";
const kits = [
  {name:"Marketplace Payments",steps:[{label:"Customer wallets",module:"wallets",scope:"wallets:read"},{label:"Checkout and collections",module:"collections",scope:"collections:read"},{label:"Seller payouts",module:"payouts",scope:"payouts:read"},{label:"Evidence",module:"outcomes",scope:"outcomes:read"},{label:"Recovery",module:"recovery",scope:"outcomes:read"}]},
  {name:"Stablecoin Fintech Infrastructure",steps:[{label:"Wallet control",module:"wallets",scope:"wallets:read"},{label:"Deposits",module:"collections",scope:"collections:read"},{label:"Payments",module:"payouts",scope:"payouts:read"},{label:"Treasury",module:"treasury",scope:"payouts:read"},{label:"Risk review",module:"compliance",scope:"outcomes:read"},{label:"Reconciliation",module:"recovery",scope:"outcomes:read"}]}
] as const;
export function SolutionJourneys({permissions}:{permissions:readonly string[]}){
return <section className="panel p-5" aria-label="Solution guides"><h2 className="text-base font-semibold">One platform. Connected financial workflows.</h2><p className="mt-2 text-sm text-muted-foreground">Follow each step in your workspace. Available actions depend on your permissions and connected services.</p><div className="mt-4 grid gap-4 md:grid-cols-2">{kits.map(kit=><article key={kit.name} className="rounded-xl border border-border p-4"><h3 className="text-sm font-semibold">{kit.name}</h3><ol className="mt-3 space-y-2 text-sm">{kit.steps.map((step,index)=><li key={step.label}>{index+1}. {permissions.includes(step.scope)?<Link to="/app/$module" params={{module:step.module}} className="text-primary hover:underline">{step.label}</Link>:<span>{step.label} <span className="text-muted-foreground">(permission required)</span></span>}</li>)}</ol></article>)}</div><p className="mt-4 text-xs text-muted-foreground">A completed network transfer does not confirm that an order was fulfilled. Review settlement evidence and business records separately.</p></section>;
}
'''
    (W/'apps/web/src/components/connected/solution-journeys.tsx').write_text(component,encoding='utf-8')
    edit('apps/web/src/components/connected/overview.tsx','import { useState } from "react";','import { useState } from "react";\nimport { SolutionJourneys } from "./solution-journeys";')
    edit('apps/web/src/components/connected/overview.tsx','      <div className="metrics-grid">','      <SolutionJourneys permissions={org.permissions} />\n      <div className="metrics-grid">')
    print('PASS isolated changes prepared; no root application file modified')
if __name__=='__main__':main()
