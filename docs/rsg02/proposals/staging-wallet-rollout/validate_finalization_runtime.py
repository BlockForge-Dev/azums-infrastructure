"""Run the actual API and isolated financial gates against schema 71 only."""
import argparse
import types
import validate_finalization as candidate
import validate_replacement_local as previous
import validate_replacement_financial as financial


def main(stage):
    bound = types.SimpleNamespace(ROOT=candidate.ROOT, BASE=candidate.BASE,
                                  SOURCE=candidate.SOURCE,
                                  manifest=candidate.manifest, approved=previous.approved)
    if stage == 'financial':
        financial.gate = bound
        financial.main()
        return
    path = candidate.BASE / 'schema71-runtime-controller.py'
    text = (candidate.ROOT / 'docs/rsg02/proposals/staging-wallet-rollout/validate_replacement_runtime.py').read_text()
    text = text.replace('PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA69_AUTHORITY',
                        'PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA71_AUTHORITY')
    if path.exists():
        assert path.read_text() == text
    else:
        path.write_text(text, encoding='utf-8')
    namespace = {'__name__': 'accepted_registration_actual_runtime'}
    exec(compile(text, str(path), 'exec'), namespace)
    namespace['gate'] = bound
    namespace['main']()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('stage', choices=['runtime', 'financial'])
    main(parser.parse_args().stage)
