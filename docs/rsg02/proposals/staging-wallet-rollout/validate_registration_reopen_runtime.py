"""Execute the existing actual startup and financial gates on schema 70."""
import argparse
import types
import validate_registration_reopen as candidate
import validate_replacement_local as previous
import validate_replacement_financial as financial


def main(stage):
    bound = types.SimpleNamespace(
        ROOT=candidate.ROOT, BASE=candidate.BASE, SOURCE=candidate.SOURCE,
        manifest=candidate.manifest, approved=previous.approved,
    )
    if stage == 'runtime':
        # Keep the tested orchestration, with a truthful version-specific verdict.
        path = candidate.BASE / 'schema70-runtime-controller.py'
        text = (candidate.ROOT / 'docs/rsg02/proposals/staging-wallet-rollout/validate_replacement_runtime.py').read_text()
        text = text.replace('PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA69_AUTHORITY',
                            'PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA70_AUTHORITY')
        if not path.exists():
            path.write_text(text, encoding='utf-8')
        else:
            assert path.read_text() == text
        namespace = {'__name__': 'registration_reopen_actual_runtime'}
        exec(compile(text, str(path), 'exec'), namespace)
        namespace['gate'] = bound
        namespace['main']()
    else:
        financial.gate = bound
        financial.main()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('stage', choices=['runtime', 'financial'])
    main(parser.parse_args().stage)
