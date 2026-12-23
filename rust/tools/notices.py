"""Write THIRD-PARTY-NOTICES.md: the crates built into the fuwafuwapdf
binaries, their licenses and license texts, and the bundled ECharts.

    python3 rust/tools/notices.py > THIRD-PARTY-NOTICES.md

Needs the crates in the local cargo cache (run a build first).
"""

import hashlib
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HERE)
TARGETS = ['x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu',
           'x86_64-apple-darwin', 'aarch64-apple-darwin',
           'x86_64-pc-windows-msvc']


def packages():
    """Every non-dev dependency of the binaries, on any of TARGETS."""
    seen = {}
    for target in TARGETS:
        meta = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--format-version', '1', '--filter-platform', target],
            cwd=RUST))
        by_id = {p['id']: p for p in meta['packages']}
        nodes = {n['id']: n for n in meta['resolve']['nodes']}
        stack = [meta['resolve']['root']]
        here = set()  # a crate's own dependencies differ between targets
        while stack:
            pid = stack.pop()
            if pid in here:
                continue
            here.add(pid)
            seen[pid] = by_id[pid]
            for dep in nodes[pid]['deps']:
                if any(k['kind'] in (None, 'build') for k in dep['dep_kinds']):
                    stack.append(dep['pkg'])
    root = [p for p in seen.values() if p['name'] == 'fuwafuwapdf']
    return sorted((p for p in seen.values() if p not in root),
                  key=lambda p: (p['name'], p['version']))


def license_texts(pkg):
    d = os.path.dirname(pkg['manifest_path'])
    out = []
    for name in sorted(os.listdir(d)):
        low = name.lower()
        if low.startswith(('license', 'licence', 'copying', 'notice', 'copyright')):
            p = os.path.join(d, name)
            if os.path.isfile(p):
                with open(p, encoding='utf-8', errors='replace') as f:
                    out.append((name, f.read().strip()))
    return out


def main():
    w = sys.stdout.write
    w('# Third-party notices\n\n'
      'The fuwafuwapdf binaries are built from the Rust crates listed below and '
      'include Apache ECharts. fuwafuwapdf itself is MIT-licensed (LICENSE).\n\n'
      'Crates under MPL-2.0 (cssparser, cssparser-macros, dtoa-short, selectors) '
      'are used unmodified; their source code is available from crates.io at the '
      'versions listed. The vendored fontique, fulgur-raikiri, raikiri-dom, raikiri-html, '
      'raikiri-style and shodo crates are modified; their modified source is in rust/vendor of '
      'https://github.com/ny-an/fuwafuwapdf.\n\n')
    w('## Apache ECharts\n\n')
    for name in ('NOTICE', 'LICENSE'):
        with open(os.path.join(RUST, 'assets', 'echarts', name), encoding='utf-8') as f:
            w(f'### {name}\n\n```\n{f.read().strip()}\n```\n\n')
    pkgs = packages()
    w('## Crates\n\n| Crate | Version | License | Source |\n|---|---|---|---|\n')
    for p in pkgs:
        src = p.get('repository') or f"https://crates.io/crates/{p['name']}"
        w(f"| {p['name']} | {p['version']} | {p.get('license') or 'see text'} | {src} |\n")
    w('\n## License texts\n\nEach distinct text once, with the crates that ship it. A crate '
      'whose package has no license file is under the standard text of the license '
      'named in the table above (the MIT and Apache-2.0 texts are among these).\n\n')
    texts = {}
    for p in pkgs:
        for name, text in license_texts(p):
            key = hashlib.sha256(text.encode()).hexdigest()
            texts.setdefault(key, [name, text, []])[2].append(f"{p['name']} {p['version']}")
    for name, text, users in texts.values():
        w(f"### {name} ({', '.join(users)})\n\n```\n{text}\n```\n\n")


if __name__ == '__main__':
    main()
