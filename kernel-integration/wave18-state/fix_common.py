import re, sys
from pathlib import Path
root = Path('/home/ubuntu/zcode-lockdep-src')
tsv, tag = Path(sys.argv[1]), sys.argv[2]
failed = [l.split('\t')[4].strip() for l in tsv.read_text().splitlines() if l.startswith('FAIL')]
fixed = {}
for rel in failed:
    p = root / rel
    if not p.is_file():
        continue
    src = p.read_text(errors='replace')
    orig = src
    uses_kernel_error = 'kernel::error::code' in src or 'use kernel::error::' in src
    if uses_kernel_error:
        # return -ERRNO;  ->  return ERRNO.to_errno();
        src = re.sub(r'\breturn\s+-([A-Z][A-Z0-9_]+)\s*;', r'return \1.to_errno();', src)
    needs_prefix = ('kernel::pr_' in src or 'pr_err!' in src or 'pr_warn!' in src or 'pr_info!' in src or 'pr_debug!' in src)
    if needs_prefix and '__LOG_PREFIX' not in src:
        stem = p.stem.replace('_rust','')
        prefix = 'const __LOG_PREFIX: &[u8] = b"%s\\0";\n' % stem[:16]
        m = list(re.finditer(r'^use .*?;\s*$', src, flags=re.M))
        if m:
            pos = m[-1].end()
            src = src[:pos] + '\n' + prefix + src[pos:]
        else:
            src = prefix + src
    if 'cannot find module or crate `bindings`' in src:
        pass
    if 'bindings' in src and not re.search(r'use kernel::bindings;|use crate::bindings;|mod bindings', src):
        src = src.replace('use kernel::prelude::*;', 'use kernel::bindings;\nuse kernel::prelude::*;', 1)
    if src != orig:
        p.write_text(src)
        fixed[rel] = 1
print('fixed', len(fixed), 'of', len(failed))
