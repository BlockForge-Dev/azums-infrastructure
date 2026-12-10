import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NativeWallets } from "./native-wallets";

const state = vi.hoisted(() => ({ manual: true, status: "awaiting_manual_approval", calls: [] as {path:string;body:unknown;key:string|undefined}[] }));
const oldId = "11111111-1111-4111-8111-111111111111";
const newId = "44444444-4444-4444-8444-444444444444";
const storage = "azums-wallet-enrollment:33333333-3333-4333-8333-333333333333:staging:22222222-2222-4222-8222-222222222222";
vi.mock("./session", () => ({
  useSession: () => ({ org: {id:"22222222-2222-4222-8222-222222222222",environment:"staging",permissions:["wallets:read","wallets:write"]},session:{user:{id:"33333333-3333-4333-8333-333333333333"}},expired:vi.fn()}),
  ErrorNotice: ({error}:{error:unknown}) => error ? <div role="alert">Setup unavailable.</div> : null,
}));
vi.mock("@/api/native-wallets", async original => {
  const actual = await original<typeof import("@/api/native-wallets")>();
  return {...actual, createWalletPasskey: vi.fn(() => {throw new Error("No device prompt belongs in these local UI tests");}),
    nativeWalletApi: vi.fn(async (_org:string,path:string,_schema:unknown,body:unknown,key?:string) => {
      state.calls.push({path,body,key});
      const retained={id:oldId,customer_reference:"old_wallet",state:state.status,unexpired:false,expires_at:new Date(Date.now()-60000).toISOString(),provider_suborganization:null,provider_wallet:null,dispatch_attempts:0,creation_options:null};
      if(path==="wallets")return {environment:"staging",limit:200,wallets:[]};
      if(path==="wallets/capabilities")return {manual_enrollment_available:state.manual,provisioning_available:false};
      if(path==="wallet-enrollments" && body===undefined)return {environment:"staging",limit:20,enrollments:[retained]};
      if(path===`wallet-enrollments/${oldId}`)return retained;
      if(path==="wallet-enrollments" && body!==undefined){state.manual=false;return {...retained,id:newId,customer_reference:"fresh_wallet",state:"awaiting_credential",unexpired:true};}
      if(path===`wallet-enrollments/${newId}`)return {...retained,id:newId,customer_reference:"fresh_wallet",state:"awaiting_credential",unexpired:true};
      throw new Error("Unexpected local UI operation");
    })};
});
const clients:QueryClient[]=[];
beforeEach(()=>{sessionStorage.clear();state.manual=true;state.status="awaiting_manual_approval";state.calls=[];sessionStorage.setItem(storage,oldId);sessionStorage.setItem(`${storage}:request:old_wallet`,"retained-original-key");sessionStorage.setItem("azums-oneoff-workspace:retained","consumed");vi.stubGlobal("crypto",{randomUUID:()=>"new-setup-key"});});
afterEach(()=>{cleanup();clients.splice(0).forEach(c=>c.clear());vi.unstubAllGlobals();});
async function open(){const client=new QueryClient({defaultOptions:{queries:{retry:false}}});clients.push(client);render(<QueryClientProvider client={client}><NativeWallets/></QueryClientProvider>);fireEvent.click(await screen.findByRole("button",{name:"Create wallet"}));await screen.findByText("old_wallet",{exact:false});}
it("starts a separately approved setup while preserving original fences and retry keys",async()=>{
  await open();fireEvent.click(await screen.findByRole("button",{name:"Start approved wallet setup"}));
  const input=await screen.findByRole("textbox",{name:"Wallet reference"});fireEvent.change(input,{target:{value:"fresh_wallet"}});fireEvent.click(screen.getByRole("button",{name:"Continue"}));
  await waitFor(()=>expect(sessionStorage.getItem(storage)).toBe(newId));
  expect(sessionStorage.getItem(`${storage}:request:old_wallet`)).toBe("retained-original-key");expect(sessionStorage.getItem("azums-oneoff-workspace:retained")).toBe("consumed");
  expect(state.calls.filter(c=>c.path==="wallet-enrollments"&&c.body!==undefined)).toEqual([{path:"wallet-enrollments",body:{customer_reference:"fresh_wallet"},key:"new-setup-key"}]);
});
it("does not infer continuation permission from expiry alone",async()=>{state.manual=false;await open();expect(screen.queryByRole("button",{name:"Start approved wallet setup"})).not.toBeInTheDocument();expect(state.calls.some(c=>c.body!==undefined)).toBe(false);});
it("rechecks permission before changing the selected request",async()=>{await open();const button=await screen.findByRole("button",{name:"Start approved wallet setup"});state.manual=false;fireEvent.click(button);await screen.findByRole("alert");expect(sessionStorage.getItem(storage)).toBe(oldId);expect(state.calls.some(c=>c.body!==undefined)).toBe(false);});
it("never offers a local reset for an uncertain old result",async()=>{state.status="unknown_outcome";await open();expect(screen.queryByRole("button",{name:"Start approved wallet setup"})).not.toBeInTheDocument();expect(state.calls.some(c=>c.body!==undefined)).toBe(false);});
