"""Regression for the Windows/Linux OpenAPI digest mismatch found in hosted CI."""
from pathlib import Path
import hashlib
import json
import tempfile
import unittest
from unittest.mock import patch
import generate_frontend_contract as generator


class GeneratorPortability(unittest.TestCase):
    def test_actual_contract_produces_identical_types_and_metadata_with_lf_or_crlf(self):
        source = generator.SOURCE.read_bytes().replace(b'\r\n', b'\n')
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory) / 'openapi.json'
            with patch.object(generator, 'SOURCE', fixture):
                fixture.write_bytes(source)
                unix = generator.outputs()
                fixture.write_bytes(source.replace(b'\n', b'\r\n'))
                windows = generator.outputs()
        self.assertEqual(unix, windows)
        metadata = json.loads(unix['contract.json'])
        self.assertEqual(metadata['sha256'], hashlib.sha256(source).hexdigest())
        self.assertEqual(len(metadata['operations']), 255)


if __name__ == '__main__':
    unittest.main()
