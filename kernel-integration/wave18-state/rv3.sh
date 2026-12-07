#!/bin/bash
cat > /tmp/rv3.txt <<'LIST'
drivers/acpi/reboot
drivers/acpi/bgrt
drivers/acpi/acpi_ffh
LIST
while read -r p; do
  stem=$(basename "$p"); mk=$(dirname "$p")/Makefile
  python3 -I - "$mk" "$stem" <<'PY'
import re,sys
from pathlib import Path
mk=Path('/home/ubuntu/kernel2')/sys.argv[1]; stem=sys.argv[2]
t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
if t2!=t: mk.write_text(t2); print('reverted',stem)
PY
done < /tmp/rv3.txt
