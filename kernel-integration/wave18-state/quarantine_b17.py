import re, shutil
from pathlib import Path
root = Path('/home/ubuntu/zcode-lockdep-src')
q = Path('/home/ubuntu/w18/quarantine'); q.mkdir(parents=True, exist_ok=True)
moved = lines = 0
for mk in root.rglob('Makefile'):
    try: text = mk.read_text()
    except Exception: continue
    found = re.findall(r'^obj-y \+= (\w+_rust)\.o # b17force\n', text, flags=re.M)
    if not found: continue
    for stem in found:
        rs = mk.parent / (stem + '.rs')
        if rs.exists():
            dest = q / rs.relative_to(root)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(str(rs), str(dest)); moved += 1
    text2 = re.sub(r'^obj-y \+= \w+_rust\.o # b17force\n', '', text, flags=re.M)
    # also revert any swapped C object in this Makefile
    for stem in found:
        cstem = stem[:-5] if stem.endswith('_rust') else stem
        text2 = re.sub(r'(?<![A-Za-z0-9_.-])' + re.escape(cstem) + r'_rust\.o(?![A-Za-z0-9_.-])', cstem + '.o', text2)
    mk.write_text(text2); lines += 1
print('moved', moved, 'makefiles', lines)
