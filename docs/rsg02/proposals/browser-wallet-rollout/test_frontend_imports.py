"""Focused local packaging/control regressions; no real compiler or Docker calls."""
import ast, contextlib, hashlib, io, json, unittest, uuid
from pathlib import Path
from unittest.mock import patch
import frontend

HERE=Path(__file__).resolve().parent

class FrozenFrontendImports(unittest.TestCase):
    def setUp(self):
        self.folder=frontend.ROOT/'.local/rsg02'/('frontend-import-guard-'+uuid.uuid4().hex[:10]);self.source=self.folder/'source';self.source.mkdir(parents=True)
        self.files={}
        self.put('apps/web/src/routes/docs.tsx','import spec from "../../../../docs/contracts/real-service.openapi.json";\nimport {value} from "../../../../sdk/shared";\n')
        self.put('docs/contracts/real-service.openapi.json','{"fixture":"public Rust contract"}')
        self.put('docs/contracts/other-public-contract.json','{}')
        self.put('sdk/shared.ts','import {nested} from "./nested"; export const value=nested;')
        self.put('sdk/nested.ts','export const nested=1;')
        for name in ['tools/hosted-renderer.mjs','tools/frontend-html-policy.mjs','tools/rsg02_frontend_runtime.mjs','docs/rsg02/proposals/browser-wallet-rollout/Dockerfile.frontend']:
            self.put(name,'// synthetic packaging guard input\n')
    def put(self,name,text):
        path=self.source/name;path.parent.mkdir(parents=True,exist_ok=True);path.write_text(text,encoding='utf-8');self.files[name]=frontend.sha(path)

    def test_public_contract_tree_and_recursive_external_imports_are_frozen_inputs(self):
        result=frontend.frontend_inputs(self.source,self.files)
        for name in ['docs/contracts/real-service.openapi.json','docs/contracts/other-public-contract.json','sdk/shared.ts','sdk/nested.ts']:
            self.assertEqual(result[name],self.files[name])
        self.assertNotIn('tools/hosted-renderer.mjs',result)

    def test_compile_only_work_copy_contains_imported_contract_before_compiler_runs(self):
        manifest={'source_fingerprint':'a'*64,'schema_version':76,'files_sha256':self.files};called=[]
        def compile_guard(args,cwd,log_path,seconds,env=None):
            called.append(args)
            imported=(cwd/'src/routes'/'../../../../docs/contracts/real-service.openapi.json').resolve()
            self.assertTrue(imported.is_file());self.assertEqual(frontend.sha(imported),self.files['docs/contracts/real-service.openapi.json'])
            self.assertTrue((cwd/'../../sdk/nested.ts').resolve().is_file())
            output=Path(env['AZUMS_WEB_OUTPUT_DIR']);(output/'server').mkdir(parents=True);(output/'server/index.mjs').write_text('console.log("synthetic guard only");',encoding='utf-8');log_path.write_text('synthetic compiler guard\n',encoding='utf-8')
            return {'exit_code':0,'log_sha256':frontend.sha(log_path)}
        with patch.object(frontend,'verify',return_value=manifest),patch.object(frontend,'dependency_cache',return_value={'fixture':True}),patch.object(frontend,'link_dependencies',side_effect=lambda target:target.mkdir()),patch.object(frontend,'bounded',side_effect=compile_guard),patch.object(frontend,'bind_docker',side_effect=AssertionError('compile-only must never access Docker')):
            with contextlib.redirect_stdout(io.StringIO()):frontend.main(self.folder,True,True)
        self.assertEqual(len(called),1)
        result=json.loads((self.folder/'frontend-artifact.json').read_text(encoding='utf-8'));self.assertEqual(result['status'],'PASS_LOCAL_CREDENTIAL_FREE_FRONTEND_ARTIFACT');self.assertFalse(result['linux_runtime_verified'])
        work_inputs=json.loads(next(self.folder.glob('frontend-build-*/frontend-work-input-hashes.json')).read_text(encoding='utf-8'));self.assertIn('docs/contracts/real-service.openapi.json',work_inputs)

    def test_live_or_missing_external_import_cannot_fill_an_unfrozen_dependency(self):
        del self.files['docs/contracts/real-service.openapi.json']
        with self.assertRaises(ValueError):frontend.frontend_inputs(self.source,self.files)

    def test_relative_import_cannot_escape_the_frozen_source(self):
        self.put('apps/web/src/routes/docs.tsx','import hidden from "../../../../../outside-secret.json";')
        with self.assertRaises(ValueError):frontend.frontend_inputs(self.source,self.files)

    def test_deployment_consumes_the_exact_portable_frontend_producer_status(self):
        producer=ast.parse((HERE/'remote_frontend.py').read_text(encoding='utf-8'))
        emitted={node.value.value for node in ast.walk(producer) if isinstance(node,ast.Assign) and isinstance(node.value,ast.Constant) and isinstance(node.value.value,str) and node.value.value.startswith('PASS_PORTABLE_FRONTEND_')}
        self.assertEqual(emitted,{'PASS_PORTABLE_FRONTEND_AND_ACTUAL_LINUX_RUNTIME'})
        consumer=ast.parse((HERE/'deploy_remote.py').read_text(encoding='utf-8'));prepare=next(node for node in consumer.body if isinstance(node,ast.FunctionDef) and node.name=='prepare')
        expected=next(node.value.args[2].value for node in prepare.body if isinstance(node,ast.Assign) and any(isinstance(target,ast.Name) and target.id=='ui' for target in node.targets))
        self.assertEqual(expected,next(iter(emitted)))
        proof=next(node for node in consumer.body if isinstance(node,ast.FunctionDef) and node.name=='proof');namespace={'load':lambda p:json.loads(p.read_text(encoding='utf-8'))};exec(compile(ast.Module(body=[proof],type_ignores=[]),'isolated-proof-consumer','exec'),namespace)
        path=self.folder/'portable-ui-proof.json';payload={'status':next(iter(emitted)),'source_fingerprint':'b'*64,'provider_requests':0};path.write_text(json.dumps(payload),encoding='utf-8')
        self.assertEqual(namespace['proof'](self.folder,path,expected,'b'*64),payload)
        payload['status']='PASS_LINUX_FRONTEND_RUNTIME';path.write_text(json.dumps(payload),encoding='utf-8')
        with self.assertRaises(AssertionError):namespace['proof'](self.folder,path,expected,'b'*64)

if __name__=='__main__':unittest.main(verbosity=2)
