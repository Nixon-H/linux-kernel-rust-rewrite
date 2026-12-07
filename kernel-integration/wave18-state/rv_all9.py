import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
files=['drivers/acpi/debugfs','drivers/acpi/acpica/utascii','drivers/acpi/acpica/uthex','drivers/acpi/acpica/pswalk','drivers/base/init','drivers/base/test/root-device-test','crypto/lzo','crypto/lzo-rle','crypto/asymmetric_keys/signature']
for f in files:
    c=Path(f); mk=root/c.parent/'Makefile'; stem=c.stem
    if not mk.is_file(): print('nomk',f); continue
    t=mk.read_text()
    t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
    if t2!=t: mk.write_text(t2); print('reverted',f)
