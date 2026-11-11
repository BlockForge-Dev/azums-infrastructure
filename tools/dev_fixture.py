"""Operator-only development fixtures. Never real email delivery or business verification.

Mailbox prints a private one-use development token in your terminal. Do not share it.
"""
import argparse
import uuid

from dev_stack import compose, environment


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--environment', choices=['local', 'sandbox'], default='local')
    commands = parser.add_subparsers(dest='command', required=True)
    mailbox = commands.add_parser('mailbox')
    mailbox.add_argument('recipient')
    kyb = commands.add_parser('kyb-review')
    kyb.add_argument('organization', type=uuid.UUID)
    kyb.add_argument('submission', type=uuid.UUID)
    kyb.add_argument('decision', choices=['in_review', 'fixture_approved', 'fixture_rejected'])
    kyb.add_argument('case_reference')
    args = parser.parse_args()
    env = environment(args.environment)
    if args.command == 'mailbox':
        compose(env, 'exec', '-T', 'api', 'azums-api', 'local-mailbox', args.recipient)
    else:
        compose(env, 'exec', '-T', 'api', 'azums-api', 'local-kyb-review', str(args.organization), str(args.submission), args.decision, args.case_reference)


if __name__ == '__main__':
    main()
