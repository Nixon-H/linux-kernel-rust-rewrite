import re, sys
from pathlib import Path
root = Path('/home/ubuntu/zcode-lockdep-src')
changed = 0
for mk in root.rglob('Makefile'):
    try: text = mk.read_text()
    except Exception: continue
    new = re.sub(r'^obj-y \+= \w+_rust\.o\n', '', text, flags=re.M)
    if new != text:
        mk.write_text(new); changed += 1; print('cleaned', mk.relative_to(root))
print('makefiles_changed', changed)
