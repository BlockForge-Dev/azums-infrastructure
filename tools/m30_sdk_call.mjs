// Private configuration is supplied on stdin, never argv or stdout.
import { AzumsClient } from '../sdk/typescript/dist/index.js';
let input='';for await (const part of process.stdin)input+=part;
try{const value=JSON.parse(input),c=new AzumsClient(value.client),result=await c.request(value.operation,value.input??{});process.stdout.write(JSON.stringify(result));}
catch(e){process.stdout.write(JSON.stringify({sdk_error:e.name,status:e.status??null,code:e.code??null,request_id:e.requestId??null,outcome_may_be_unknown:e.outcomeMayBeUnknown??false}));process.exitCode=2;}
