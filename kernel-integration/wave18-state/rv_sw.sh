#!/bin/bash
python3 -I - "$1" "$2" <<'PY'
import re,sys
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
mk=root/sys.argv[1]; stem=sys.argv[2]
t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
if t2!=t: mk.write_text(t2); print('reverted',stem)
PY
